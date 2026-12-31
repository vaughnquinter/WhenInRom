use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::models::VerifyGameResult;
use crate::portable::resolve_tool_path;
use crate::services::converter::{
    apply_convert_games as run_convert, build_convert_preview, ConvertPreview, ConvertRequest,
    ConvertResult,
};
use crate::services::jobs::JobKind;
use crate::services::scanner::verify::verify_rom_on_disk;
use std::collections::HashSet;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub async fn preview_convert_games(
    state: State<'_, AppState>,
    request: ConvertRequest,
) -> AppResult<ConvertPreview> {
    let db = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    tauri::async_runtime::spawn_blocking(move || build_convert_preview(&db, &request, &tools_dir))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_convert_games(
    state: State<'_, AppState>,
    request: ConvertRequest,
) -> AppResult<ConvertResult> {
    let handle = state.jobs.begin_job(
        JobKind::Convert,
        format!("Converting {} game(s)", request.game_ids.len()),
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let db = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    let handle_cb = handle.clone();

    let res = tauri::async_runtime::spawn_blocking(move || {
        run_convert(&db, &request, &tools_dir, &cancel_flag, |cur, total, name| {
            handle_cb.update_progress("converting", cur, total, name);
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    match res {
        Ok(out) => {
            handle.complete("done", out.batch_id);
            Ok(out)
        }
        Err(e) => {
            handle.fail(&e);
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn verify_game_files(
    state: State<'_, AppState>,
    game_id: i64,
) -> AppResult<VerifyGameResult> {
    let db = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, roms) = db.read(|guard| {
            Ok((guard.get_settings()?, guard.get_roms_for_game_ids(&[game_id])?))
        })?;
        let chdman = {
            let p = resolve_tool_path(&settings.chdman_path, &["chdman.exe", "chdman/chdman.exe"]);
            if !p.is_empty() && Path::new(&p).exists() {
                p
            } else {
                tools_dir.join("chdman.exe").display().to_string()
            }
        };
        let dolphin = {
            let p = resolve_tool_path(
                &settings.dolphin_tool_path,
                &["DolphinTool.exe", "dolphin/DolphinTool.exe"],
            );
            if !p.is_empty() && Path::new(&p).exists() {
                p
            } else {
                tools_dir.join("DolphinTool.exe").display().to_string()
            }
        };

        let mut verified = 0usize;
        let mut mismatch_count = 0usize;
        let mut container_ok_count = 0usize;
        let mut messages = Vec::new();
        let mut db_updates = Vec::new();
        let mut touched_paths: HashSet<String> = HashSet::new();

        for rom in &roms {
            if rom.matched_file_path.is_none() {
                continue;
            }
            let outcome = verify_rom_on_disk(rom, &chdman, &dolphin)?;
            match outcome.status {
                "verified" => verified += 1,
                "mismatch" => mismatch_count += 1,
                _ => container_ok_count += 1,
            }
            messages.push(outcome.message);
            if let Some(upd) = outcome.db_update {
                touched_paths.insert(outcome.disk_path);
                db_updates.push(upd);
            }
        }

        let total_checked = verified + mismatch_count + container_ok_count;
        if total_checked == 0 {
            return Err(AppError::NotFound(
                "No matched files to verify for this game.".to_string(),
            ));
        }

        let updated_db = !db_updates.is_empty();
        if updated_db {
            let paths_vec: Vec<String> = touched_paths.into_iter().collect();
            db.write(|guard| {
                guard.update_verified_roms(&db_updates)?;
                guard.invalidate_scan_cache_paths(&paths_vec)?;
                Ok(())
            })?;
        }

        let (status, summary) = if total_checked == 1 {
            let s = if mismatch_count > 0 {
                "mismatch"
            } else if container_ok_count > 0 {
                "container_ok"
            } else {
                "verified"
            };
            (
                s.to_string(),
                messages
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| "Verified 1 file.".to_string()),
            )
        } else if mismatch_count > 0 {
            (
                "mismatch".to_string(),
                format!(
                    "Verified {total_checked} files — {verified} matched, {mismatch_count} still mismatched."
                ),
            )
        } else if container_ok_count > 0 && verified == 0 {
            (
                "container_ok".to_string(),
                format!("Verified {container_ok_count} container file(s) — integrity OK."),
            )
        } else {
            (
                "verified".to_string(),
                format!("Verified {total_checked} file(s) — all hashes match the DAT."),
            )
        };

        Ok(VerifyGameResult {
            status,
            summary,
            updated_db,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
