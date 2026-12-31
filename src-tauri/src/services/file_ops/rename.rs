use crate::db::DbPool;
use crate::error::AppResult;
use crate::models::{FileOpItem, FileOpPreview, FileOpResult, RomEntryView};
use crate::services::file_ops::{
    is_case_only_rename, is_single_member_zip, sanitize_filename, split_matched_path,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn build_rename_preview_from_roms(roms: &[RomEntryView]) -> FileOpPreview {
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
                    reason: Some("Multi-file or non-ZIP archive — skipped for safety".to_string()),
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

    FileOpPreview {
        action: "canonical_rename".to_string(),
        ready_count,
        skip_count,
        items,
    }
}

pub fn build_rename_preview(db_pool: &DbPool, system_id: i64) -> AppResult<FileOpPreview> {
    let roms = db_pool.read(|db| db.get_system_roms_raw(system_id))?;
    Ok(build_rename_preview_from_roms(&roms))
}

pub fn apply_canonical_rename(db_pool: &DbPool, system_id: i64) -> AppResult<FileOpResult> {
    let roms = db_pool.read(|db| db.get_system_roms_raw(system_id))?;

    let preview = build_rename_preview_from_roms(&roms);
    let rom_map: HashMap<i64, String> = roms
        .into_iter()
        .filter_map(|r| r.matched_file_path.map(|p| (r.id, p)))
        .collect();

    let mut succeeded = 0usize;
    let mut skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut errors = Vec::new();
    let mut db_updates: Vec<(i64, String)> = Vec::new();
    let mut invalidated_paths: Vec<String> = Vec::new();
    let mut journal_rows: Vec<(i64, String, String)> = Vec::new();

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
                invalidated_paths.push(item.source_path.clone());
                let new_matched =
                    match rom_map.get(&item.id).and_then(|m| split_matched_path(m).1) {
                        Some(member) => format!("{} :: {}", item.target_path, member),
                        None => item.target_path.clone(),
                    };
                db_updates.push((item.id, new_matched));
                journal_rows.push((item.id, item.source_path, item.target_path));
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.source_path, e));
            }
        }
    }

    let batch_id = if !db_updates.is_empty() || !invalidated_paths.is_empty() {
        db_pool.write(|db| {
            db.update_matched_rom_paths(&db_updates)?;
            db.invalidate_scan_cache_paths(&invalidated_paths)?;
            if !journal_rows.is_empty() {
                let ts = crate::portable::now_epoch_string();
                let bid = db.create_file_op_batch(
                    &ts,
                    "rename",
                    &format!("Renamed {} ROM(s)", journal_rows.len()),
                    "applied",
                )?;
                for (rid, s, d) in &journal_rows {
                    db.insert_file_op_entry(bid, Some(*rid), Some(system_id), "rename", s, d, "applied", None)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::models::{ParsedDat, ParsedGame, ParsedRomEntry};

    #[test]
    fn renames_matched_rom_and_updates_db_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let src_file = tmp.path().join("bad_name.sfc");
        fs::write(&src_file, b"ROM").unwrap();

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
                        description: "Chrono Trigger (USA)".to_string(),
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
        db.mark_roms_have(&[(
            rom_id,
            src_file.display().to_string(),
            3,
            Some("11111111".to_string()),
        )])
        .unwrap();

        let pool = DbPool::from_database(db);
        let preview = build_rename_preview(&pool, sys_id).unwrap();
        assert_eq!(preview.ready_count, 1);

        let res = apply_canonical_rename(&pool, sys_id).unwrap();
        assert_eq!(res.succeeded, 1);
        assert_eq!(res.failed, 0);

        let expected = tmp.path().join("Chrono Trigger (USA).sfc");
        assert!(expected.exists());
        assert!(!src_file.exists());

        let rom = pool
            .read(|db| Ok(db.get_system_roms_raw(sys_id)?[0].clone()))
            .unwrap();
        assert_eq!(
            rom.matched_file_path.as_deref(),
            Some(expected.to_string_lossy().as_ref())
        );
    }
}
