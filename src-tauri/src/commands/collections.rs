use crate::app_state::AppState;
use crate::commands::roms::resolve_game_boxart_path;
use crate::db::collections::{CollectionView, LibraryCountsView};
use crate::error::{AppError, AppResult};
use crate::models::GamePageResult;
use tauri::State;

#[tauri::command]
pub async fn list_collections(state: State<'_, AppState>) -> AppResult<Vec<CollectionView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|g| g.list_collections()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_library_counts(state: State<'_, AppState>) -> AppResult<LibraryCountsView> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|g| g.get_library_counts()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn create_collection(
    state: State<'_, AppState>,
    name: String,
    kind: Option<String>,
    query_json: Option<String>,
) -> AppResult<CollectionView> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| {
            g.create_collection(
                &name,
                kind.as_deref().unwrap_or("custom"),
                query_json.as_deref(),
            )
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn rename_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    name: String,
) -> AppResult<()> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.rename_collection(collection_id, &name))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn delete_collection(state: State<'_, AppState>, collection_id: i64) -> AppResult<()> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.write(|g| g.delete_collection(collection_id)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn set_game_favorite(
    state: State<'_, AppState>,
    game_id: i64,
    is_favorite: bool,
) -> AppResult<bool> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.set_game_favorite(game_id, is_favorite))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn set_game_play_status(
    state: State<'_, AppState>,
    game_id: i64,
    play_status: Option<String>,
) -> AppResult<Option<String>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.set_game_play_status(game_id, play_status.as_deref()))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn add_games_to_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    game_ids: Vec<i64>,
) -> AppResult<usize> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.add_games_to_collection(collection_id, &game_ids))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn remove_games_from_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    game_ids: Vec<i64>,
) -> AppResult<usize> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.remove_games_from_collection(collection_id, &game_ids))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn get_collection_games(
    state: State<'_, AppState>,
    built_in: Option<String>,
    collection_id: Option<i64>,
    search: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<GamePageResult> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut page = db.read(|guard| {
            guard.get_collection_games(
                built_in.as_deref(),
                collection_id,
                search.as_deref(),
                sort_by.as_deref(),
                sort_dir.as_deref(),
                offset.unwrap_or(0),
                limit.unwrap_or(200),
            )
        })?;
        for game in &mut page.items {
            resolve_game_boxart_path(&media_dir, game);
        }
        Ok(page)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
