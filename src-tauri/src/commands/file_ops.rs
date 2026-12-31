use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::models::{
    FileOpPreview, FileOpResult, IngestApplyRequest, IngestPreview, IngestResult, OrganizeOptions,
};
use crate::portable::now_epoch_string;
use crate::services::file_ops::{extras_ops, ingest, organize, rename};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn preview_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> AppResult<FileOpPreview> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || rename::build_rename_preview(&db, system_id))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> AppResult<FileOpResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let res = rename::apply_canonical_rename(&db, system_id)?;
        let _ = db.write(|guard| {
            guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Canonical rename",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            )
        });
        Ok(res)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preview_move_wrong_system(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<FileOpPreview> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        extras_ops::build_move_wrong_system_preview(&db, system_id)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_move_wrong_system(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<FileOpResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let res = extras_ops::apply_move_wrong_system(&db, system_id)?;
        let _ = db.write(|guard| {
            guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Moved wrong-system ROMs",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            )
        });
        Ok(res)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preview_move_duplicates(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<FileOpPreview> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        extras_ops::build_move_duplicates_preview(&db, system_id)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_move_duplicates(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<FileOpResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let res = extras_ops::apply_move_duplicates(&db, system_id)?;
        let _ = db.write(|guard| {
            guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Moved duplicate ROMs",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            )
        });
        Ok(res)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preview_organize_collection(
    state: State<'_, AppState>,
    options: OrganizeOptions,
) -> AppResult<FileOpPreview> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || organize::build_organize_preview(&db, &options))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_organize_collection(
    state: State<'_, AppState>,
    options: OrganizeOptions,
) -> AppResult<FileOpResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let res = organize::apply_organize_collection(&db, &options)?;
        let _ = db.write(|guard| {
            guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Organized collection",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            )
        });
        Ok(res)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn ingest_dropped_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<IngestResult> {
    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DropIngest,
        "Drop & Sort Ingest",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let db = state.db.clone();
    let db_for_log = state.db.clone();
    let handle_cb = handle.clone();

    let res = tauri::async_runtime::spawn_blocking(move || {
        ingest::ingest_dropped_paths(&db, paths, &cancel_flag, |progress| {
            handle_cb.update_progress(
                &progress.phase,
                progress.current,
                progress.total,
                &progress.current_file,
            );
            let _ = app.emit("ingest-progress", progress);
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let res = match res {
        Ok(r) => r,
        Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    let _ = db_for_log.write(|db_guard| {
        db_guard.log_activity(
            &now_epoch_string(),
            "ingest",
            "Ingested dropped ROMs",
            &format!(
                "{} moved, {} skipped, {} unmatched",
                res.moved_count, res.skipped_count, res.unmatched_count
            ),
        )
    });
    handle.complete("done", res.batch_id);
    Ok(res)
}

#[tauri::command]
pub async fn preview_ingest_dropped_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<IngestPreview> {
    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DropIngest,
        "Scanning Dropped ROMs",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let db = state.db.clone();
    let handle_cb = handle.clone();

    let plan_res = tauri::async_runtime::spawn_blocking(move || {
        ingest::build_ingest_plan(&db, paths, &cancel_flag, |progress| {
            handle_cb.update_progress(
                &progress.phase,
                progress.current,
                progress.total,
                &progress.current_file,
            );
            let _ = app.emit("ingest-progress", progress);
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let plan = match plan_res {
        Ok(p) => p,
        Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    let preview = plan.preview.clone();
    {
        let mut guard = state
            .pending_ingest
            .lock()
            .map_err(|_| AppError::Internal("Failed to lock pending ingest cache".to_string()))?;
        *guard = Some(plan);
    }
    handle.complete("done", None);
    Ok(preview)
}

#[tauri::command]
pub async fn apply_ingest_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    request: IngestApplyRequest,
) -> AppResult<IngestResult> {
    let plan = {
        let mut guard = state
            .pending_ingest
            .lock()
            .map_err(|_| AppError::Internal("Failed to lock pending ingest cache".to_string()))?;
        match guard.as_ref() {
            Some(p) if p.plan_id == request.plan_id => guard.take(),
            _ => None,
        }
    }
    .ok_or_else(|| {
        AppError::NotFound(
            "Ingest preview expired or was replaced. Please drop the files again.".to_string(),
        )
    })?;

    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DropIngest,
        if request.options.transfer_mode == "copy" {
            "Copying ROMs"
        } else {
            "Moving ROMs"
        },
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let db = state.db.clone();
    let db_for_log = state.db.clone();
    let handle_cb = handle.clone();
    let selected: std::collections::HashSet<usize> =
        request.selected_item_ids.into_iter().collect();
    let options = request.options;

    let res = tauri::async_runtime::spawn_blocking(move || {
        ingest::execute_ingest_plan(
            &db,
            &plan,
            &options,
            Some(&selected),
            &cancel_flag,
            |progress| {
                handle_cb.update_progress(
                    &progress.phase,
                    progress.current,
                    progress.total,
                    &progress.current_file,
                );
                let _ = app.emit("ingest-progress", progress);
            },
        )
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let res = match res {
        Ok(r) => r,
        Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    let _ = db_for_log.write(|db_guard| {
        db_guard.log_activity(
            &now_epoch_string(),
            "ingest",
            "Ingested dropped ROMs",
            &format!(
                "{} processed, {} skipped, {} unmatched",
                res.moved_count, res.skipped_count, res.unmatched_count
            ),
        )
    });
    handle.complete("done", res.batch_id);
    Ok(res)
}

#[tauri::command]
pub async fn cancel_ingest_preview(
    state: State<'_, AppState>,
    plan_id: Option<String>,
) -> AppResult<()> {
    let mut guard = state
        .pending_ingest
        .lock()
        .map_err(|_| AppError::Internal("Failed to lock pending ingest cache".to_string()))?;
    match (plan_id.as_deref(), guard.as_ref()) {
        (None, _) => *guard = None,
        (Some(pid), Some(p)) if p.plan_id == pid => *guard = None,
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub async fn write_export_file(path: String, content: String) -> AppResult<()> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "Export file path cannot be empty.".to_string(),
        ));
    }
    let target = PathBuf::from(trimmed);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(&target, content.as_bytes())?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_file_op_batches(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> AppResult<Vec<crate::db::journal::FileOpBatchView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| guard.get_file_op_batches(limit.unwrap_or(50)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn undo_file_op_batch(
    state: State<'_, AppState>,
    batch_id: i64,
) -> AppResult<crate::services::file_ops::journal::UndoBatchResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::services::file_ops::journal::undo_file_op_batch(&db, batch_id)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preview_trash_files(
    state: State<'_, AppState>,
    request: crate::services::file_ops::trash_ops::TrashRequest,
) -> AppResult<FileOpPreview> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::services::file_ops::trash_ops::build_trash_preview(&db, &request)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_trash_files(
    state: State<'_, AppState>,
    request: crate::services::file_ops::trash_ops::TrashRequest,
) -> AppResult<FileOpResult> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::services::file_ops::trash_ops::apply_trash_files(&db, &request)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub fn get_inbox_status(state: State<'_, AppState>) -> serde_json::Value {
    let (folder, mode) = state.inbox.status();
    serde_json::json!({
        "folder": folder,
        "mode": mode,
    })
}
