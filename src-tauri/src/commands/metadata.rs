use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::dat_downloader::build_http_client;
use crate::services::jobs::JobKind;
use crate::services::metadata::igdb::{
    fetch_igdb_metadata_async, fetch_igdb_token_async, test_igdb_connection_async,
};
use crate::services::metadata::screenscraper::{
    fetch_screenscraper_metadata_async, test_screenscraper_connection_async,
};
use crate::services::metadata::{
    download_screenshots_async, fetch_libretro_screenshots_async, GameMetadataView,
    MetadataConnectionTestResult, MetadataFetchResult, MetadataGameInput, ScrapedMetadata,
};
use std::path::Path;
use std::sync::Arc;
use tauri::State;

pub(crate) fn resolve_metadata_screenshot_paths(media_dir: &Path, meta: &mut GameMetadataView) {
    meta.screenshots = meta
        .screenshots
        .iter()
        .filter_map(|rel| {
            let trimmed = rel.trim();
            if trimmed.is_empty() {
                return None;
            }
            let p = Path::new(trimmed);
            let candidate = if p.is_absolute() {
                p.to_path_buf()
            } else {
                media_dir.join(trimmed)
            };
            candidate.is_file().then(|| candidate.display().to_string())
        })
        .collect();
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn test_metadata_provider(
    provider: String,
    username: Option<String>,
    password: Option<String>,
    dev_id: Option<String>,
    dev_password: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> AppResult<MetadataConnectionTestResult> {
    let client = build_http_client()?;
    match provider.trim().to_ascii_lowercase().as_str() {
        "screenscraper" => {
            test_screenscraper_connection_async(
                &client,
                username.as_deref().unwrap_or(""),
                password.as_deref().unwrap_or(""),
                dev_id.as_deref(),
                dev_password.as_deref(),
            )
            .await
        }
        "igdb" => {
            test_igdb_connection_async(
                &client,
                client_id.as_deref().unwrap_or(""),
                client_secret.as_deref().unwrap_or(""),
            )
            .await
        }
        other => Err(AppError::InvalidInput(format!(
            "Unsupported metadata provider: {other}"
        ))),
    }
}

async fn scrape_single_game_with_fallback(
    client: &reqwest::Client,
    media_dir: &Path,
    settings: &crate::models::AppSettings,
    igdb_token: Option<&str>,
    provider_pref: &str,
    input: &MetadataGameInput,
) -> AppResult<Option<(ScrapedMetadata, Vec<String>)>> {
    let slug = input
        .media_slug
        .clone()
        .or_else(|| {
            input
                .catalog_id
                .as_deref()
                .and_then(crate::services::catalog::find_catalog_by_id)
                .map(|c| c.media_slug.to_string())
        })
        .unwrap_or_default();

    let try_ss = matches!(provider_pref, "auto" | "screenscraper")
        && !settings.screenscraper_username.trim().is_empty()
        && !settings.screenscraper_password.trim().is_empty();
    let try_igdb = matches!(provider_pref, "auto" | "igdb")
        && !settings.igdb_client_id.trim().is_empty()
        && igdb_token.is_some();

    let mut scraped: Option<ScrapedMetadata> = None;
    if try_ss {
        match fetch_screenscraper_metadata_async(client, settings, input).await {
            Ok(Some(m)) => scraped = Some(m),
            Ok(None) => {}
            Err(e) => {
                if provider_pref == "screenscraper" {
                    return Err(e);
                }
                tracing::debug!(game = %input.name, error = %e, "ScreenScraper lookup failed, falling back");
            }
        }
    }

    if scraped.is_none() && try_igdb {
        if let Some(token) = igdb_token {
            match fetch_igdb_metadata_async(client, &settings.igdb_client_id, token, input).await {
                Ok(Some(m)) => scraped = Some(m),
                Ok(None) => {}
                Err(e) => {
                    if provider_pref == "igdb" {
                        return Err(e);
                    }
                    tracing::debug!(game = %input.name, error = %e, "IGDB lookup failed, falling back");
                }
            }
        }
    }

    let mut shots: Vec<String> = Vec::new();
    if let Some(ref meta) = scraped {
        if !slug.is_empty() && !meta.screenshot_urls.is_empty() {
            shots = download_screenshots_async(
                client,
                media_dir,
                &slug,
                &input.name,
                &meta.screenshot_urls,
            )
            .await;
        }
    }

    // Zero-key Libretro Snap/Title screenshot fallback
    if shots.is_empty() && !slug.is_empty() && matches!(provider_pref, "auto" | "libretro") {
        shots = fetch_libretro_screenshots_async(client, media_dir, &slug, &input.name).await;
    }

    if let Some(meta) = scraped {
        return Ok(Some((meta, shots)));
    }
    if !shots.is_empty() {
        return Ok(Some((
            ScrapedMetadata {
                release_year: None,
                genre: None,
                developer: None,
                publisher: None,
                overview: None,
                players: None,
                rating: None,
                provider: "libretro".to_string(),
                provider_game_id: None,
                screenshot_urls: Vec::new(),
            },
            shots,
        )));
    }
    Ok(None)
}

#[tauri::command]
pub async fn fetch_game_metadata(
    state: State<'_, AppState>,
    game_id: i64,
    provider: Option<String>,
) -> AppResult<Option<GameMetadataView>> {
    let db = state.db.clone();
    let media_dir = state.paths.media_dir.clone();
    let (settings, input) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| Ok((g.get_settings()?, g.get_game_for_metadata_scrape(game_id)?)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let provider_pref = provider
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();
    let client = build_http_client()?;
    let igdb_token = if matches!(provider_pref.as_str(), "auto" | "igdb")
        && !settings.igdb_client_id.trim().is_empty()
        && !settings.igdb_client_secret.trim().is_empty()
    {
        fetch_igdb_token_async(&client, &settings.igdb_client_id, &settings.igdb_client_secret)
            .await
            .ok()
    } else {
        None
    };

    let res = scrape_single_game_with_fallback(
        &client,
        &media_dir,
        &settings,
        igdb_token.as_deref(),
        &provider_pref,
        &input,
    )
    .await?;

    let Some((meta, shots)) = res else {
        return Ok(None);
    };

    let db_save = state.db.clone();
    let media_dir_res = state.paths.media_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db_save.write(|g| g.upsert_game_metadata(game_id, &meta, &shots))?;
        let mut stored = db_save.read(|g| g.get_game_metadata(game_id))?;
        if let Some(ref mut view) = stored {
            resolve_metadata_screenshot_paths(&media_dir_res, view);
        }
        Ok(stored)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn fetch_system_metadata(
    state: State<'_, AppState>,
    system_id: i64,
    provider: Option<String>,
    owned_only: Option<bool>,
    overwrite: Option<bool>,
) -> AppResult<MetadataFetchResult> {
    let db = state.db.clone();
    let (settings, system_name, games) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| {
            let settings = g.get_settings()?;
            let sys = g.get_system(system_id)?;
            let games = g.list_games_for_metadata_scrape(
                system_id,
                owned_only.unwrap_or(true),
                overwrite.unwrap_or(false),
            )?;
            Ok((settings, sys.name, games))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    if games.is_empty() {
        return Ok(MetadataFetchResult {
            fetched: 0,
            skipped: 0,
            missing: 0,
            failed: 0,
            screenshots_cached: 0,
            cancelled: false,
        });
    }

    let handle = state.jobs.begin_job(
        JobKind::MetadataFetch,
        format!("Fetching metadata: {system_name}"),
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let client = build_http_client()?;
    let provider_pref = provider
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();

    let igdb_token = if matches!(provider_pref.as_str(), "auto" | "igdb")
        && !settings.igdb_client_id.trim().is_empty()
        && !settings.igdb_client_secret.trim().is_empty()
    {
        fetch_igdb_token_async(&client, &settings.igdb_client_id, &settings.igdb_client_secret)
            .await
            .ok()
    } else {
        None
    };

    let total = games.len();
    let sem = Arc::new(tokio::sync::Semaphore::new(3));
    let mut fetched = 0usize;
    let mut missing = 0usize;
    let mut failed = 0usize;
    let mut screenshots_cached = 0usize;
    let mut cancelled = false;
    let media_dir = state.paths.media_dir.clone();

    let mut handles = Vec::with_capacity(total);
    for input in games {
        let client = client.clone();
        let media_dir = media_dir.clone();
        let settings = settings.clone();
        let igdb_token = igdb_token.clone();
        let provider_pref = provider_pref.clone();
        let cancel = Arc::clone(&cancel_flag);
        let sem = Arc::clone(&sem);
        let game_id = input.game_id;
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return (game_id, Ok(None), true);
            }
            let res = scrape_single_game_with_fallback(
                &client,
                &media_dir,
                &settings,
                igdb_token.as_deref(),
                &provider_pref,
                &input,
            )
            .await;
            (game_id, res, false)
        }));
    }

    let mut to_save: Vec<(i64, ScrapedMetadata, Vec<String>)> = Vec::new();
    for (idx, jh) in handles.into_iter().enumerate() {
        let Ok((game_id, res, was_cancelled)) = jh.await else {
            failed += 1;
            continue;
        };
        if was_cancelled {
            cancelled = true;
            continue;
        }
        handle.update_progress("scraping", idx + 1, total, format!("game #{game_id}"));
        match res {
            Ok(Some((meta, shots))) => {
                fetched += 1;
                screenshots_cached += shots.len();
                to_save.push((game_id, meta, shots));
            }
            Ok(None) => missing += 1,
            Err(_) => failed += 1,
        }
    }

    if !to_save.is_empty() {
        let db_save = state.db.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            db_save.write(|g| {
                for (game_id, meta, shots) in to_save {
                    let _ = g.upsert_game_metadata(game_id, &meta, &shots);
                }
                Ok(())
            })
        })
        .await;
    }

    if cancelled {
        let err = AppError::Cancelled("Metadata fetch cancelled.".to_string());
        handle.fail(&err);
    } else {
        handle.complete(format!("{fetched} fetched"), None);
    }

    Ok(MetadataFetchResult {
        fetched,
        skipped: 0,
        missing,
        failed,
        screenshots_cached,
        cancelled,
    })
}
