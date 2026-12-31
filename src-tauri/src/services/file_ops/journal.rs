use crate::db::DbPool;
use crate::error::{AppError, AppResult};
use crate::portable::now_epoch_string;
use crate::services::file_ops::{is_case_only_rename, move_file_cross_volume};
use crate::services::platform::move_to_trash;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoBatchResult {
    pub batch_id: i64,
    pub reverted: usize,
    pub skipped: usize,
    pub failed: usize,
    pub status: String, // "undone" | "partial_undo"
    pub errors: Vec<String>,
}

pub fn undo_file_op_batch(db_pool: &DbPool, batch_id: i64) -> AppResult<UndoBatchResult> {
    let (action, entries) = db_pool.read(|db| db.get_batch_entries_for_undo(batch_id))?;

    if matches!(action.as_str(), "trash" | "convert") {
        return Err(AppError::InvalidInput(
            "Trash and conversion batches cannot be undone automatically. Restore originals from the OS Recycle Bin.".to_string(),
        ));
    }

    let mut reverted = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut rom_path_restores: Vec<(i64, String)> = Vec::new();
    let mut system_folder_restores: Vec<(i64, String, String)> = Vec::new();
    let mut invalidated_cache: Vec<String> = Vec::new();

    for entry in entries {
        if entry.status != "applied" {
            skipped += 1;
            continue;
        }
        let src = Path::new(&entry.source_path);
        let dst = Path::new(&entry.target_path);

        match entry.op_type.as_str() {
            "rename" | "move" => {
                if !dst.exists() {
                    skipped += 1;
                    let _ = db_pool.write(|db| {
                        db.update_file_op_entry_status(
                            entry.id,
                            "undo_skipped",
                            Some("Target file no longer exists"),
                        )
                    });
                    continue;
                }
                if src.exists() && !is_case_only_rename(dst, src) {
                    failed += 1;
                    let msg = format!("Conflict restoring {}", entry.source_path);
                    errors.push(msg.clone());
                    let _ = db_pool.write(|db| {
                        db.update_file_op_entry_status(entry.id, "undo_conflict", Some(&msg))
                    });
                    continue;
                }
                let res = if entry.op_type == "rename" {
                    fs::rename(dst, src).map_err(|e| e.to_string())
                } else {
                    move_file_cross_volume(dst, src).map_err(|e| e.to_string())
                };
                match res {
                    Ok(()) => {
                        reverted += 1;
                        invalidated_cache.push(entry.target_path.clone());
                        if let Some(rid) = entry.rom_id {
                            rom_path_restores.push((rid, entry.source_path.clone()));
                        }
                        let _ = db_pool.write(|db| {
                            db.update_file_op_entry_status(entry.id, "undone", None)
                        });
                    }
                    Err(e) => {
                        failed += 1;
                        errors.push(format!("{}: {e}", entry.target_path));
                        let _ = db_pool.write(|db| {
                            db.update_file_op_entry_status(entry.id, "undo_failed", Some(&e))
                        });
                    }
                }
            }
            "dir_move" => {
                if !dst.is_dir() || src.exists() {
                    skipped += 1;
                    continue;
                }
                match fs::rename(dst, src) {
                    Ok(()) => {
                        reverted += 1;
                        if let Some(sid) = entry.system_id {
                            system_folder_restores
                                .push((sid, entry.target_path.clone(), entry.source_path.clone()));
                        }
                        let _ = db_pool.write(|db| {
                            db.update_file_op_entry_status(entry.id, "undone", None)
                        });
                    }
                    Err(e) => {
                        failed += 1;
                        errors.push(format!("{}: {e}", entry.target_path));
                    }
                }
            }
            "extract" | "copy" if dst.exists() && move_to_trash(dst).is_ok() => {
                reverted += 1;
                let _ = db_pool.write(|db| {
                    db.update_file_op_entry_status(entry.id, "undone", None)
                });
            }
            _ => {
                skipped += 1;
            }
        }
    }

    let final_status = if failed == 0 && skipped == 0 {
        "undone"
    } else {
        "partial_undo"
    };

    db_pool.write(|db| {
        if !rom_path_restores.is_empty() {
            db.update_matched_rom_paths(&rom_path_restores)?;
        }
        for (sid, old_dir, new_dir) in &system_folder_restores {
            let _ = db.rewrite_system_folder_paths(*sid, old_dir, new_dir);
        }
        if !invalidated_cache.is_empty() {
            let _ = db.invalidate_scan_cache_paths(&invalidated_cache);
        }
        db.update_file_op_batch_status(batch_id, final_status)?;
        let _ = db.log_activity(
            &now_epoch_string(),
            "file_op",
            &format!("Undo {action}"),
            &format!("{reverted} reverted, {skipped} skipped, {failed} failed"),
        );
        Ok(())
    })?;

    Ok(UndoBatchResult {
        batch_id,
        reverted,
        skipped,
        failed,
        status: final_status.to_string(),
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::models::{ParsedDat, ParsedGame, ParsedRomEntry};

    #[test]
    fn undo_reverts_rename_and_reports_conflict_as_partial_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let original = tmp.path().join("orig.sfc");
        let renamed = tmp.path().join("Chrono Trigger (USA).sfc");
        fs::write(&renamed, b"ROM").unwrap();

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
        let rom_id = db.get_system_roms_raw(sys_id).unwrap()[0].id;
        db.mark_roms_have(&[(rom_id, renamed.display().to_string(), 3, Some("11111111".to_string()))])
            .unwrap();
        let bid = db
            .create_file_op_batch("1700000000", "rename", "Renamed 1 ROM", "applied")
            .unwrap();
        db.insert_file_op_entry(
            bid,
            Some(rom_id),
            Some(sys_id),
            "rename",
            &original.display().to_string(),
            &renamed.display().to_string(),
            "applied",
            None,
        )
        .unwrap();

        let pool = DbPool::from_database(db);
        let res = undo_file_op_batch(&pool, bid).unwrap();
        assert_eq!(res.reverted, 1);
        assert_eq!(res.status, "undone");
        assert!(original.exists());
        assert!(!renamed.exists());

        // Now test conflict case -> partial_undo
        let conflict_src = tmp.path().join("conflict.sfc");
        let conflict_dst = tmp.path().join("moved.sfc");
        fs::write(&conflict_src, b"BLOCKER").unwrap();
        fs::write(&conflict_dst, b"MOVED").unwrap();
        let bid2 = pool
            .write(|d| {
                let id = d.create_file_op_batch("1700000001", "rename", "Conflict test", "applied")?;
                d.insert_file_op_entry(
                    id,
                    None,
                    None,
                    "rename",
                    &conflict_src.display().to_string(),
                    &conflict_dst.display().to_string(),
                    "applied",
                    None,
                )?;
                Ok(id)
            })
            .unwrap();

        let res2 = undo_file_op_batch(&pool, bid2).unwrap();
        assert_eq!(res2.failed, 1);
        assert_eq!(res2.status, "partial_undo");
    }
}
