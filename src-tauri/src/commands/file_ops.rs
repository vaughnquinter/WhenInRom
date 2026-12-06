use crate::app_state::AppState;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{FileOpPreview, FileOpResult, IngestResult, OrganizeOptions};
use crate::portable::now_epoch_string;
use crate::services::file_ops::{extras_ops, ingest, organize, rename};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn preview_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> AppResult<FileOpPreview> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || rename::build_rename_preview(&db, system_id))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> AppResult<FileOpResult> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let res = rename::apply_canonical_rename(&db, system_id)?;
        if let Ok(guard) = lock_mutex(&db) {
            let _ = guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Canonical rename",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            );
        }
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
    let db = Arc::clone(&state.db);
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
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let res = extras_ops::apply_move_wrong_system(&db, system_id)?;
        if let Ok(guard) = lock_mutex(&db) {
            let _ = guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Moved wrong-system ROMs",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            );
        }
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
    let db = Arc::clone(&state.db);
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
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let res = extras_ops::apply_move_duplicates(&db, system_id)?;
        if let Ok(guard) = lock_mutex(&db) {
            let _ = guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Moved duplicate ROMs",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            );
        }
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
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || organize::build_organize_preview(&db, &options))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_organize_collection(
    state: State<'_, AppState>,
    options: OrganizeOptions,
) -> AppResult<FileOpResult> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let res = organize::apply_organize_collection(&db, &options)?;
        if let Ok(guard) = lock_mutex(&db) {
            let _ = guard.log_activity(
                &now_epoch_string(),
                "file_op",
                "Organized collection",
                &format!(
                    "{} succeeded, {} skipped, {} failed",
                    res.succeeded, res.skipped, res.failed
                ),
            );
        }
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
    let guard = state.ops.begin_ingest()?;
    let cancel_flag = guard.cancel_flag();
    let db = Arc::clone(&state.db);
    let db_for_log = Arc::clone(&state.db);

    let res = tauri::async_runtime::spawn_blocking(move || {
        ingest::ingest_dropped_paths(&db, paths, &cancel_flag, |progress| {
            let _ = app.emit("ingest-progress", progress);
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    if let Ok(db_guard) = lock_mutex(&db_for_log) {
        let _ = db_guard.log_activity(
            &now_epoch_string(),
            "ingest",
            "Ingested dropped ROMs",
            &format!(
                "{} moved, {} skipped, {} unmatched",
                res.moved_count, res.skipped_count, res.unmatched_count
            ),
        );
    }
    Ok(res)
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
