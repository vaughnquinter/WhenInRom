use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::models::{ExtraFileView, GameDetailView, GamePageResult, RomEntryView};
use crate::services::folder_discovery::folder_contains_files;
use std::collections::HashSet;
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
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| {
            guard.get_system_roms_filtered(
                system_id,
                status_filter.as_deref(),
                search.as_deref(),
                region.as_deref(),
                classification.as_deref(),
                limit,
            )
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn get_system_games(
    state: State<'_, AppState>,
    system_id: i64,
    status_filter: Option<String>,
    search: Option<String>,
    region: Option<String>,
    classification: Option<String>,
    ra_filter: Option<String>,
    port_filter: Option<String>,
    favorite_only: Option<bool>,
    play_status: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<GamePageResult> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut page = db.read(|guard| {
            guard.get_system_games(
                system_id,
                status_filter.as_deref(),
                search.as_deref(),
                region.as_deref(),
                classification.as_deref(),
                ra_filter.as_deref(),
                port_filter.as_deref(),
                favorite_only,
                play_status.as_deref(),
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

#[tauri::command]
pub async fn get_game_detail(
    state: State<'_, AppState>,
    game_id: i64,
) -> AppResult<GameDetailView> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut detail = db.read(|guard| guard.get_game_detail(game_id))?;
        resolve_game_boxart_path(&media_dir, &mut detail.game);
        for clone in &mut detail.clones {
            resolve_game_boxart_path(&media_dir, clone);
        }
        if let Some(ref mut meta) = detail.metadata {
            crate::commands::metadata::resolve_metadata_screenshot_paths(&media_dir, meta);
        }
        Ok(detail)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

pub(crate) fn resolve_game_boxart_path(
    media_dir: &std::path::Path,
    game: &mut crate::models::GameEntryView,
) {
    let media_slug = game.boxart_path.take();
    if game.boxart_status != "cached" {
        return;
    }
    let Some(slug) = media_slug.or_else(|| {
        crate::services::catalog::find_catalog_by_system_name(&game.system_name)
            .map(|c| c.media_slug.to_string())
    }) else {
        return;
    };
    let candidate = crate::services::media::boxart_cache_path(media_dir, &slug, &game.name);
    if candidate.is_file() {
        game.boxart_path = Some(candidate.display().to_string());
    }
}

#[tauri::command]
pub async fn get_all_missing_roms(
    state: State<'_, AppState>,
    search: Option<String>,
    region: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<RomEntryView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (hide_empty, systems) = db.read(|guard| {
            let hide_empty = guard
                .get_settings()
                .map(|s| s.hide_empty_consoles)
                .unwrap_or(false);
            let systems = if hide_empty {
                guard.get_systems()?
            } else {
                Vec::new()
            };
            Ok((hide_empty, systems))
        })?;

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

        db.read(|guard| {
            guard.get_all_missing_roms(search.as_deref(), region.as_deref(), &hidden_ids, limit)
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_extras(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<Vec<ExtraFileView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|guard| guard.get_extras(system_id)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn search_all_roms(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
) -> AppResult<Vec<RomEntryView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| guard.search_all_roms(&query, limit.unwrap_or(30)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
