use crate::db::DbPool;
use crate::error::AppResult;
use crate::models::{FileOpItem, FileOpPreview, FileOpResult};
use crate::portable::now_epoch_string;
use crate::services::file_ops::split_matched_path;
use crate::services::platform::move_to_trash;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashRequest {
    pub rom_ids: Option<Vec<i64>>,
    pub game_ids: Option<Vec<i64>>,
    pub extra_ids: Option<Vec<i64>>,
}

pub fn build_trash_preview(db_pool: &DbPool, req: &TrashRequest) -> AppResult<FileOpPreview> {
    let mut items = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;

    let game_ids = req.game_ids.clone().unwrap_or_default();
    if !game_ids.is_empty() {
        let roms = db_pool.read(|db| db.get_roms_for_game_ids(&game_ids))?;
        for rom in roms {
            let Some(ref raw) = rom.matched_file_path else {
                continue;
            };
            let (disk_str, _) = split_matched_path(raw);
            if !seen_paths.insert(disk_str.to_lowercase()) {
                continue;
            }
            if Path::new(disk_str).exists() {
                ready_count += 1;
                items.push(FileOpItem {
                    id: rom.id,
                    source_path: disk_str.to_string(),
                    target_path: "OS Recycle Bin".to_string(),
                    label: rom.game_name,
                    status: "ready".to_string(),
                    reason: None,
                });
            } else {
                skip_count += 1;
                items.push(FileOpItem {
                    id: rom.id,
                    source_path: disk_str.to_string(),
                    target_path: "OS Recycle Bin".to_string(),
                    label: rom.game_name,
                    status: "skip".to_string(),
                    reason: Some("File not found on disk".to_string()),
                });
            }
        }
    }

    let extra_ids = req.extra_ids.clone().unwrap_or_default();
    if !extra_ids.is_empty() {
        let id_set: HashSet<i64> = extra_ids.into_iter().collect();
        let extras = db_pool.read(|db| db.get_extras(None))?;
        for ex in extras.into_iter().filter(|e| id_set.contains(&e.id)) {
            if !seen_paths.insert(ex.file_path.to_lowercase()) {
                continue;
            }
            if Path::new(&ex.file_path).exists() {
                ready_count += 1;
                items.push(FileOpItem {
                    id: ex.id,
                    source_path: ex.file_path,
                    target_path: "OS Recycle Bin".to_string(),
                    label: ex.file_name,
                    status: "ready".to_string(),
                    reason: None,
                });
            } else {
                skip_count += 1;
            }
        }
    }

    let rom_ids = req.rom_ids.clone().unwrap_or_default();
    if !rom_ids.is_empty() && game_ids.is_empty() {
        let id_set: HashSet<i64> = rom_ids.into_iter().collect();
        let systems = db_pool.read(|db| db.get_systems())?;
        for sys in systems {
            let roms = db_pool.read(|db| db.get_system_roms_raw(sys.id))?;
            for rom in roms.into_iter().filter(|r| id_set.contains(&r.id)) {
                let Some(ref raw) = rom.matched_file_path else {
                    continue;
                };
                let (disk_str, _) = split_matched_path(raw);
                if !seen_paths.insert(disk_str.to_lowercase()) {
                    continue;
                }
                if Path::new(disk_str).exists() {
                    ready_count += 1;
                    items.push(FileOpItem {
                        id: rom.id,
                        source_path: disk_str.to_string(),
                        target_path: "OS Recycle Bin".to_string(),
                        label: rom.game_name,
                        status: "ready".to_string(),
                        reason: None,
                    });
                } else {
                    skip_count += 1;
                }
            }
        }
    }

    Ok(FileOpPreview {
        action: "trash".to_string(),
        ready_count,
        skip_count,
        items,
    })
}

pub fn apply_trash_files(db_pool: &DbPool, req: &TrashRequest) -> AppResult<FileOpResult> {
    apply_trash_files_with(db_pool, req, move_to_trash)
}

pub fn apply_trash_files_with<F>(
    db_pool: &DbPool,
    req: &TrashRequest,
    trash_fn: F,
) -> AppResult<FileOpResult>
where
    F: Fn(&Path) -> AppResult<()>,
{
    let preview = build_trash_preview(db_pool, req)?;
    let mut succeeded = 0usize;
    let skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut trashed_paths = Vec::new();
    let mut trashed_extra_ids = Vec::new();
    let mut trashed_rom_ids: HashSet<i64> = HashSet::new();

    let is_extras = req.extra_ids.as_ref().is_some_and(|v| !v.is_empty())
        && req.game_ids.as_ref().is_none_or(|v| v.is_empty())
        && req.rom_ids.as_ref().is_none_or(|v| v.is_empty());

    for item in preview.items {
        if item.status != "ready" {
            continue;
        }
        match trash_fn(Path::new(&item.source_path)) {
            Ok(()) => {
                succeeded += 1;
                trashed_paths.push(item.source_path);
                if is_extras {
                    trashed_extra_ids.push(item.id);
                } else {
                    trashed_rom_ids.insert(item.id);
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {e}", item.source_path));
            }
        }
    }

    let batch_id = if succeeded > 0 {
        db_pool.write(|db| {
            if !trashed_extra_ids.is_empty() {
                db.delete_scanned_extras_by_ids(&trashed_extra_ids)?;
            }
            if !trashed_rom_ids.is_empty() {
                let mut touched_systems: HashSet<i64> = HashSet::new();
                if let Some(ref gids) = req.game_ids {
                    for r in db.get_roms_for_game_ids(gids)? {
                        if trashed_rom_ids.contains(&r.id) {
                            touched_systems.insert(r.system_id);
                        }
                    }
                }
                if req.rom_ids.as_ref().is_some_and(|v| !v.is_empty()) {
                    for sys in db.get_systems()? {
                        let roms = db.get_system_roms_raw(sys.id)?;
                        if roms.iter().any(|r| trashed_rom_ids.contains(&r.id)) {
                            touched_systems.insert(sys.id);
                        }
                    }
                }
                for sid in touched_systems {
                    let all_roms = db.get_system_roms_raw(sid)?;
                    let keep_ids: HashSet<i64> = all_roms
                        .into_iter()
                        .filter(|r| r.status != "missing" && !trashed_rom_ids.contains(&r.id))
                        .map(|r| r.id)
                        .collect();
                    db.clear_uncopied_rom_matches(sid, &keep_ids)?;
                }
            }
            if !trashed_paths.is_empty() {
                let _ = db.invalidate_scan_cache_paths(&trashed_paths);
            }
            let ts = now_epoch_string();
            let bid = db.create_file_op_batch(
                &ts,
                "trash",
                &format!("Moved {succeeded} file(s) to Recycle Bin"),
                "applied",
            )?;
            for p in &trashed_paths {
                db.insert_file_op_entry(bid, None, None, "trash", p, "OS Recycle Bin", "applied", None)?;
            }
            Ok(Some(bid))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::models::{ParsedDat, ParsedGame, ParsedRomEntry};
    use std::fs;

    #[test]
    fn safe_trash_resets_game_rollup_and_logs_batch_without_real_recycle_bin() {
        let tmp = tempfile::tempdir().unwrap();
        let rom_file = tmp.path().join("Chrono Trigger (USA).sfc");
        fs::write(&rom_file, b"ROM").unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![ParsedGame {
                        name: "Chrono Trigger (USA)".to_string(),
                        description: "CT".to_string(),
                        clone_of: None,
                        rom_of: None,
                        category: String::new(),
                        region: "USA".to_string(),
                        languages: String::new(),
                        revision_score: 0,
                        disc_number: None,
                        roms: vec![ParsedRomEntry {
                            game_name: "Chrono Trigger (USA)".to_string(),
                            rom_name: "Chrono Trigger (USA).sfc".to_string(),
                            region: "USA".to_string(),
                            size: Some(3),
                            crc: Some("11111111".to_string()),
                            md5: None,
                            sha1: None,
                            serial: None,
                        }],
                    }],
                },
            )
            .unwrap();
        let rom = db.get_system_roms_raw(sys_id).unwrap()[0].clone();
        db.mark_roms_have(&[(rom.id, rom_file.display().to_string(), 3, Some("11111111".to_string()))])
            .unwrap();

        let pool = DbPool::from_database(db);
        let req = TrashRequest {
            rom_ids: None,
            game_ids: Some(vec![rom.game_id]),
            extra_ids: None,
        };
        let res = apply_trash_files_with(&pool, &req, |p| {
            fs::remove_file(p)?;
            Ok(())
        })
        .unwrap();

        assert_eq!(res.succeeded, 1);
        assert!(res.batch_id.is_some());
        assert!(!rom_file.exists());

        let sys = pool.read(|d| d.get_system(sys_id)).unwrap();
        assert_eq!(sys.have_count, 0);
        assert_eq!(sys.missing_count, 1);

        let batches = pool.read(|d| d.get_file_op_batches(10)).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].action, "trash");
        assert!(!batches[0].can_undo);
    }
}
