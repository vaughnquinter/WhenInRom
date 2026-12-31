use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::dat_downloader::build_http_client;
use crate::services::jobs::JobKind;
use crate::services::platform::open_folder;
use crate::services::ports::providers::all_providers;
use crate::services::ports::{
    deduplicate_ports, NativePortSourceInput, NativePortSourceView, PortSyncSummary,
    ProviderPortEntry,
};
use crate::services::process::no_window_command;
use crate::services::retroachievements::{
    fetch_ra_console_games_async, match_games_against_ra, test_ra_connection_async,
    RaConnectionTestResult, RaSyncResult,
};
use std::path::Path;
use tauri::State;

#[tauri::command]
pub async fn test_ra_connection(
    username: String,
    api_key: String,
) -> AppResult<RaConnectionTestResult> {
    let client = build_http_client()?;
    test_ra_connection_async(&client, &username, &api_key).await
}

#[tauri::command]
pub async fn sync_retroachievements(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<RaSyncResult> {
    let db = state.db.clone();
    let (api_key, systems) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| {
            let settings = guard.get_settings()?;
            if settings.ra_api_key.trim().is_empty() {
                return Err(AppError::InvalidInput(
                    "Save a RetroAchievements Web API key in Settings -> Integrations first."
                        .to_string(),
                ));
            }
            let list = if let Some(sid) = system_id {
                vec![guard.get_system(sid)?]
            } else {
                guard.get_systems()?
            };
            let targets: Vec<(i64, String, i64)> = list
                .into_iter()
                .filter_map(|s| s.ra_console_id.map(|cid| (s.id, s.name, cid)))
                .collect();
            Ok((settings.ra_api_key, targets))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    if systems.is_empty() {
        return Ok(RaSyncResult {
            systems_synced: 0,
            games_matched: 0,
            wrong_revision_count: 0,
            errors: Vec::new(),
        });
    }

    let handle = state
        .jobs
        .begin_job(JobKind::RaSync, "Syncing RetroAchievements", true)?;
    let client = build_http_client()?;
    let total = systems.len();
    let mut systems_synced = 0usize;
    let mut games_matched = 0usize;
    let mut wrong_revision_count = 0usize;
    let mut errors = Vec::new();

    for (idx, (sys_id, sys_name, console_id)) in systems.into_iter().enumerate() {
        if handle.is_cancelled() {
            let err = AppError::Cancelled("RetroAchievements sync cancelled.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        handle.update_progress("syncing console", idx + 1, total, &sys_name);
        match fetch_ra_console_games_async(&client, console_id, &api_key).await {
            Ok(ra_games) => {
                let db_sync = state.db.clone();
                let res = tauri::async_runtime::spawn_blocking(move || {
                    let local_games = db_sync.read(|g| g.list_games_for_ra_sync(sys_id))?;
                    let matches = match_games_against_ra(&local_games, &ra_games);
                    let supported = matches.iter().filter(|m| m.status == "supported").count();
                    let wrong = matches
                        .iter()
                        .filter(|m| m.status == "wrong_revision")
                        .count();
                    db_sync.write(|g| g.apply_ra_matches(sys_id, &matches))?;
                    Ok::<_, AppError>((supported, wrong))
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;

                match res {
                    Ok((sup, wrong)) => {
                        systems_synced += 1;
                        games_matched += sup;
                        wrong_revision_count += wrong;
                    }
                    Err(e) => errors.push(format!("{sys_name}: {e}")),
                }
            }
            Err(e) => errors.push(format!("{sys_name}: {e}")),
        }
    }

    handle.complete(format!("{games_matched} matched"), None);
    Ok(RaSyncResult {
        systems_synced,
        games_matched,
        wrong_revision_count,
        errors,
    })
}

#[tauri::command]
pub async fn get_native_port_sources(
    state: State<'_, AppState>,
) -> AppResult<Vec<NativePortSourceView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|g| g.list_native_port_sources()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn save_native_port_source(
    state: State<'_, AppState>,
    source: NativePortSourceInput,
) -> AppResult<Vec<NativePortSourceView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.upsert_native_port_source(&source))?;
        db.read(|g| g.list_native_port_sources())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn autodetect_native_port_sources(
    state: State<'_, AppState>,
) -> AppResult<Vec<NativePortSourceView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let providers = all_providers();
        let current = db.read(|g| g.list_native_port_sources())?;
        db.write(|g| {
            for src in current {
                if src.local_path.as_deref().is_some_and(|p| !p.trim().is_empty()) {
                    continue;
                }
                if let Some(prov) = providers.iter().find(|p| p.provider_id() == src.provider) {
                    if let Some(found) = prov.autodetect_local_path() {
                        g.upsert_native_port_source(&NativePortSourceInput {
                            provider: src.provider,
                            enabled: true,
                            local_path: Some(found.display().to_string()),
                            catalog_url: src.catalog_url,
                        })?;
                    }
                }
            }
            Ok(())
        })?;
        db.read(|g| g.list_native_port_sources())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn sync_native_ports(state: State<'_, AppState>) -> AppResult<PortSyncSummary> {
    let db = state.db.clone();
    let sources = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| g.list_native_port_sources())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let handle = state
        .jobs
        .begin_job(JobKind::PortSync, "Syncing Native PC Ports", true)?;
    let providers = all_providers();
    let client = build_http_client()?;
    let now = crate::portable::now_epoch_string();

    let mut enabled_sources: Vec<_> = sources.into_iter().filter(|s| s.enabled).collect();
    enabled_sources.sort_by_key(|s| match s.provider.as_str() {
        "fallback_catalog" => 0,
        "awesome_decomp_games" => 1,
        "decompbuddy" => 2,
        _ => 3,
    });
    let total = enabled_sources.len();
    let mut collected: Vec<ProviderPortEntry> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut synced_providers: Vec<String> = Vec::new();

    for (idx, src) in enabled_sources.into_iter().enumerate() {
        if handle.is_cancelled() {
            let err = AppError::Cancelled("Native port sync cancelled.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        handle.update_progress("syncing source", idx + 1, total, &src.display_name);
        let Some(prov) = providers.iter().find(|p| p.provider_id() == src.provider) else {
            continue;
        };

        if src.provider == "fallback_catalog" {
            collected.extend(prov.parse_local_install(Path::new(".")));
            synced_providers.push(src.provider);
            continue;
        }

        if let Some(ref lp) = src.local_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let path = Path::new(lp);
            if path.exists() {
                collected.extend(prov.parse_local_install(path));
            }
        }

        let catalog_url = src
            .catalog_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| prov.default_catalog_url());

        if let Some(url) = catalog_url {
            match client.get(url).send().await {
                Ok(resp) if resp.status().is_success() => match resp.text().await {
                    Ok(body) => match prov.parse_remote_catalog(&body) {
                        Ok(entries) => collected.extend(entries),
                        Err(e) => warnings.push(format!("{}: {e}", src.display_name)),
                    },
                    Err(e) => warnings.push(format!("{}: {e}", src.display_name)),
                },
                Ok(resp) => warnings.push(format!(
                    "{}: remote feed unavailable (HTTP {})",
                    src.display_name,
                    resp.status()
                )),
                Err(e) => warnings.push(format!("{}: {e}", src.display_name)),
            }
        }
        synced_providers.push(src.provider);
    }

    let merged = deduplicate_ports(collected);
    let ports_total = merged.len();
    let db_save = state.db.clone();
    let (matched_games, installed_ready, rom_verified_ready) =
        tauri::async_runtime::spawn_blocking(move || {
            db_save.write(|g| {
                let counts = g.replace_native_ports_and_rematch(&merged)?;
                for prov_id in &synced_providers {
                    let _ = g.update_native_port_source_sync(prov_id, None, &now);
                }
                Ok::<_, AppError>(counts)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    handle.complete(format!("{matched_games} game(s) matched"), None);
    Ok(PortSyncSummary {
        sources_checked: total,
        ports_total,
        matched_games,
        installed_ready,
        rom_verified_ready,
        warnings,
    })
}

#[tauri::command]
pub async fn launch_native_port_handoff(
    state: State<'_, AppState>,
    port_id: i64,
) -> AppResult<()> {
    let db = state.db.clone();
    let path_opt = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| g.get_native_port_launch_path(port_id))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let Some(raw_path) = path_opt else {
        return Err(AppError::NotFound(
            "No local launcher path configured for this native port.".to_string(),
        ));
    };
    let target = Path::new(&raw_path);
    if !target.exists() {
        return Err(AppError::NotFound(format!(
            "Launcher path does not exist: {raw_path}"
        )));
    }
    if target.is_dir() {
        open_folder(target)
    } else {
        no_window_command(&raw_path)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to launch port: {e}")))?;
        Ok(())
    }
}

#[tauri::command]
pub async fn open_external_url(url: String) -> AppResult<()> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| AppError::InvalidInput("Invalid URL.".to_string()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::InvalidInput(
            "Only https:// URLs may be opened externally.".to_string(),
        ));
    }
    let clean = parsed.to_string();
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(&clean)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open browser: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        no_window_command("open")
            .arg(&clean)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open browser: {e}")))?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        no_window_command("xdg-open")
            .arg(&clean)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open browser: {e}")))?;
        Ok(())
    }
}
