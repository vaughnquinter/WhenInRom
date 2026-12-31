use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::catalog::find_catalog_by_system_name;
use crate::services::dat_downloader::build_http_client;
use crate::services::jobs::JobKind;
use crate::services::media::{
    clear_media_cache_dir, compute_media_disk_bytes, fetch_boxart_batch_async,
    fetch_single_boxart_async, BoxartFetchResult, MediaCacheStats,
};
use tauri::State;

#[tauri::command]
pub async fn fetch_system_boxart(
    state: State<'_, AppState>,
    system_id: i64,
    retry_missing: Option<bool>,
    owned_only: Option<bool>,
) -> AppResult<BoxartFetchResult> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    let retry = retry_missing.unwrap_or(false);
    let only_owned = owned_only.unwrap_or(true);

    let (system_name, media_slug, items) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| {
            let sys = guard.get_system(system_id)?;
            let slug = sys
                .media_slug
                .clone()
                .or_else(|| find_catalog_by_system_name(&sys.name).map(|c| c.media_slug.to_string()))
                .ok_or_else(|| {
                    AppError::NotFound(format!(
                        "No Libretro-Thumbnails slug configured for \"{}\".",
                        sys.name
                    ))
                })?;
            let games = guard.list_games_for_boxart(system_id, retry, only_owned)?;
            let items: Vec<(i64, String, String)> = games
                .into_iter()
                .map(|(gid, name)| (gid, slug.clone(), name))
                .collect();
            Ok((sys.name, slug, items))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let _ = media_slug;
    if items.is_empty() {
        return Ok(BoxartFetchResult {
            fetched: 0,
            already_cached: 0,
            missing: 0,
            failed: 0,
            cancelled: false,
        });
    }

    let handle = state.jobs.begin_job(
        JobKind::MediaFetch,
        format!("Fetching covers — {system_name}"),
        false,
    )?;
    let cancel_flag = handle.cancel_flag();
    let client = build_http_client()?;
    let handle_prog = handle.clone();

    let (updates, stats) = fetch_boxart_batch_async(
        &client,
        &media_dir,
        items,
        std::sync::Arc::clone(&cancel_flag),
        move |cur, total, name| {
            handle_prog.update_progress("downloading covers", cur, total, name);
        },
    )
    .await;

    let status_updates: Vec<(i64, &str)> = updates
        .iter()
        .map(|(gid, status, _)| (*gid, *status))
        .collect();
    let db_upd = state.db.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        db_upd.write(|guard| guard.update_games_boxart_status(&status_updates))
    })
    .await;

    if stats.cancelled {
        handle.fail(&AppError::Cancelled("Boxart fetch cancelled.".to_string()));
    } else {
        handle.complete(
            format!("{} fetched, {} missing", stats.fetched, stats.missing),
            None,
        );
    }

    Ok(stats)
}

#[tauri::command]
pub async fn fetch_game_boxart(
    state: State<'_, AppState>,
    game_id: i64,
) -> AppResult<Option<String>> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();

    let (game_name, media_slug) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| {
            let detail = guard.get_game_detail(game_id)?;
            let sys = guard.get_system(detail.game.system_id)?;
            let slug = sys
                .media_slug
                .or_else(|| find_catalog_by_system_name(&sys.name).map(|c| c.media_slug.to_string()));
            Ok((detail.game.name, slug))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let Some(slug) = media_slug else {
        return Ok(None);
    };

    let client = build_http_client()?;
    let (status, path_opt) = fetch_single_boxart_async(&client, &media_dir, &slug, &game_name).await;

    let db_upd = state.db.clone();
    let status_owned = status.to_string();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        db_upd.write(|guard| guard.update_games_boxart_status(&[(game_id, &status_owned)]))
    })
    .await;

    Ok(path_opt.map(|p| p.display().to_string()))
}

#[tauri::command]
pub async fn clear_media_cache(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<u64> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let slug = if let Some(sid) = system_id {
            db.read(|guard| {
                let sys = guard.get_system(sid)?;
                Ok(sys.media_slug.or_else(|| {
                    find_catalog_by_system_name(&sys.name).map(|c| c.media_slug.to_string())
                }))
            })?
        } else {
            None
        };
        let freed = clear_media_cache_dir(&media_dir, slug.as_deref())?;
        db.write(|guard| guard.reset_boxart_status(system_id))?;
        Ok(freed)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_media_cache_stats(state: State<'_, AppState>) -> AppResult<MediaCacheStats> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (cached_count, missing_count, pending_count) =
            db.read(|guard| guard.get_boxart_counts())?;
        let disk_bytes = compute_media_disk_bytes(&media_dir);
        Ok(MediaCacheStats {
            cached_count,
            missing_count,
            pending_count,
            disk_bytes,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
