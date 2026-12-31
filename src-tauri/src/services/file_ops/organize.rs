use crate::db::DbPool;
use crate::error::{AppError, AppResult};
use crate::models::{FileOpItem, FileOpPreview, FileOpResult, OrganizeOptions, SystemSummary};
use crate::services::catalog::split_manufacturer_and_console;
use crate::services::file_ops::{is_case_only_rename, move_file_cross_volume, sanitize_filename};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn compute_target_system_dir(
    main_root: &Path,
    system_name: &str,
    current_folder: Option<&str>,
    options: &OrganizeOptions,
) -> PathBuf {
    let (mfg, short_console) = split_manufacturer_and_console(system_name);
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

fn build_organize_preview_from_data(
    main_str: &str,
    systems: Vec<SystemSummary>,
    options: &OrganizeOptions,
) -> AppResult<FileOpPreview> {
    let main_trimmed = main_str.trim();
    if main_trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "Set a Main ROMs Folder first before organizing.".to_string(),
        ));
    }
    let main_root = PathBuf::from(main_trimmed);
    if !main_root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Main ROMs Folder does not exist: {}",
            main_trimmed
        )));
    }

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
                    format!("Link existing folder — {}", sys.name)
                } else {
                    format!("Create folder — {}", sys.name)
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

pub fn build_organize_preview(
    db_pool: &DbPool,
    options: &OrganizeOptions,
) -> AppResult<FileOpPreview> {
    let (main_folder, systems) = db_pool.read(|db| {
        let settings = db.get_settings()?;
        let systems = db.get_systems()?;
        Ok((settings.main_rom_folder, systems))
    })?;
    build_organize_preview_from_data(&main_folder, systems, options)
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
    db_pool: &DbPool,
    options: &OrganizeOptions,
) -> AppResult<FileOpResult> {
    let preview = build_organize_preview(db_pool, options)?;
    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut journal_rows: Vec<(Option<i64>, &str, String, String)> = Vec::new();

    for item in preview.items {
        if item.status != "ready" {
            continue;
        }
        let target_dir = PathBuf::from(&item.target_path);

        if item.source_path == "(missing)" {
            match fs::create_dir_all(&target_dir) {
                Ok(()) => {
                    let res = db_pool.write(|db| db.set_system_folder(item.id, &item.target_path));
                    if let Err(e) = res {
                        failed += 1;
                        errors.push(format!("{}: {}", item.label, e));
                    } else {
                        succeeded += 1;
                        journal_rows.push((
                            Some(item.id),
                            "dir_create",
                            item.source_path.clone(),
                            item.target_path.clone(),
                        ));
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
                let res = db_pool.write(|db| {
                    db.rewrite_system_folder_paths(item.id, &item.source_path, &item.target_path)
                });
                if let Err(e) = res {
                    failed += 1;
                    errors.push(format!("{}: {}", item.label, e));
                } else {
                    succeeded += 1;
                    journal_rows.push((
                        Some(item.id),
                        "dir_move",
                        item.source_path.clone(),
                        item.target_path.clone(),
                    ));
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.label, e));
            }
        }
    }

    let batch_id = if !journal_rows.is_empty() {
        db_pool
            .write(|db| {
                let ts = crate::portable::now_epoch_string();
                let bid = db.create_file_op_batch(
                    &ts,
                    "organize",
                    &format!("Organized {} folder(s)", journal_rows.len()),
                    "applied",
                )?;
                for (sid, op, s, d) in &journal_rows {
                    db.insert_file_op_entry(bid, None, *sid, op, s, d, "applied", None)?;
                }
                Ok(Some(bid))
            })
            .unwrap_or(None)
    } else {
        None
    };

    Ok(FileOpResult {
        succeeded,
        skipped,
        failed,
        errors,
        batch_id,
    })
}
