use crate::app_state::AppState;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{ExtraFileView, RomEntryView};
use crate::services::folder_discovery::folder_contains_files;
use std::collections::HashSet;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_system_roms(
    state: State<'_, AppState>,
    system_id: i64,
    status_filter: Option<String>,
    search: Option<String>,
    region: Option<String>,
    classification: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<RomEntryView>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.get_system_roms_filtered(
            system_id,
            status_filter.as_deref(),
            search.as_deref(),
            region.as_deref(),
            classification.as_deref(),
            limit,
        )
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_all_missing_roms(
    state: State<'_, AppState>,
    search: Option<String>,
    region: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<RomEntryView>> {
    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let (hide_empty, systems) = {
            let guard = lock_mutex(&db_arc)?;
            let hide_empty = guard
                .get_settings()
                .map(|s| s.hide_empty_consoles)
                .unwrap_or(false);
            let systems = if hide_empty {
                guard.get_systems()?
            } else {
                Vec::new()
            };
            (hide_empty, systems)
        };

        let hidden_ids: HashSet<i64> = if hide_empty {
            systems
                .into_iter()
                .filter(|s| {
                    s.have_count == 0
                        && s.rom_folder
                            .as_deref()
                            .map(|f| !folder_contains_files(f))
                            .unwrap_or(false)
                })
                .map(|s| s.id)
                .collect()
        } else {
            HashSet::new()
        };

        let guard = lock_mutex(&db_arc)?;
        guard.get_all_missing_roms(search.as_deref(), region.as_deref(), &hidden_ids, limit)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_extras(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<Vec<ExtraFileView>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.get_extras(system_id)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn search_all_roms(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
) -> AppResult<Vec<RomEntryView>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lock_mutex(&db)?;
        guard.search_all_roms(&query, limit.unwrap_or(30))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
