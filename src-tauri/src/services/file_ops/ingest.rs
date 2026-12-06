use crate::db::Database;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{IngestProgress, IngestResult, IngestResultItem};
use crate::portable::resolve_tool_path;
use crate::services::file_ops::sidecars::{
    parse_cue_referenced_files, parse_gdi_referenced_files, parse_m3u_referenced_files,
};
use crate::services::file_ops::{move_file_cross_volume, sanitize_filename};
use crate::services::scanner::filters::{is_candidate_rom_file, is_ignored_dir};
use crate::services::scanner::formats::{inspect_file, inspect_zip_bytes};
use crate::services::scanner::matcher::find_exact_hash_match;
use crate::services::scanner::ScannedCandidate;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use walkdir::WalkDir;

pub fn ingest_dropped_paths<F>(
    db_arc: &Arc<Mutex<Database>>,
    paths: Vec<String>,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<IngestResult>
where
    F: Fn(IngestProgress) + Sync,
{
    on_progress(IngestProgress {
        phase: "discovering".to_string(),
        current: 0,
        total: 0,
        current_file: "Scanning dropped items...".to_string(),
        moved_count: 0,
        skipped_count: 0,
        unmatched_count: 0,
    });

    let (systems, settings, global_rows) = {
        let db = lock_mutex(db_arc)?;
        let systems = db.get_systems()?;
        let settings = db.get_settings()?;
        let global_rows = db.get_global_hash_index()?;
        (systems, settings, global_rows)
    };

    if global_rows.is_empty() {
        return Err(AppError::InvalidInput(
            "No DATs imported yet. Import or preload DATs in Settings first.".to_string(),
        ));
    }

    let folder_by_sys_id: HashMap<i64, String> = systems
        .into_iter()
        .filter_map(|s| s.rom_folder.map(|f| (s.id, f)))
        .collect();

    type IndexRow = (i64, i64, String, String, Option<i64>);
    let mut by_sha1: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_md5: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_crc: HashMap<String, Vec<usize>> = HashMap::new();
    let mut dat_sizes: HashSet<i64> = HashSet::new();
    let mut sizes_needing_sha_md5: HashSet<i64> = HashSet::new();
    let mut any_sizeless_no_crc = false;
    let mut index_rows: Vec<IndexRow> = Vec::with_capacity(global_rows.len());

    for (idx, (rom_id, sys_id, sys_name, game_name, size, crc, md5, sha1)) in
        global_rows.into_iter().enumerate()
    {
        if let Some(sz) = size {
            dat_sizes.insert(sz);
        }
        if crc.is_none() {
            if let Some(sz) = size {
                sizes_needing_sha_md5.insert(sz);
            } else {
                any_sizeless_no_crc = true;
            }
        }
        if let Some(s) = sha1 {
            by_sha1.entry(s.to_lowercase()).or_default().push(idx);
        }
        if let Some(m) = md5 {
            by_md5.entry(m.to_lowercase()).or_default().push(idx);
        }
        if let Some(c) = crc {
            by_crc.entry(c.to_lowercase()).or_default().push(idx);
        }
        index_rows.push((rom_id, sys_id, sys_name, game_name, size));
    }

    let empty_exts: HashSet<String> = HashSet::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut sidecar_files: Vec<PathBuf> = Vec::new();
    let mut seen_sidecars: HashSet<String> = HashSet::new();
    let mut source_dirs: HashSet<PathBuf> = HashSet::new();

    let is_sidecar = |p: &Path| -> bool {
        p.extension()
            .and_then(|s| s.to_str())
            .map(|e| {
                matches!(
                    e.to_lowercase().as_str(),
                    "cue" | "gdi" | "m3u" | "sbi" | "ccd" | "sub" | "mds"
                )
            })
            .unwrap_or(false)
    };

    for raw in paths {
        let p = PathBuf::from(&raw);
        if p.is_file() {
            if is_sidecar(&p) {
                let key = p.to_string_lossy().to_lowercase();
                if seen_sidecars.insert(key) {
                    sidecar_files.push(p);
                }
            } else if is_candidate_rom_file(&p, &empty_exts) {
                if let Some(parent) = p.parent() {
                    source_dirs.insert(parent.to_path_buf());
                }
                let key = p.to_string_lossy().to_lowercase();
                if seen_paths.insert(key) {
                    files.push(p);
                }
            }
        } else if p.is_dir() {
            for entry in WalkDir::new(&p)
                .follow_links(true)
                .into_iter()
                .filter_entry(|e| {
                    if e.depth() == 0 {
                        return true;
                    }
                    if e.file_type().is_dir() {
                        let name = e.file_name().to_string_lossy().to_lowercase();
                        return !is_ignored_dir(&name);
                    }
                    true
                })
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
            {
                let fp = entry.into_path();
                if is_sidecar(&fp) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_sidecars.insert(key) {
                        sidecar_files.push(fp);
                    }
                } else if is_candidate_rom_file(&fp, &empty_exts) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_paths.insert(key) {
                        files.push(fp);
                    }
                }
            }
        }
    }

    for dir in source_dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let fp = entry.path();
                if fp.is_file() && is_sidecar(&fp) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_sidecars.insert(key) {
                        sidecar_files.push(fp);
                    }
                }
            }
        }
    }

    let total = files.len();
    let counter = AtomicUsize::new(0);
    let seven_zip = resolve_tool_path(&settings.seven_zip_path, &["7z.exe", "7za.exe"]);

    let inspected: Vec<(PathBuf, Vec<ScannedCandidate>)> = files
        .par_iter()
        .map(|path| {
            if cancel_flag.load(Ordering::Relaxed) {
                return (path.clone(), Vec::new());
            }
            let idx = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if idx.is_multiple_of(5) || idx == total {
                on_progress(IngestProgress {
                    phase: "hashing".to_string(),
                    current: idx,
                    total,
                    current_file: path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string(),
                    moved_count: 0,
                    skipped_count: 0,
                    unmatched_count: 0,
                });
            }
            let cands = inspect_file(
                path,
                &seven_zip,
                &dat_sizes,
                &sizes_needing_sha_md5,
                any_sizeless_no_crc,
            );
            (path.clone(), cands)
        })
        .collect();

    if cancel_flag.load(Ordering::Relaxed) {
        return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
    }

    on_progress(IngestProgress {
        phase: "sorting".to_string(),
        current: total,
        total,
        current_file: "Sorting matched ROMs into system folders...".to_string(),
        moved_count: 0,
        skipped_count: 0,
        unmatched_count: 0,
    });

    let mut items: Vec<IngestResultItem> = Vec::new();
    let mut moved_count = 0usize;
    let mut skipped_count = 0usize;
    let mut unmatched_count = 0usize;
    let mut error_count = 0usize;
    let mut db_updates: Vec<(i64, String, i64, Option<String>)> = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut moved_by_file: HashMap<(String, String), (PathBuf, String)> = HashMap::new();
    let mut moved_by_stem: HashMap<(String, String), (PathBuf, String)> = HashMap::new();

    let matched_count_helper = |cand: &ScannedCandidate| -> Option<usize> {
        find_exact_hash_match(cand, &by_sha1, &by_md5, &by_crc, |i, crc_sz| match crc_sz {
            None => true,
            Some(sz_opt) => {
                index_rows[i].4.is_none() || sz_opt.is_none() || index_rows[i].4 == sz_opt
            }
        })
    };

    for (file_idx, (src_path, cands)) in inspected.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            if !db_updates.is_empty() {
                if let Ok(mut db) = lock_mutex(db_arc) {
                    let _ = db.mark_roms_have(&db_updates);
                }
            }
            return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
        }

        let file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let src_str = src_path.display().to_string();
        if total > 0 && (total <= 50 || (file_idx + 1).is_multiple_of(5) || file_idx + 1 == total)
        {
            on_progress(IngestProgress {
                phase: "sorting".to_string(),
                current: file_idx + 1,
                total,
                current_file: file_name.clone(),
                moved_count,
                skipped_count,
                unmatched_count,
            });
        }

        if cands.is_empty() {
            unmatched_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: None,
                game_name: None,
                status: "unmatched".to_string(),
                reason: Some("Could not read or hash file".to_string()),
            });
            continue;
        }

        let is_zip = src_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("zip"))
            .unwrap_or(false);

        let has_nested_zip = is_zip
            && cands.iter().any(|c| {
                c.archive_member
                    .as_deref()
                    .map(|m| m.to_ascii_lowercase().ends_with(".zip"))
                    .unwrap_or(false)
            });

        if (cands.len() > 1 && is_zip) || has_nested_zip {
            let Ok(zip_file) = File::open(&src_path) else {
                error_count += 1;
                items.push(IngestResultItem {
                    file_name,
                    source_path: src_str,
                    target_path: None,
                    system_name: None,
                    game_name: None,
                    status: "error".to_string(),
                    reason: Some("Could not open ZIP archive".to_string()),
                });
                continue;
            };
            let Ok(mut archive) = zip::ZipArchive::new(zip_file) else {
                error_count += 1;
                items.push(IngestResultItem {
                    file_name,
                    source_path: src_str,
                    target_path: None,
                    system_name: None,
                    game_name: None,
                    status: "error".to_string(),
                    reason: Some("Invalid ZIP archive".to_string()),
                });
                continue;
            };

            let pack_total = cands.len();
            for (cand_idx, cand) in cands.iter().enumerate() {
                if cancel_flag.load(Ordering::Relaxed) {
                    if !db_updates.is_empty() {
                        if let Ok(mut db) = lock_mutex(db_arc) {
                            let _ = db.mark_roms_have(&db_updates);
                        }
                    }
                    return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
                }

                let Some(ref member_name) = cand.archive_member else {
                    continue;
                };
                if !is_candidate_rom_file(Path::new(member_name), &empty_exts) {
                    continue;
                }
                let member_fname = Path::new(member_name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(sanitize_filename)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| sanitize_filename(member_name));

                if pack_total <= 50
                    || (cand_idx + 1).is_multiple_of(5)
                    || cand_idx + 1 == pack_total
                {
                    on_progress(IngestProgress {
                        phase: "extracting".to_string(),
                        current: cand_idx + 1,
                        total: pack_total,
                        current_file: member_fname.clone(),
                        moved_count,
                        skipped_count,
                        unmatched_count,
                    });
                }

                const MAX_NESTED_ZIP_BYTES: u64 = 512 * 1024 * 1024;
                let is_nested_zip = member_name.to_ascii_lowercase().ends_with(".zip");
                let (idx, matched_size, matched_crc, nested_bytes) = if is_nested_zip {
                    let read_res = (|| -> Result<Vec<u8>, String> {
                        let mut entry = archive
                            .by_name(member_name)
                            .map_err(|e| format!("Could not read nested ZIP: {}", e))?;
                        if entry.size() > MAX_NESTED_ZIP_BYTES {
                            return Err("Nested ZIP exceeds 512 MB in-memory limit".to_string());
                        }
                        let mut buf = Vec::with_capacity(entry.size() as usize);
                        entry
                            .read_to_end(&mut buf)
                            .map_err(|e| format!("Could not read nested ZIP: {}", e))?;
                        Ok(buf)
                    })();

                    let inner_bytes = match read_res {
                        Ok(b) => b,
                        Err(reason) => {
                            error_count += 1;
                            items.push(IngestResultItem {
                                file_name: member_fname,
                                source_path: format!("{} :: {}", src_str, member_name),
                                target_path: None,
                                system_name: None,
                                game_name: None,
                                status: "error".to_string(),
                                reason: Some(reason),
                            });
                            continue;
                        }
                    };

                    let inner_cands = inspect_zip_bytes(&inner_bytes, &member_fname);
                    if inner_cands.is_empty() {
                        unmatched_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: None,
                            system_name: None,
                            game_name: None,
                            status: "unmatched".to_string(),
                            reason: Some("Could not read nested ZIP archive".to_string()),
                        });
                        continue;
                    }

                    let mut inner_match = None;
                    for inner_cand in &inner_cands {
                        if let Some(i) = matched_count_helper(inner_cand) {
                            inner_match = Some((
                                i,
                                inner_cand.size,
                                inner_cand
                                    .crc
                                    .clone()
                                    .or_else(|| inner_cand.headerless_crc.clone()),
                            ));
                            break;
                        }
                    }

                    let Some((i, sz, crc)) = inner_match else {
                        unmatched_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: None,
                            system_name: None,
                            game_name: None,
                            status: "unmatched".to_string(),
                            reason: Some("No matching hash in any imported DAT".to_string()),
                        });
                        continue;
                    };

                    (i, sz, crc, Some(inner_bytes))
                } else {
                    let Some(i) = matched_count_helper(cand) else {
                        unmatched_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: None,
                            system_name: None,
                            game_name: None,
                            status: "unmatched".to_string(),
                            reason: Some("No matching hash in any imported DAT".to_string()),
                        });
                        continue;
                    };
                    (
                        i,
                        cand.size,
                        cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                        None,
                    )
                };

                let (rom_id, sys_id, ref sys_name, ref game_name, _) = index_rows[idx];
                let Some(target_folder) = folder_by_sys_id.get(&sys_id) else {
                    skipped_count += 1;
                    items.push(IngestResultItem {
                        file_name: member_fname,
                        source_path: format!("{} :: {}", src_str, member_name),
                        target_path: None,
                        system_name: Some(sys_name.clone()),
                        game_name: Some(game_name.clone()),
                        status: "skipped".to_string(),
                        reason: Some(format!("No ROM folder linked for {}", sys_name)),
                    });
                    continue;
                };

                let target_dir = Path::new(target_folder);
                if !target_dir.is_dir() {
                    skipped_count += 1;
                    items.push(IngestResultItem {
                        file_name: member_fname,
                        source_path: format!("{} :: {}", src_str, member_name),
                        target_path: None,
                        system_name: Some(sys_name.clone()),
                        game_name: Some(game_name.clone()),
                        status: "skipped".to_string(),
                        reason: Some("Linked system folder does not exist on disk".to_string()),
                    });
                    continue;
                }

                let target_path = target_dir.join(&member_fname);
                let target_key = target_path.to_string_lossy().to_lowercase();
                if target_path.exists() || claimed.contains(&target_key) {
                    skipped_count += 1;
                    items.push(IngestResultItem {
                        file_name: member_fname,
                        source_path: format!("{} :: {}", src_str, member_name),
                        target_path: Some(target_path.display().to_string()),
                        system_name: Some(sys_name.clone()),
                        game_name: Some(game_name.clone()),
                        status: "skipped".to_string(),
                        reason: Some("File already exists in destination folder".to_string()),
                    });
                    continue;
                }

                let extract_res = if let Some(bytes) = nested_bytes {
                    fs::write(&target_path, &bytes)
                } else {
                    (|| -> std::io::Result<()> {
                        let mut entry = archive.by_name(member_name)?;
                        let mut out_file = File::create(&target_path)?;
                        std::io::copy(&mut entry, &mut out_file)?;
                        Ok(())
                    })()
                };

                match extract_res {
                    Ok(()) => {
                        claimed.insert(target_key);
                        moved_count += 1;
                        let target_str = target_path.display().to_string();
                        db_updates.push((rom_id, target_str.clone(), matched_size, matched_crc));
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: Some(target_str),
                            system_name: Some(sys_name.clone()),
                            game_name: Some(game_name.clone()),
                            status: "moved".to_string(),
                            reason: Some(
                                "Extracted from ZIP pack (original ZIP kept)".to_string(),
                            ),
                        });
                    }
                    Err(e) => {
                        error_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: Some(target_path.display().to_string()),
                            system_name: Some(sys_name.clone()),
                            game_name: Some(game_name.clone()),
                            status: "error".to_string(),
                            reason: Some(e.to_string()),
                        });
                    }
                }
            }
            continue;
        }

        let mut matched: Option<(usize, &ScannedCandidate)> = None;
        for cand in &cands {
            if let Some(idx) = matched_count_helper(cand) {
                matched = Some((idx, cand));
                break;
            }
        }

        let Some((idx, cand)) = matched else {
            unmatched_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: None,
                game_name: None,
                status: "unmatched".to_string(),
                reason: Some("No matching hash in any imported DAT".to_string()),
            });
            continue;
        };

        let (rom_id, sys_id, ref sys_name, ref game_name, _) = index_rows[idx];
        let Some(target_folder) = folder_by_sys_id.get(&sys_id) else {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some(format!("No ROM folder linked for {}", sys_name)),
            });
            continue;
        };

        let target_dir = Path::new(target_folder);
        if !target_dir.is_dir() {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some("Linked system folder does not exist on disk".to_string()),
            });
            continue;
        }

        if cands.len() > 1
            || (cand.archive_member.is_some()
                && !src_path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|e| e.eq_ignore_ascii_case("zip"))
                    .unwrap_or(false))
        {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some("Multi-file or non-ZIP archive — sort manually".to_string()),
            });
            continue;
        }

        if src_path.starts_with(target_dir) {
            skipped_count += 1;
            let matched_path = match &cand.archive_member {
                Some(m) => format!("{} :: {}", src_str, m),
                None => src_str.clone(),
            };
            db_updates.push((
                rom_id,
                matched_path,
                cand.size,
                cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
            ));
            items.push(IngestResultItem {
                file_name,
                source_path: src_str.clone(),
                target_path: Some(src_str),
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "already_placed".to_string(),
                reason: Some("Already in the correct system folder".to_string()),
            });
            continue;
        }

        let target_path = target_dir.join(&file_name);
        let target_key = target_path.to_string_lossy().to_lowercase();
        if target_path.exists() || claimed.contains(&target_key) {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: Some(target_path.display().to_string()),
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some("File already exists in destination folder".to_string()),
            });
            continue;
        }

        claimed.insert(target_key);
        match move_file_cross_volume(&src_path, &target_path) {
            Ok(()) => {
                moved_count += 1;
                if let Some(src_parent) = src_path.parent() {
                    let dir_key = src_parent.to_string_lossy().to_lowercase();
                    moved_by_file.insert(
                        (dir_key.clone(), file_name.to_lowercase()),
                        (target_dir.to_path_buf(), sys_name.clone()),
                    );
                    if let Some(stem) = src_path.file_stem().and_then(|s| s.to_str()) {
                        moved_by_stem.insert(
                            (dir_key, stem.to_lowercase()),
                            (target_dir.to_path_buf(), sys_name.clone()),
                        );
                    }
                }
                let target_str = target_path.display().to_string();
                let matched_path = match &cand.archive_member {
                    Some(m) => format!("{} :: {}", target_str, m),
                    None => target_str.clone(),
                };
                db_updates.push((
                    rom_id,
                    matched_path,
                    cand.size,
                    cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                ));
                items.push(IngestResultItem {
                    file_name,
                    source_path: src_str,
                    target_path: Some(target_str),
                    system_name: Some(sys_name.clone()),
                    game_name: Some(game_name.clone()),
                    status: "moved".to_string(),
                    reason: None,
                });
            }
            Err(e) => {
                error_count += 1;
                items.push(IngestResultItem {
                    file_name,
                    source_path: src_str,
                    target_path: Some(target_path.display().to_string()),
                    system_name: Some(sys_name.clone()),
                    game_name: Some(game_name.clone()),
                    status: "error".to_string(),
                    reason: Some(e.to_string()),
                });
            }
        }
    }

    for sc_path in sidecar_files {
        let Some(sc_parent) = sc_path.parent() else {
            continue;
        };
        let sc_dir_key = sc_parent.to_string_lossy().to_lowercase();
        let sc_name = sc_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let sc_ext = sc_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let dest_opt: Option<(PathBuf, String)> = match sc_ext.as_str() {
            "cue" => parse_cue_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| moved_by_file.get(&(sc_dir_key.clone(), ref_name)).cloned()),
            "gdi" => parse_gdi_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| moved_by_file.get(&(sc_dir_key.clone(), ref_name)).cloned()),
            "m3u" => parse_m3u_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| {
                    moved_by_file
                        .get(&(sc_dir_key.clone(), ref_name.clone()))
                        .cloned()
                        .or_else(|| {
                            let ref_stem = Path::new(&ref_name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_lowercase();
                            moved_by_stem.get(&(sc_dir_key.clone(), ref_stem)).cloned()
                        })
                }),
            _ => sc_path.file_stem().and_then(|s| s.to_str()).and_then(|stem| {
                moved_by_stem
                    .get(&(sc_dir_key.clone(), stem.to_lowercase()))
                    .cloned()
            }),
        };

        let Some((target_dir, sys_name)) = dest_opt else {
            continue;
        };
        let target_path = target_dir.join(&sc_name);
        let target_key = target_path.to_string_lossy().to_lowercase();
        if target_path.exists() || claimed.contains(&target_key) {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name: sc_name,
                source_path: sc_path.display().to_string(),
                target_path: Some(target_path.display().to_string()),
                system_name: Some(sys_name),
                game_name: None,
                status: "skipped".to_string(),
                reason: Some("Sidecar file already exists in destination folder".to_string()),
            });
            continue;
        }
        claimed.insert(target_key);
        match move_file_cross_volume(&sc_path, &target_path) {
            Ok(()) => {
                moved_count += 1;
                items.push(IngestResultItem {
                    file_name: sc_name,
                    source_path: sc_path.display().to_string(),
                    target_path: Some(target_path.display().to_string()),
                    system_name: Some(sys_name),
                    game_name: None,
                    status: "moved".to_string(),
                    reason: Some("Disc sidecar paired with ROM".to_string()),
                });
            }
            Err(e) => {
                error_count += 1;
                items.push(IngestResultItem {
                    file_name: sc_name,
                    source_path: sc_path.display().to_string(),
                    target_path: Some(target_path.display().to_string()),
                    system_name: Some(sys_name),
                    game_name: None,
                    status: "error".to_string(),
                    reason: Some(e.to_string()),
                });
            }
        }
    }

    if !db_updates.is_empty() {
        let mut db = lock_mutex(db_arc)?;
        db.mark_roms_have(&db_updates)?;
    }

    Ok(IngestResult {
        total_files: total,
        moved_count,
        skipped_count,
        unmatched_count,
        error_count,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ParsedDat, ParsedRomEntry};

    #[test]
    fn ingests_matching_rom_into_linked_system_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"CHRONO_TRIGGER_TEST";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped_rom = drop_dir.join("ct.sfc");
        fs::write(&dropped_rom, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    entries: vec![ParsedRomEntry {
                        game_name: "Chrono Trigger (USA)".to_string(),
                        rom_name: "Chrono Trigger (USA).sfc".to_string(),
                        region: "USA".to_string(),
                        size: Some(rom_bytes.len() as i64),
                        crc: Some(crc),
                        md5: None,
                        sha1: None,
                        serial: None,
                    }],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_arc = Arc::new(Mutex::new(db));
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_arc,
            vec![dropped_rom.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert_eq!(res.error_count, 0);
        assert!(sys_dir.join("ct.sfc").exists());
        assert!(!dropped_rom.exists());
    }
}
