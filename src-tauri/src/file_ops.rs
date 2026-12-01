use crate::db::Database;
use crate::models::{
    FileOpItem, FileOpPreview, FileOpResult, IngestProgress, IngestResult, IngestResultItem,
    OrganizeOptions,
};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

fn split_matched_path(raw: &str) -> (&str, Option<&str>) {
    match raw.split_once(" :: ") {
        Some((p, m)) => (p.trim(), Some(m.trim())),
        None => (raw.trim(), None),
    }
}

fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    base.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn is_case_only_rename(src: &Path, dst: &Path) -> bool {
    let s = src.to_string_lossy();
    let d = dst.to_string_lossy();
    s != d && s.eq_ignore_ascii_case(&d)
}

fn is_single_member_zip(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return false;
    };
    let mut file_count = 0usize;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index_raw(i) {
            if !entry.is_dir() {
                file_count += 1;
                if file_count > 1 {
                    return false;
                }
            }
        }
    }
    file_count == 1
}

fn move_file_cross_volume(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(src, dst)?;
            fs::remove_file(src)?;
            Ok(())
        }
    }
}

fn unique_dest_path(dir: &Path, file_name: &str, claimed: &mut HashSet<String>) -> PathBuf {
    let candidate = dir.join(file_name);
    let key = candidate.to_string_lossy().to_lowercase();
    if !candidate.exists() && !claimed.contains(&key) {
        claimed.insert(key);
        return candidate;
    }

    let path_obj = Path::new(file_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path_obj.extension().and_then(|s| s.to_str());

    for n in 1..=999 {
        let numbered = match ext {
            Some(e) if !e.is_empty() => format!("{} ({}).{}", stem, n, e),
            _ => format!("{} ({})", stem, n),
        };
        let p = dir.join(&numbered);
        let k = p.to_string_lossy().to_lowercase();
        if !p.exists() && !claimed.contains(&k) {
            claimed.insert(k);
            return p;
        }
    }
    candidate
}

pub fn build_rename_preview(db: &Database, system_id: i64) -> Result<FileOpPreview, String> {
    let roms = db.get_system_roms_raw(system_id).map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;

    for rom in roms {
        if rom.status != "have" {
            continue;
        }
        let Some(ref matched_raw) = rom.matched_file_path else {
            continue;
        };

        let (disk_str, member_opt) = split_matched_path(matched_raw);
        let src_path = PathBuf::from(disk_str);
        if !src_path.exists() {
            skip_count += 1;
            items.push(FileOpItem {
                id: rom.id,
                source_path: disk_str.to_string(),
                target_path: String::new(),
                label: rom.game_name.clone(),
                status: "skip".to_string(),
                reason: Some("Source file not found on disk".to_string()),
            });
            continue;
        }

        let Some(parent) = src_path.parent() else {
            continue;
        };

        let target_file_name = if member_opt.is_some() {
            let ext = src_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "zip" || !is_single_member_zip(&src_path) {
                skip_count += 1;
                items.push(FileOpItem {
                    id: rom.id,
                    source_path: disk_str.to_string(),
                    target_path: String::new(),
                    label: rom.game_name.clone(),
                    status: "skip".to_string(),
                    reason: Some("Multi-file or non-ZIP archive ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â skipped for safety".to_string()),
                });
                continue;
            }
            let rom_stem = Path::new(&rom.rom_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&rom.game_name);
            let base = sanitize_filename(rom_stem);
            if base.is_empty() {
                continue;
            }
            format!("{}.{}", base, ext)
        } else {
            let mut canonical = sanitize_filename(&rom.rom_name);
            if canonical.is_empty() {
                continue;
            }
            if Path::new(&canonical).extension().is_none() {
                if let Some(ext) = src_path.extension().and_then(|s| s.to_str()) {
                    canonical = format!("{}.{}", canonical, ext);
                }
            }
            canonical
        };

        let target_path = parent.join(&target_file_name);
        if src_path == target_path {
            continue;
        }

        let target_key = target_path.to_string_lossy().to_lowercase();
        let collision = claimed.contains(&target_key)
            || (target_path.exists() && !is_case_only_rename(&src_path, &target_path));

        if collision {
            skip_count += 1;
            items.push(FileOpItem {
                id: rom.id,
                source_path: disk_str.to_string(),
                target_path: target_path.display().to_string(),
                label: rom.game_name.clone(),
                status: "skip".to_string(),
                reason: Some("Target filename already exists".to_string()),
            });
            continue;
        }

        claimed.insert(target_key);
        ready_count += 1;
        items.push(FileOpItem {
            id: rom.id,
            source_path: disk_str.to_string(),
            target_path: target_path.display().to_string(),
            label: rom.game_name.clone(),
            status: "ready".to_string(),
            reason: None,
        });
    }

    Ok(FileOpPreview {
        action: "canonical_rename".to_string(),
        ready_count,
        skip_count,
        items,
    })
}

pub fn apply_canonical_rename(db: &mut Database, system_id: i64) -> Result<FileOpResult, String> {
    let preview = build_rename_preview(db, system_id)?;
    let roms = db.get_system_roms_raw(system_id).map_err(|e| e.to_string())?;
    let rom_map: HashMap<i64, String> = roms
        .into_iter()
        .filter_map(|r| r.matched_file_path.map(|p| (r.id, p)))
        .collect();

    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut db_updates: Vec<(i64, String)> = Vec::new();

    for item in preview.items {
        if item.status != "ready" {
            continue;
        }
        let src = Path::new(&item.source_path);
        let dst = Path::new(&item.target_path);

        if dst.exists() && !is_case_only_rename(src, dst) {
            skipped += 1;
            continue;
        }

        match fs::rename(src, dst) {
            Ok(()) => {
                succeeded += 1;
                let new_matched = match rom_map.get(&item.id).and_then(|m| split_matched_path(m).1) {
                    Some(member) => format!("{} :: {}", item.target_path, member),
                    None => item.target_path.clone(),
                };
                db_updates.push((item.id, new_matched));
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.source_path, e));
            }
        }
    }

    db.update_matched_rom_paths(&db_updates)
        .map_err(|e| e.to_string())?;

    Ok(FileOpResult {
        succeeded,
        skipped,
        failed,
        errors,
    })
}


pub fn build_move_wrong_system_preview(
    db: &Database,
    system_id: Option<i64>,
) -> Result<FileOpPreview, String> {
    let extras = db.get_extras(system_id).map_err(|e| e.to_string())?;
    let systems = db.get_systems().map_err(|e| e.to_string())?;
    let folder_by_sys: HashMap<String, String> = systems
        .into_iter()
        .filter_map(|s| s.rom_folder.map(|f| (s.name.to_lowercase(), f)))
        .collect();

    let mut items = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut seen_src: HashSet<String> = HashSet::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;

    for ex in extras {
        if ex.classification != "wrong_system" {
            continue;
        }
        let src_key = ex.file_path.to_lowercase();
        if !seen_src.insert(src_key) {
            continue;
        }
        let src_path = PathBuf::from(&ex.file_path);
        if !src_path.exists() {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: String::new(),
                label: ex.file_name.clone(),
                status: "skip".to_string(),
                reason: Some("Source file not found on disk".to_string()),
            });
            continue;
        }

        if ex.archive_member.is_some() {
            let ext = src_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "zip" || !is_single_member_zip(&src_path) {
                skip_count += 1;
                items.push(FileOpItem {
                    id: ex.id,
                    source_path: ex.file_path.clone(),
                    target_path: String::new(),
                    label: ex.file_name.clone(),
                    status: "skip".to_string(),
                    reason: Some("Multi-file or non-ZIP archive ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â skipped for safety".to_string()),
                });
                continue;
            }
        }

        let Some(ref target_sys) = ex.matched_system_name else {
            continue;
        };
        let Some(target_folder) = folder_by_sys.get(&target_sys.to_lowercase()) else {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: String::new(),
                label: format!("{} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {}", ex.file_name, target_sys),
                status: "skip".to_string(),
                reason: Some(format!("No ROM folder linked for {}", target_sys)),
            });
            continue;
        };

        let target_dir = Path::new(target_folder);
        if !target_dir.is_dir() {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: String::new(),
                label: format!("{} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {}", ex.file_name, target_sys),
                status: "skip".to_string(),
                reason: Some("Target system folder does not exist".to_string()),
            });
            continue;
        }

        let target_path = target_dir.join(&ex.file_name);
        let target_key = target_path.to_string_lossy().to_lowercase();
        if target_path.exists() || claimed.contains(&target_key) {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: target_path.display().to_string(),
                label: format!("{} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {}", ex.file_name, target_sys),
                status: "skip".to_string(),
                reason: Some("File already exists in target folder".to_string()),
            });
            continue;
        }

        claimed.insert(target_key);
        ready_count += 1;
        items.push(FileOpItem {
            id: ex.id,
            source_path: ex.file_path.clone(),
            target_path: target_path.display().to_string(),
            label: format!("{} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {}", ex.file_name, target_sys),
            status: "ready".to_string(),
            reason: None,
        });
    }

    Ok(FileOpPreview {
        action: "move_wrong_system".to_string(),
        ready_count,
        skip_count,
        items,
    })
}

pub fn apply_move_wrong_system(
    db: &mut Database,
    system_id: Option<i64>,
) -> Result<FileOpResult, String> {
    let preview = build_move_wrong_system_preview(db, system_id)?;
    execute_move_preview(db, preview)
}

pub fn build_move_duplicates_preview(
    db: &Database,
    system_id: Option<i64>,
) -> Result<FileOpPreview, String> {
    let extras = db.get_extras(system_id).map_err(|e| e.to_string())?;
    let systems = db.get_systems().map_err(|e| e.to_string())?;
    let folder_by_id: HashMap<i64, String> = systems
        .into_iter()
        .filter_map(|s| s.rom_folder.map(|f| (s.id, f)))
        .collect();

    let mut items = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut seen_src: HashSet<String> = HashSet::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;

    for ex in extras {
        if ex.classification != "duplicate" {
            continue;
        }
        let src_key = ex.file_path.to_lowercase();
        if !seen_src.insert(src_key) {
            continue;
        }
        let src_path = PathBuf::from(&ex.file_path);
        if !src_path.exists() {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: String::new(),
                label: ex.file_name.clone(),
                status: "skip".to_string(),
                reason: Some("Source file not found on disk".to_string()),
            });
            continue;
        }

        if ex.archive_member.is_some() {
            let ext = src_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "zip" || !is_single_member_zip(&src_path) {
                skip_count += 1;
                items.push(FileOpItem {
                    id: ex.id,
                    source_path: ex.file_path.clone(),
                    target_path: String::new(),
                    label: ex.file_name.clone(),
                    status: "skip".to_string(),
                    reason: Some("Multi-file or non-ZIP archive ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â skipped for safety".to_string()),
                });
                continue;
            }
        }

        let Some(sys_folder) = folder_by_id.get(&ex.system_id) else {
            skip_count += 1;
            items.push(FileOpItem {
                id: ex.id,
                source_path: ex.file_path.clone(),
                target_path: String::new(),
                label: ex.file_name.clone(),
                status: "skip".to_string(),
                reason: Some("System has no linked ROM folder".to_string()),
            });
            continue;
        };

        let dup_dir = Path::new(sys_folder).join("_duplicates");
        let target_path = unique_dest_path(&dup_dir, &ex.file_name, &mut claimed);
        ready_count += 1;
        items.push(FileOpItem {
            id: ex.id,
            source_path: ex.file_path.clone(),
            target_path: target_path.display().to_string(),
            label: ex.matched_game_name.unwrap_or_else(|| ex.file_name.clone()),
            status: "ready".to_string(),
            reason: None,
        });
    }

    Ok(FileOpPreview {
        action: "move_duplicates".to_string(),
        ready_count,
        skip_count,
        items,
    })
}

pub fn apply_move_duplicates(
    db: &mut Database,
    system_id: Option<i64>,
) -> Result<FileOpResult, String> {
    let preview = build_move_duplicates_preview(db, system_id)?;
    execute_move_preview(db, preview)
}

fn execute_move_preview(db: &mut Database, preview: FileOpPreview) -> Result<FileOpResult, String> {
    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut moved_ids: Vec<i64> = Vec::new();

    for item in preview.items {
        if item.status != "ready" {
            continue;
        }
        let src = Path::new(&item.source_path);
        let dst = Path::new(&item.target_path);

        if dst.exists() {
            skipped += 1;
            continue;
        }

        match move_file_cross_volume(src, dst) {
            Ok(()) => {
                succeeded += 1;
                moved_ids.push(item.id);
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.source_path, e));
            }
        }
    }

    db.delete_scanned_extras_by_ids(&moved_ids)
        .map_err(|e| e.to_string())?;

    Ok(FileOpResult {
        succeeded,
        skipped,
        failed,
        errors,
    })
}


fn compute_target_system_dir(
    main_root: &Path,
    system_name: &str,
    current_folder: Option<&str>,
    options: &OrganizeOptions,
) -> PathBuf {
    let (mfg, short_console) = crate::catalog::split_manufacturer_and_console(system_name);
    let mfg_clean = sanitize_filename(&mfg);
    let short_clean = sanitize_filename(&short_console);
    let full_clean = sanitize_filename(system_name);

    let current_dir_name = current_folder
        .and_then(|f| Path::new(f).file_name().and_then(|s| s.to_str()))
        .map(|s| s.to_string());

    if options.nest_by_manufacturer {
        let console_part = if options.rename_folders {
            short_clean
        } else {
            current_dir_name.unwrap_or(short_clean)
        };
        main_root.join(mfg_clean).join(console_part)
    } else {
        let console_part = if options.rename_folders {
            full_clean
        } else {
            current_dir_name.unwrap_or(full_clean)
        };
        main_root.join(console_part)
    }
}

pub fn build_organize_preview(
    db: &Database,
    options: &OrganizeOptions,
) -> Result<FileOpPreview, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    let main_str = settings.main_rom_folder.trim();
    if main_str.is_empty() {
        return Err("Set a Main ROMs Folder first before organizing.".to_string());
    }
    let main_root = PathBuf::from(main_str);
    if !main_root.is_dir() {
        return Err(format!("Main ROMs Folder does not exist: {}", main_str));
    }

    let systems = db.get_systems().map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;

    for sys in systems {
        let target_dir = compute_target_system_dir(
            &main_root,
            &sys.name,
            sys.rom_folder.as_deref(),
            options,
        );

        let existing_src = sys
            .rom_folder
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir());

        match existing_src {
            None => {
                if !options.create_missing_folders {
                    continue;
                }
                let action_label = if target_dir.exists() {
                    format!("Link existing folder ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â {}", sys.name)
                } else {
                    format!("Create folder ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â {}", sys.name)
                };
                ready_count += 1;
                items.push(FileOpItem {
                    id: sys.id,
                    source_path: "(missing)".to_string(),
                    target_path: target_dir.display().to_string(),
                    label: action_label,
                    status: "ready".to_string(),
                    reason: None,
                });
            }
            Some(src_dir) => {
                if !options.rename_folders && !options.nest_by_manufacturer {
                    continue;
                }
                if src_dir == target_dir {
                    continue;
                }
                let is_merge =
                    target_dir.exists() && !is_case_only_rename(&src_dir, &target_dir);
                if target_dir.starts_with(&src_dir) {
                    skip_count += 1;
                    items.push(FileOpItem {
                        id: sys.id,
                        source_path: src_dir.display().to_string(),
                        target_path: target_dir.display().to_string(),
                        label: sys.name.clone(),
                        status: "skip".to_string(),
                        reason: Some("Destination is inside source folder".to_string()),
                    });
                    continue;
                }
                ready_count += 1;
                items.push(FileOpItem {
                    id: sys.id,
                    source_path: src_dir.display().to_string(),
                    target_path: target_dir.display().to_string(),
                    label: if is_merge {
                        format!("{} (merge non-conflicting files)", sys.name)
                    } else {
                        sys.name.clone()
                    },
                    status: "ready".to_string(),
                    reason: None,
                });
            }
        }
    }

    Ok(FileOpPreview {
        action: "organize_collection".to_string(),
        ready_count,
        skip_count,
        items,
    })
}

fn merge_dir_non_destructive(src: &Path, dst: &Path) -> Result<(usize, usize), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let mut moved = 0usize;
    let mut skipped = 0usize;

    let files: Vec<PathBuf> = WalkDir::new(src)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();

    for file_path in files {
        let Ok(rel) = file_path.strip_prefix(src) else {
            continue;
        };
        let target_file = dst.join(rel);
        if target_file.exists() {
            skipped += 1;
            continue;
        }
        move_file_cross_volume(&file_path, &target_file).map_err(|e| e.to_string())?;
        moved += 1;
    }

    // Remove directories bottom-up only if completely empty
    for dir in WalkDir::new(src)
        .contents_first(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
    {
        let _ = fs::remove_dir(dir.path());
    }
    Ok((moved, skipped))
}

pub fn apply_organize_collection(
    db: &mut Database,
    options: &OrganizeOptions,
) -> Result<FileOpResult, String> {
    let preview = build_organize_preview(db, options)?;
    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();

    for item in preview.items {
        if item.status != "ready" {
            continue;
        }
        let target_dir = PathBuf::from(&item.target_path);

        if item.source_path == "(missing)" {
            match fs::create_dir_all(&target_dir) {
                Ok(()) => {
                    if let Err(e) = db.set_system_folder(item.id, &item.target_path) {
                        failed += 1;
                        errors.push(format!("{}: {}", item.label, e));
                    } else {
                        succeeded += 1;
                    }
                }
                Err(e) => {
                    failed += 1;
                    errors.push(format!("{}: {}", item.target_path, e));
                }
            }
            continue;
        }

        let src_dir = PathBuf::from(&item.source_path);
        if !src_dir.is_dir() {
            skipped += 1;
            continue;
        }

        if let Some(parent) = target_dir.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                failed += 1;
                errors.push(format!("{}: {}", item.target_path, e));
                continue;
            }
        }

        let can_direct_rename =
            !target_dir.exists() || is_case_only_rename(&src_dir, &target_dir);

        let moved_ok = if can_direct_rename {
            match fs::rename(&src_dir, &target_dir) {
                Ok(()) => Ok(()),
                Err(_) => merge_dir_non_destructive(&src_dir, &target_dir).map(|_| ()),
            }
        } else {
            merge_dir_non_destructive(&src_dir, &target_dir).map(|_| ())
        };

        match moved_ok {
            Ok(()) => {
                if let Err(e) = db.rewrite_system_folder_paths(
                    item.id,
                    &item.source_path,
                    &item.target_path,
                ) {
                    failed += 1;
                    errors.push(format!("{}: {}", item.label, e));
                } else {
                    succeeded += 1;
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.label, e));
            }
        }
    }

    Ok(FileOpResult {
        succeeded,
        skipped,
        failed,
        errors,
    })
}


pub fn ingest_dropped_paths(
    app: &AppHandle,
    db_arc: &Arc<Mutex<Database>>,
    paths: Vec<String>,
    cancel_flag: &std::sync::atomic::AtomicBool,
) -> Result<IngestResult, String> {
    let _ = app.emit(
        "ingest-progress",
        IngestProgress {
            phase: "discovering".to_string(),
            current: 0,
            total: 0,
            current_file: "Scanning dropped items...".to_string(),
            moved_count: 0,
            skipped_count: 0,
            unmatched_count: 0,
        },
    );

    let (systems, settings, global_rows) = {
        let db = db_arc.lock().map_err(|e| e.to_string())?;
        let systems = db.get_systems().map_err(|e| e.to_string())?;
        let settings = db.get_settings().map_err(|e| e.to_string())?;
        let global_rows = db.get_global_hash_index().map_err(|e| e.to_string())?;
        (systems, settings, global_rows)
    };

    if global_rows.is_empty() {
        return Err("No DATs imported yet. Import or preload DATs in Settings first.".to_string());
    }

    let folder_by_sys_id: HashMap<i64, String> = systems
        .into_iter()
        .filter_map(|s| s.rom_folder.map(|f| (s.id, f)))
        .collect();

    // Build global hash lookup tables
    // (rom_id, system_id, system_name, game_name, size)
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

    // Collect all candidate files from dropped paths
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
            } else if crate::scanner::is_candidate_rom_file(&p, &empty_exts) {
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
                        return !crate::scanner::is_ignored_dir(&name);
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
                } else if crate::scanner::is_candidate_rom_file(&fp, &empty_exts) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_paths.insert(key) {
                        files.push(fp);
                    }
                }
            }
        }
    }

    // Also discover sidecar files sitting alongside individually dropped disc images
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
    let seven_zip = settings.seven_zip_path.clone();

    let inspected: Vec<(PathBuf, Vec<crate::scanner::ScannedCandidate>)> = files
        .par_iter()
        .map(|path| {
            if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
                return (path.clone(), Vec::new());
            }
            let idx = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if idx % 5 == 0 || idx == total {
                let _ = app.emit(
                    "ingest-progress",
                    IngestProgress {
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
                    },
                );
            }
            let cands = crate::scanner::inspect_file(
                path,
                &seven_zip,
                &dat_sizes,
                &sizes_needing_sha_md5,
                any_sizeless_no_crc,
            );
            (path.clone(), cands)
        })
        .collect();

    if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Ingest cancelled by user.".to_string());
    }

    let _ = app.emit(
        "ingest-progress",
        IngestProgress {
            phase: "sorting".to_string(),
            current: total,
            total,
            current_file: "Sorting matched ROMs into system folders...".to_string(),
            moved_count: 0,
            skipped_count: 0,
            unmatched_count: 0,
        },
    );

    let mut items: Vec<IngestResultItem> = Vec::new();
    let mut moved_count = 0usize;
    let mut skipped_count = 0usize;
    let mut unmatched_count = 0usize;
    let mut error_count = 0usize;
    let mut db_updates: Vec<(i64, String, i64, Option<String>)> = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    // (source_dir_lower, file_name_lower) -> (target_dir, system_name)
    let mut moved_by_file: HashMap<(String, String), (PathBuf, String)> = HashMap::new();
    // (source_dir_lower, stem_lower) -> (target_dir, system_name)
    let mut moved_by_stem: HashMap<(String, String), (PathBuf, String)> = HashMap::new();

    let matched_count_helper = |cand: &crate::scanner::ScannedCandidate| -> Option<usize> {
        crate::scanner::find_exact_hash_match(cand, &by_sha1, &by_md5, &by_crc, |i, crc_sz| {
            match crc_sz {
                None => true,
                Some(sz_opt) => {
                    index_rows[i].4.is_none() || sz_opt.is_none() || index_rows[i].4 == sz_opt
                }
            }
        })
    };

    for (file_idx, (src_path, cands)) in inspected.into_iter().enumerate() {
        let file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let src_str = src_path.display().to_string();
        if total > 0 && (total <= 50 || (file_idx + 1) % 5 == 0 || file_idx + 1 == total) {
            let _ = app.emit(
                "ingest-progress",
                IngestProgress {
                    phase: "sorting".to_string(),
                    current: file_idx + 1,
                    total,
                    current_file: file_name.clone(),
                    moved_count,
                    skipped_count,
                    unmatched_count,
                },
            );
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

        // Multi-ROM ZIP pack: extract each matched ROM into its system folder (leaving original ZIP intact)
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
                let Some(ref member_name) = cand.archive_member else {
                    continue;
                };
                if !crate::scanner::is_candidate_rom_file(Path::new(member_name), &empty_exts) {
                    continue;
                }
                let member_fname = Path::new(member_name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(sanitize_filename)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| sanitize_filename(member_name));

                if pack_total <= 50 || (cand_idx + 1) % 5 == 0 || cand_idx + 1 == pack_total {
                    let _ = app.emit(
                        "ingest-progress",
                        IngestProgress {
                            phase: "extracting".to_string(),
                            current: cand_idx + 1,
                            total: pack_total,
                            current_file: member_fname.clone(),
                            moved_count,
                            skipped_count,
                            unmatched_count,
                        },
                    );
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

                    let inner_cands =
                        crate::scanner::inspect_zip_bytes(&inner_bytes, &member_fname);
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
                            reason: Some("Extracted from ZIP pack (original ZIP kept)".to_string()),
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

        // Find first matching candidate
        let mut matched: Option<(usize, &crate::scanner::ScannedCandidate)> = None;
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

        if cands.len() > 1 || (cand.archive_member.is_some() && !src_path.extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false)) {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name,
                source_path: src_str,
                target_path: None,
                system_name: Some(sys_name.clone()),
                game_name: Some(game_name.clone()),
                status: "skipped".to_string(),
                reason: Some("Multi-file or non-ZIP archive ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â sort manually".to_string()),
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

    // Pair and move disc sidecar files (.cue, .gdi, .m3u, .sbi, .ccd, .sub, .mds)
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
                    moved_by_file.get(&(sc_dir_key.clone(), ref_name.clone())).cloned().or_else(|| {
                        let ref_stem = Path::new(&ref_name)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        moved_by_stem.get(&(sc_dir_key.clone(), ref_stem)).cloned()
                    })
                }),
            _ => sc_path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|stem| moved_by_stem.get(&(sc_dir_key.clone(), stem.to_lowercase())).cloned()),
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

    {
        let mut db = db_arc.lock().map_err(|e| e.to_string())?;
        db.mark_roms_have(&db_updates).map_err(|e| e.to_string())?;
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

fn parse_cue_referenced_files(cue_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(cue_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.len() >= 5 && t[..5].eq_ignore_ascii_case("FILE ") {
            let rest = t[5..].trim();
            let file_ref = if let Some(stripped) = rest.strip_prefix('"') {
                stripped.split('"').next().unwrap_or("")
            } else {
                rest.split_whitespace().next().unwrap_or("")
            };
            if let Some(fname) = Path::new(file_ref).file_name().and_then(|s| s.to_str()) {
                out.push(fname.to_lowercase());
            }
        }
    }
    out
}


fn parse_gdi_referenced_files(gdi_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(gdi_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines().skip(1) {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let file_ref = if let Some(first_q) = t.find('"') {
            t[first_q + 1..].split('"').next().unwrap_or("")
        } else {
            let parts: Vec<&str> = t.split_whitespace().collect();
            parts.get(4).copied().unwrap_or("")
        };
        if let Some(fname) = Path::new(file_ref).file_name().and_then(|s| s.to_str()) {
            out.push(fname.to_lowercase());
        }
    }
    out
}

fn parse_m3u_referenced_files(m3u_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(m3u_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(fname) = Path::new(t).file_name().and_then(|s| s.to_str()) {
            out.push(fname.to_lowercase());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cue_gdi_and_m3u_sidecars() {
        let dir = std::env::temp_dir().join("romulation_sidecar_test");
        let _ = fs::create_dir_all(&dir);

        let cue = dir.join("game.cue");
        fs::write(
            &cue,
            "FILE \"Game (USA) (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\nFILE \"Game (USA) (Track 2).bin\" BINARY\n",
        )
        .unwrap();
        assert_eq!(
            parse_cue_referenced_files(&cue),
            vec![
                "game (usa) (track 1).bin".to_string(),
                "game (usa) (track 2).bin".to_string(),
            ]
        );

        let gdi = dir.join("disc.gdi");
        fs::write(&gdi, "3\n1 0 4 2352 track01.bin 0\n2 450 0 2352 \"track02.raw\" 0\n").unwrap();
        assert_eq!(
            parse_gdi_referenced_files(&gdi),
            vec!["track01.bin".to_string(), "track02.raw".to_string()]
        );

        let m3u = dir.join("multi.m3u");
        fs::write(&m3u, "# comment\nGame (Disc 1).cue\nGame (Disc 2).cue\n").unwrap();
        assert_eq!(
            parse_m3u_referenced_files(&m3u),
            vec!["game (disc 1).cue".to_string(), "game (disc 2).cue".to_string()]
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
