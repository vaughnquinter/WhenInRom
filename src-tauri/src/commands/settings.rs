use crate::app_state::AppState;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{
    ActivityEntry, AppSettings, CatalogEntryView, ParsedDat, ScanProgress, SystemSummary,
};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::{CatalogEntry, DAT_CATALOG};
use crate::services::dat_downloader::ensure_dat_downloaded;
use crate::services::dat_parser::parse_dat_file;
use crate::services::folder_discovery::populate_folder_status;
use crate::services::process::{open_folder_in_explorer, reveal_in_explorer as reveal_path};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.get_settings()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> AppResult<()> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = lock_mutex(&db)?;
        guard.save_settings(&settings)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_dat_catalog(state: State<'_, AppState>) -> AppResult<Vec<CatalogEntryView>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        let mut out = Vec::with_capacity(DAT_CATALOG.len());
        for entry in DAT_CATALOG {
            let already_imported = guard.find_system_id_by_name(entry.system_name).is_some();
            out.push(CatalogEntryView {
                id: entry.id.to_string(),
                system_name: entry.system_name.to_string(),
                category: entry.category.to_string(),
                already_imported,
            });
        }
        Ok(out)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preload_dats(
    app: AppHandle,
    state: State<'_, AppState>,
    catalog_ids: Vec<String>,
) -> AppResult<Vec<SystemSummary>> {
    let dats_dir = state.paths.dats_dir.clone();
    let total = catalog_ids.len();

    let entries: Vec<&'static CatalogEntry> = catalog_ids
        .iter()
        .filter_map(|id| DAT_CATALOG.iter().find(|e| e.id == id))
        .collect();

    let downloaded = tauri::async_runtime::spawn_blocking(move || {
        let mut results: Vec<(PathBuf, ParsedDat)> = Vec::new();
        for (idx, entry) in entries.iter().enumerate() {
            let _ = app.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: entry.system_name.to_string(),
                    phase: "downloading DAT".to_string(),
                    current: idx + 1,
                    total,
                    current_file: entry.file_name.to_string(),
                },
            );
            let path = ensure_dat_downloaded(&dats_dir, entry, false)?;
            let parsed = parse_dat_file(&path)?;
            results.push((path, parsed));
        }
        Ok::<_, AppError>(results)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let db_arc = Arc::clone(&state.db);
    let dats_dir = state.paths.dats_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut imported = {
            let mut db = lock_mutex(&db_arc)?;
            let mut list = Vec::with_capacity(downloaded.len());
            for (path, parsed) in downloaded {
                if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    list.push(db.get_system(existing_id)?);
                } else {
                    let stored_path = format_stored_dat_path(&dats_dir, &path);
                    let id = db.insert_system(&stored_path, &parsed)?;
                    list.push(db.get_system(id)?);
                }
            }
            list
        };
        populate_folder_status(&mut imported);
        Ok(imported)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_activity_log(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> AppResult<Vec<ActivityEntry>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.get_activity_log(limit.unwrap_or(100))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn clear_activity_log(state: State<'_, AppState>) -> AppResult<()> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.clear_activity_log()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn reveal_in_explorer(path: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || reveal_path(&path))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn open_data_dir(state: State<'_, AppState>) -> AppResult<()> {
    let dir = state.paths.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || open_folder_in_explorer(&dir))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}
