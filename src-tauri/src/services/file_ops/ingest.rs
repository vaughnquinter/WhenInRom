use crate::db::{Database, GlobalIngestRow};
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{IngestProgress, IngestResult, IngestResultItem};
use crate::portable::resolve_tool_path;
use crate::services::catalog::match_folder_to_catalog;
use crate::services::classify::classify_rom;
use crate::services::file_ops::sidecars::{
    parse_cue_referenced_files, parse_gdi_referenced_files, parse_m3u_referenced_files,
};
use crate::services::file_ops::{move_file_cross_volume, sanitize_filename};
use crate::services::one_g1r::{select_1g1r_ids, OneG1RCandidate};
use crate::services::scanner::filters::{is_candidate_rom_file, is_ignored_dir};
use crate::services::scanner::formats::{inspect_file, inspect_zip_bytes};
use crate::services::scanner::matcher::{
    extract_nintendo_disc_id, extract_region_hints, find_exact_hash_match, normalize_title_key,
    strip_rom_extensions,
};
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
        let global_rows = db.get_global_ingest_index()?;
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

    let (index, dat_sizes, sizes_needing_sha_md5, any_sizeless_no_crc, dat_extensions) =
        build_global_matcher_index(global_rows);

    let one_g1r_winners: Option<HashSet<i64>> =
        if settings.one_g1r_enabled && settings.one_g1r_filter_imports {
            Some(select_1g1r_ids(
                index.rows.iter().map(|r| OneG1RCandidate {
                    id: r.rom_id,
                    system_id: r.system_id,
                    game_name: &r.game_name,
                    rom_name: &r.rom_name,
                    region: &r.region,
                    status: "missing",
                }),
                &settings.one_g1r_region_order,
            ))
        } else {
            None
        };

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
            } else if is_candidate_rom_file(&p, &dat_extensions) {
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
                } else if is_candidate_rom_file(&fp, &dat_extensions) {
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
    let mut db_updates: Vec<(i64, String, String, i64, Option<String>)> = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut claimed_rom_indices: HashSet<usize> = HashSet::new();
    let mut moved_by_file: HashMap<(String, String), (PathBuf, String)> = HashMap::new();
    let mut moved_by_stem: HashMap<(String, String), (PathBuf, String)> = HashMap::new();

    for (file_idx, (src_path, cands)) in inspected.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            if !db_updates.is_empty() {
                if let Ok(mut db) = lock_mutex(db_arc) {
                    let _ = db.mark_roms_matched(&db_updates);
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
                            let _ = db.mark_roms_matched(&db_updates);
                        }
                    }
                    return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
                }

                let Some(ref member_name) = cand.archive_member else {
                    continue;
                };
                if !is_candidate_rom_file(Path::new(member_name), &dat_extensions) {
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
                let (idx, match_status, matched_size, matched_crc, nested_bytes) = if is_nested_zip {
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
                        if let Some((i, st)) = find_global_candidate_match(
                            inner_cand,
                            &src_path,
                            &index,
                            &claimed_rom_indices,
                        ) {
                            inner_match = Some((
                                i,
                                st,
                                inner_cand.size,
                                inner_cand
                                    .crc
                                    .clone()
                                    .or_else(|| inner_cand.headerless_crc.clone()),
                            ));
                            break;
                        }
                    }

                    let Some((i, st, sz, crc)) = inner_match else {
                        unmatched_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: None,
                            system_name: None,
                            game_name: None,
                            status: "unmatched".to_string(),
                            reason: Some("No match found in any imported DAT".to_string()),
                        });
                        continue;
                    };

                    (i, st, sz, crc, Some(inner_bytes))
                } else {
                    let Some((i, st)) =
                        find_global_candidate_match(cand, &src_path, &index, &claimed_rom_indices)
                    else {
                        unmatched_count += 1;
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: None,
                            system_name: None,
                            game_name: None,
                            status: "unmatched".to_string(),
                            reason: Some("No match found in any imported DAT".to_string()),
                        });
                        continue;
                    };
                    (
                        i,
                        st,
                        cand.size,
                        cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                        None,
                    )
                };

                claimed_rom_indices.insert(idx);
                let row = &index.rows[idx];
                let rom_id = row.rom_id;
                let sys_id = row.system_id;
                let sys_name = &row.system_name;
                let game_name = &row.game_name;
                if one_g1r_winners.as_ref().is_some_and(|w| !w.contains(&rom_id)) {
                    skipped_count += 1;
                    items.push(IngestResultItem {
                        file_name: member_fname,
                        source_path: format!("{} :: {}", src_str, member_name),
                        target_path: None,
                        system_name: Some(sys_name.clone()),
                        game_name: Some(game_name.clone()),
                        status: "skipped".to_string(),
                        reason: Some(
                            "Skipped by 1G1R import filter (not preferred region/revision)"
                                .to_string(),
                        ),
                    });
                    continue;
                }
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
                        db_updates.push((
                            rom_id,
                            match_status.to_string(),
                            target_str.clone(),
                            matched_size,
                            matched_crc,
                        ));
                        items.push(IngestResultItem {
                            file_name: member_fname,
                            source_path: format!("{} :: {}", src_str, member_name),
                            target_path: Some(target_str),
                            system_name: Some(sys_name.clone()),
                            game_name: Some(game_name.clone()),
                            status: "moved".to_string(),
                            reason: Some(if match_status == "have" {
                                "Extracted from ZIP pack (original ZIP kept)".to_string()
                            } else {
                                "Extracted from ZIP pack (matched by disc ID / filename)"
                                    .to_string()
                            }),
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

        let mut matched: Option<(usize, &'static str, &ScannedCandidate)> = None;
        for cand in &cands {
            if let Some((idx, st)) =
                find_global_candidate_match(cand, &src_path, &index, &claimed_rom_indices)
            {
                matched = Some((idx, st, cand));
                break;
            }
        }

        let Some((idx, match_status, cand)) = matched else {
            unmatched_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: None,
                game_name: None,
                status: "unmatched".to_string(),
                reason: Some("No match found in any imported DAT".to_string()),
            });
            continue;
        };

        claimed_rom_indices.insert(idx);
        let row = &index.rows[idx];
        let rom_id = row.rom_id;
        let sys_id = row.system_id;
        let sys_name = &row.system_name;
        let game_name = &row.game_name;
        if one_g1r_winners.as_ref().is_some_and(|w| !w.contains(&rom_id)) {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some(
                    "Skipped by 1G1R import filter (not preferred region/revision)".to_string(),
                ),
            });
            continue;
        }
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
                match_status.to_string(),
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
                reason: Some(if match_status == "have" {
                    "Already in the correct system folder".to_string()
                } else {
                    "Already in system folder (matched by disc ID / filename)".to_string()
                }),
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
                    match_status.to_string(),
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
                    reason: (match_status != "have")
                        .then(|| "Moved (matched by disc ID / filename)".to_string()),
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
        db.mark_roms_matched(&db_updates)?;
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

struct GlobalMatcherIndex {
    rows: Vec<GlobalIngestRow>,
    by_sha1: HashMap<String, Vec<usize>>,
    by_md5: HashMap<String, Vec<usize>>,
    by_crc: HashMap<String, Vec<usize>>,
    by_game_id: HashMap<String, Vec<usize>>,
    by_rom_name: HashMap<String, Vec<usize>>,
    by_stem: HashMap<String, Vec<usize>>,
    by_title_key: HashMap<String, Vec<usize>>,
}

fn build_global_matcher_index(
    global_rows: Vec<GlobalIngestRow>,
) -> (
    GlobalMatcherIndex,
    HashSet<i64>,
    HashSet<i64>,
    bool,
    HashSet<String>,
) {
    let mut by_sha1: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_md5: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_crc: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_game_id: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_rom_name: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_title_key: HashMap<String, Vec<usize>> = HashMap::new();
    let mut dat_sizes: HashSet<i64> = HashSet::new();
    let mut sizes_needing_sha_md5: HashSet<i64> = HashSet::new();
    let mut dat_extensions: HashSet<String> = HashSet::new();
    let mut any_sizeless_no_crc = false;
    let mut rows: Vec<GlobalIngestRow> = Vec::with_capacity(global_rows.len());

    for (idx, row) in global_rows.into_iter().enumerate() {
        if let Some(ext) = Path::new(&row.rom_name)
            .extension()
            .and_then(|s| s.to_str())
        {
            dat_extensions.insert(ext.to_lowercase());
        }
        if let Some(sz) = row.size {
            dat_sizes.insert(sz);
        }
        if row.crc.is_none() {
            if let Some(sz) = row.size {
                sizes_needing_sha_md5.insert(sz);
            } else {
                any_sizeless_no_crc = true;
            }
        }
        if let Some(ref s) = row.sha1 {
            by_sha1.entry(s.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref m) = row.md5 {
            by_md5.entry(m.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref c) = row.crc {
            by_crc.entry(c.to_lowercase()).or_default().push(idx);
        }
        if let Some(gid) = row.serial.as_deref().and_then(extract_nintendo_disc_id) {
            by_game_id.entry(gid).or_default().push(idx);
        }
        by_rom_name
            .entry(row.rom_name.to_lowercase())
            .or_default()
            .push(idx);

        let rom_stem = strip_rom_extensions(&row.rom_name).to_lowercase();
        if !rom_stem.is_empty() {
            by_stem.entry(rom_stem).or_default().push(idx);
        }
        let game_lower = row.game_name.to_lowercase();
        if !game_lower.is_empty() {
            by_stem.entry(game_lower).or_default().push(idx);
        }

        let title_key = normalize_title_key(&row.game_name);
        if title_key.len() >= 3 {
            by_title_key.entry(title_key).or_default().push(idx);
        }
        rows.push(row);
    }

    (
        GlobalMatcherIndex {
            rows,
            by_sha1,
            by_md5,
            by_crc,
            by_game_id,
            by_rom_name,
            by_stem,
            by_title_key,
        },
        dat_sizes,
        sizes_needing_sha_md5,
        any_sizeless_no_crc,
        dat_extensions,
    )
}

fn extension_family(ext: &str) -> Option<&'static str> {
    match ext {
        "chd" | "rvz" | "wbfs" | "cso" | "ciso" | "pbp" | "iso" | "cue" | "gdi" | "img"
        | "gcm" | "gcz" | "mdf" | "mds" => Some("disc"),
        "sfc" | "smc" | "swc" | "fig" | "bs" => Some("snes"),
        "n64" | "z64" | "v64" => Some("n64"),
        "md" | "gen" | "smd" => Some("megadrive"),
        "nes" | "unf" | "unif" => Some("nes"),
        "fds" => Some("fds"),
        "gb" => Some("gb"),
        "gbc" => Some("gbc"),
        "gba" => Some("gba"),
        "nds" | "dsi" => Some("nds"),
        "3ds" | "cia" | "cci" => Some("3ds"),
        "vb" => Some("vb"),
        "sms" => Some("sms"),
        "gg" => Some("gg"),
        "32x" => Some("32x"),
        "sg" => Some("sg1000"),
        "pce" => Some("pce"),
        "ngp" => Some("ngp"),
        "ngc" => Some("ngpc"),
        "ws" => Some("ws"),
        "wsc" => Some("wsc"),
        "a26" => Some("a2600"),
        "a52" => Some("a5200"),
        "a78" => Some("a7800"),
        "lnx" => Some("lynx"),
        "j64" | "jag" => Some("jaguar"),
        "col" => Some("coleco"),
        "vec" => Some("vectrex"),
        _ => None,
    }
}

fn is_compatible_extension(cand_ext: &str, dat_rom_name: &str) -> bool {
    if cand_ext.is_empty() {
        return true;
    }
    let dat_ext = Path::new(dat_rom_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    if dat_ext.is_empty() || cand_ext == dat_ext {
        return true;
    }
    // `.bin` appears in both disc Redump DATs and Genesis/Atari No-Intro DATs.
    if dat_ext == "bin" {
        return matches!(
            extension_family(cand_ext),
            Some("disc" | "megadrive" | "a2600" | "a5200" | "a7800")
        );
    }
    if cand_ext == "bin" {
        return matches!(
            extension_family(&dat_ext),
            Some("disc" | "megadrive" | "a2600" | "a5200" | "a7800")
        );
    }
    match (extension_family(cand_ext), extension_family(&dat_ext)) {
        (Some(cf), Some(df)) => cf == df,
        _ => false,
    }
}

fn disambiguate_pool(
    mut pool: Vec<usize>,
    cand_ext: &str,
    parent_system_hint: Option<&str>,
    rows: &[GlobalIngestRow],
) -> Vec<usize> {
    if pool.is_empty() {
        return pool;
    }
    if let Some(hint) = parent_system_hint {
        let hinted: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&i| rows[i].system_name.eq_ignore_ascii_case(hint))
            .collect();
        if !hinted.is_empty() {
            pool = hinted;
        }
    }
    let ext_filtered: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&i| is_compatible_extension(cand_ext, &rows[i].rom_name))
        .collect();
    if !ext_filtered.is_empty() {
        pool = ext_filtered;
    }
    pool
}

fn pool_has_single_system(pool: &[usize], rows: &[GlobalIngestRow]) -> bool {
    let Some(&first) = pool.first() else {
        return false;
    };
    let sys_id = rows[first].system_id;
    pool.iter().all(|&i| rows[i].system_id == sys_id)
}

fn match_global_by_disc_header(
    cand: &ScannedCandidate,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let gid = cand.disc_game_id.as_deref()?;
    let list = index.by_game_id.get(&gid.to_lowercase())?;
    let mut pool: Vec<usize> = list
        .iter()
        .copied()
        .filter(|i| !claimed_rom_indices.contains(i))
        .collect();
    if pool.is_empty() {
        return None;
    }

    if let Some(dnum) = cand.disc_num {
        let disc_filtered: Vec<usize> = if dnum > 0 {
            let tag = format!("(disc {}", dnum + 1);
            pool.iter()
                .copied()
                .filter(|&i| index.rows[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| {
                    let g = index.rows[i].game_name.to_lowercase();
                    !g.contains("(disc ") || g.contains("(disc 1)")
                })
                .collect()
        };
        if !disc_filtered.is_empty() {
            pool = disc_filtered;
        }
    }

    if let Some(rev) = cand.disc_rev {
        let rev_filtered: Vec<usize> = if rev > 0 {
            let tag = format!("(rev {})", rev);
            pool.iter()
                .copied()
                .filter(|&i| index.rows[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| !index.rows[i].game_name.to_lowercase().contains("(rev "))
                .collect()
        };
        if !rev_filtered.is_empty() {
            pool = rev_filtered;
        }
    }

    pool.first().copied()
}

fn match_global_title_bucket(
    title_raw: &str,
    hints: &[&'static str],
    cand_ext: &str,
    parent_system_hint: Option<&str>,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let title_key = normalize_title_key(title_raw);
    if title_key.len() < 3 {
        return None;
    }
    let bucket = index.by_title_key.get(&title_key)?;
    let unclaimed: Vec<usize> = bucket
        .iter()
        .copied()
        .filter(|i| !claimed_rom_indices.contains(i))
        .collect();
    let pool = disambiguate_pool(unclaimed, cand_ext, parent_system_hint, &index.rows);
    if !pool_has_single_system(&pool, &index.rows) {
        return None;
    }

    let retail_pool: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&i| index.rows[i].classification == "retail")
        .collect();
    let final_pool = if !retail_pool.is_empty() {
        retail_pool
    } else {
        pool
    };

    if !hints.is_empty() {
        final_pool.into_iter().find(|&idx| {
            let reg_lower = index.rows[idx].region.to_lowercase();
            hints
                .iter()
                .any(|h| reg_lower.contains(&h.to_lowercase()))
        })
    } else {
        final_pool
            .iter()
            .copied()
            .find(|&idx| {
                let reg_lower = index.rows[idx].region.to_lowercase();
                reg_lower.contains("usa") || reg_lower.contains("world")
            })
            .or_else(|| final_pool.first().copied())
    }
}

fn find_global_candidate_match(
    cand: &ScannedCandidate,
    src_path: &Path,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<(usize, &'static str)> {
    if let Some(idx) = find_exact_hash_match(
        cand,
        &index.by_sha1,
        &index.by_md5,
        &index.by_crc,
        |i, crc_sz| {
            if claimed_rom_indices.contains(&i) {
                return false;
            }
            match crc_sz {
                None => true,
                Some(sz_opt) => {
                    index.rows[i].size.is_none()
                        || sz_opt.is_none()
                        || index.rows[i].size == sz_opt
                }
            }
        },
    ) {
        return Some((idx, "have"));
    }

    if let Some(idx) = match_global_by_disc_header(cand, index, claimed_rom_indices) {
        return Some((idx, "bad_hash"));
    }

    let lookup_name = cand
        .archive_member
        .as_deref()
        .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
        .unwrap_or(&cand.file_name);
    let lookup_lower = lookup_name.to_lowercase();
    let cand_ext = Path::new(lookup_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let parent_system_hint = src_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .and_then(match_folder_to_catalog)
        .map(|cat| cat.system_name);

    if let Some(list) = index.by_rom_name.get(&lookup_lower) {
        let unclaimed: Vec<usize> = list
            .iter()
            .copied()
            .filter(|i| !claimed_rom_indices.contains(i))
            .collect();
        let pool = disambiguate_pool(unclaimed, &cand_ext, parent_system_hint, &index.rows);
        if pool_has_single_system(&pool, &index.rows) {
            if let Some(&idx) = pool.first() {
                return Some((idx, "bad_hash"));
            }
        }
    }

    let stem = strip_rom_extensions(lookup_name);
    let stem_lower = stem.to_lowercase();
    if let Some(list) = index.by_stem.get(&stem_lower) {
        let unclaimed: Vec<usize> = list
            .iter()
            .copied()
            .filter(|i| !claimed_rom_indices.contains(i))
            .collect();
        let pool = disambiguate_pool(unclaimed, &cand_ext, parent_system_hint, &index.rows);
        if pool_has_single_system(&pool, &index.rows) {
            if let Some(&idx) = pool.first() {
                return Some((idx, "bad_hash"));
            }
        }
    }

    let cand_class = classify_rom(stem, lookup_name);
    if !matches!(
        cand_class.as_str(),
        "bios" | "homebrew" | "prototype" | "hack"
    ) {
        let hints = extract_region_hints(lookup_name);
        if let Some(idx) = match_global_title_bucket(
            stem,
            &hints,
            &cand_ext,
            parent_system_hint,
            index,
            claimed_rom_indices,
        )
        .or_else(|| {
            cand.disc_title.as_deref().and_then(|dt| {
                match_global_title_bucket(
                    dt,
                    &hints,
                    &cand_ext,
                    parent_system_hint,
                    index,
                    claimed_rom_indices,
                )
            })
        }) {
            return Some((idx, "bad_hash"));
        }
    }

    None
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

    #[test]
    fn ingests_fallback_title_match_and_marks_bad_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let psx_dir = tmp.path().join("psx");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&psx_dir).unwrap();

        let dropped_chd = drop_dir.join("Ridge Racer (USA).chd");
        let mut chd_bytes = b"MComprHD\0\0\0\0\0\0\0\x05".to_vec();
        chd_bytes.resize(128, 0xAA);
        fs::write(&dropped_chd, &chd_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/psx.dat",
                &ParsedDat {
                    name: "Sony - PlayStation".to_string(),
                    description: "PSX".to_string(),
                    version: "2026".to_string(),
                    entries: vec![ParsedRomEntry {
                        game_name: "Ridge Racer (USA)".to_string(),
                        rom_name: "Ridge Racer (USA) (Track 1).bin".to_string(),
                        region: "USA".to_string(),
                        size: Some(999_999),
                        crc: Some("deadbeef".to_string()),
                        md5: None,
                        sha1: None,
                        serial: None,
                    }],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &psx_dir.display().to_string())
            .unwrap();

        let db_arc = Arc::new(Mutex::new(db));
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_arc,
            vec![dropped_chd.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert_eq!(res.unmatched_count, 0);
        assert!(psx_dir.join("Ridge Racer (USA).chd").exists());

        let guard = db_arc.lock().unwrap();
        let roms = guard.get_system_roms_raw(sys_id).unwrap();
        assert_eq!(roms[0].status, "bad_hash");
    }

    #[test]
    fn disambiguates_cross_system_fallback_by_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let snes_dir = tmp.path().join("snes");
        let md_dir = tmp.path().join("md");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&snes_dir).unwrap();
        fs::create_dir_all(&md_dir).unwrap();

        let dropped_sfc = drop_dir.join("Mortal Kombat (USA).sfc");
        fs::write(&dropped_sfc, b"MODIFIED_SNES_ROM").unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let snes_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - Super Nintendo Entertainment System".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    entries: vec![ParsedRomEntry {
                        game_name: "Mortal Kombat (USA)".to_string(),
                        rom_name: "Mortal Kombat (USA).sfc".to_string(),
                        region: "USA".to_string(),
                        size: Some(12345),
                        crc: Some("11111111".to_string()),
                        md5: None,
                        sha1: None,
                        serial: None,
                    }],
                },
            )
            .unwrap();
        let md_id = db
            .insert_system(
                "dats/md.dat",
                &ParsedDat {
                    name: "Sega - Mega Drive - Genesis".to_string(),
                    description: "Genesis".to_string(),
                    version: "2026".to_string(),
                    entries: vec![ParsedRomEntry {
                        game_name: "Mortal Kombat (USA)".to_string(),
                        rom_name: "Mortal Kombat (USA).md".to_string(),
                        region: "USA".to_string(),
                        size: Some(23456),
                        crc: Some("22222222".to_string()),
                        md5: None,
                        sha1: None,
                        serial: None,
                    }],
                },
            )
            .unwrap();
        db.set_system_folder(snes_id, &snes_dir.display().to_string())
            .unwrap();
        db.set_system_folder(md_id, &md_dir.display().to_string())
            .unwrap();

        let db_arc = Arc::new(Mutex::new(db));
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_arc,
            vec![dropped_sfc.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert!(snes_dir.join("Mortal Kombat (USA).sfc").exists());
        assert!(!md_dir.join("Mortal Kombat (USA).sfc").exists());
    }

    #[test]
    fn skips_non_preferred_region_when_1g1r_import_filter_enabled() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let snes_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&snes_dir).unwrap();

        let usa_bytes = b"CHRONO_TRIGGER_USA";
        let eur_bytes = b"CHRONO_TRIGGER_EUR";
        let usa_crc = format!("{:08x}", crc32fast::hash(usa_bytes));
        let eur_crc = format!("{:08x}", crc32fast::hash(eur_bytes));

        let usa_file = drop_dir.join("Chrono Trigger (USA).sfc");
        let eur_file = drop_dir.join("Chrono Trigger (Europe).sfc");
        fs::write(&usa_file, usa_bytes).unwrap();
        fs::write(&eur_file, eur_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.one_g1r_enabled = true;
        settings.one_g1r_filter_imports = true;
        settings.one_g1r_region_order = "USA,World,Europe,Japan,Other".to_string();
        db.save_settings(&settings).unwrap();

        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - Super Nintendo Entertainment System".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    entries: vec![
                        ParsedRomEntry {
                            game_name: "Chrono Trigger (USA)".to_string(),
                            rom_name: "Chrono Trigger (USA).sfc".to_string(),
                            region: "USA".to_string(),
                            size: Some(usa_bytes.len() as i64),
                            crc: Some(usa_crc),
                            md5: None,
                            sha1: None,
                            serial: None,
                        },
                        ParsedRomEntry {
                            game_name: "Chrono Trigger (Europe)".to_string(),
                            rom_name: "Chrono Trigger (Europe).sfc".to_string(),
                            region: "Europe".to_string(),
                            size: Some(eur_bytes.len() as i64),
                            crc: Some(eur_crc),
                            md5: None,
                            sha1: None,
                            serial: None,
                        },
                    ],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &snes_dir.display().to_string())
            .unwrap();

        let db_arc = Arc::new(Mutex::new(db));
        let cancel = AtomicBool::new(false);

        let eur_res = ingest_dropped_paths(
            &db_arc,
            vec![eur_file.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(eur_res.moved_count, 0);
        assert_eq!(eur_res.skipped_count, 1);
        assert!(eur_file.exists());
        assert!(!snes_dir.join("Chrono Trigger (Europe).sfc").exists());

        let usa_res = ingest_dropped_paths(
            &db_arc,
            vec![usa_file.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(usa_res.moved_count, 1);
        assert!(snes_dir.join("Chrono Trigger (USA).sfc").exists());
    }
}
