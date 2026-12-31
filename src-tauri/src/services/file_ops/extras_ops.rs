use crate::db::DbPool;
use crate::error::AppResult;
use crate::models::{ExtraFileView, FileOpItem, FileOpPreview, FileOpResult, SystemSummary};
use crate::services::file_ops::{is_single_member_zip, move_file_cross_volume, unique_dest_path};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn build_wrong_system_preview_from_data(
    extras: Vec<ExtraFileView>,
    systems: Vec<SystemSummary>,
) -> FileOpPreview {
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
                    reason: Some("Multi-file or non-ZIP archive — skipped for safety".to_string()),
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
                label: format!("{} → {}", ex.file_name, target_sys),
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
                label: format!("{} → {}", ex.file_name, target_sys),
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
                label: format!("{} → {}", ex.file_name, target_sys),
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
            label: format!("{} → {}", ex.file_name, target_sys),
            status: "ready".to_string(),
            reason: None,
        });
    }

    FileOpPreview {
        action: "move_wrong_system".to_string(),
        ready_count,
        skip_count,
        items,
    }
}

pub fn build_move_wrong_system_preview(
    db_pool: &DbPool,
    system_id: Option<i64>,
) -> AppResult<FileOpPreview> {
    let (extras, systems) = db_pool.read(|db| Ok((db.get_extras(system_id)?, db.get_systems()?)))?;
    Ok(build_wrong_system_preview_from_data(extras, systems))
}

pub fn apply_move_wrong_system(
    db_pool: &DbPool,
    system_id: Option<i64>,
) -> AppResult<FileOpResult> {
    let preview = build_move_wrong_system_preview(db_pool, system_id)?;
    execute_move_preview(db_pool, preview)
}

fn build_duplicates_preview_from_data(
    extras: Vec<ExtraFileView>,
    systems: Vec<SystemSummary>,
) -> FileOpPreview {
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
                    reason: Some("Multi-file or non-ZIP archive — skipped for safety".to_string()),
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
        match unique_dest_path(&dup_dir, &ex.file_name, &mut claimed) {
            Ok(target_path) => {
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
            Err(e) => {
                skip_count += 1;
                items.push(FileOpItem {
                    id: ex.id,
                    source_path: ex.file_path.clone(),
                    target_path: String::new(),
                    label: ex.file_name.clone(),
                    status: "skip".to_string(),
                    reason: Some(e.to_string()),
                });
            }
        }
    }

    FileOpPreview {
        action: "move_duplicates".to_string(),
        ready_count,
        skip_count,
        items,
    }
}

pub fn build_move_duplicates_preview(
    db_pool: &DbPool,
    system_id: Option<i64>,
) -> AppResult<FileOpPreview> {
    let (extras, systems) = db_pool.read(|db| Ok((db.get_extras(system_id)?, db.get_systems()?)))?;
    Ok(build_duplicates_preview_from_data(extras, systems))
}

pub fn apply_move_duplicates(
    db_pool: &DbPool,
    system_id: Option<i64>,
) -> AppResult<FileOpResult> {
    let preview = build_move_duplicates_preview(db_pool, system_id)?;
    execute_move_preview(db_pool, preview)
}

fn execute_move_preview(db_pool: &DbPool, preview: FileOpPreview) -> AppResult<FileOpResult> {
    let action = preview.action.clone();
    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut moved_ids: Vec<i64> = Vec::new();
    let mut invalidated_paths: Vec<String> = Vec::new();
    let mut journal_rows: Vec<(String, String)> = Vec::new();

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
                invalidated_paths.push(item.source_path.clone());
                journal_rows.push((item.source_path, item.target_path));
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.source_path, e));
            }
        }
    }

    let batch_id = if !moved_ids.is_empty() || !invalidated_paths.is_empty() {
        db_pool.write(|db| {
            db.delete_scanned_extras_by_ids(&moved_ids)?;
            db.invalidate_scan_cache_paths(&invalidated_paths)?;
            if !journal_rows.is_empty() {
                let ts = crate::portable::now_epoch_string();
                let bid = db.create_file_op_batch(
                    &ts,
                    &action,
                    &format!("Moved {} file(s)", journal_rows.len()),
                    "applied",
                )?;
                for (s, d) in &journal_rows {
                    db.insert_file_op_entry(bid, None, None, "move", s, d, "applied", None)?;
                }
                Ok(Some(bid))
            } else {
                Ok(None)
            }
        })?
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
