use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActivityEntry, AppSettings, CatalogEntryView, ParsedDat, ScanProgress, SystemSummary,
};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::DAT_CATALOG;
use crate::services::dat_downloader::{
    build_http_client, download_dats_batch_async, DatBatchTarget, DownloadOutcome,
};
use crate::services::dat_parser::parse_dat_file;
use crate::services::folder_discovery::populate_folder_status;
use crate::services::process::{open_folder_in_explorer, reveal_in_explorer as reveal_path};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|guard| guard.get_settings()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AppResult<()> {
    let db = state.db.clone();
    let db_for_inbox = state.db.clone();
    let inbox_folder = settings.inbox_folder.clone();
    let inbox_mode = settings.inbox_mode.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|guard| {
            if settings.inbox_mode != "off" && !settings.inbox_folder.trim().is_empty() {
                let linked_folders = guard.list_linked_system_folders()?;
                crate::services::inbox_watcher::validate_inbox_folder_against_library(
                    &settings.inbox_folder,
                    &settings.main_rom_folder,
                    &linked_folders,
                )?;
            }
            guard.save_settings(&settings)
        })
    })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    let _ = state.inbox.configure(
        &inbox_folder,
        &inbox_mode,
        db_for_inbox,
        move |payload| {
            let _ = app.emit("inbox-event", payload);
        },
    );
    Ok(())
}

#[tauri::command]
pub async fn get_dat_catalog(state: State<'_, AppState>) -> AppResult<Vec<CatalogEntryView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| {
            let mut core = Vec::new();
            let mut extended = Vec::new();
            for entry in DAT_CATALOG {
                let already_imported = guard.find_system_id_by_name(entry.system_name).is_some();
                let view = CatalogEntryView {
                    id: entry.id.to_string(),
                    system_name: entry.system_name.to_string(),
                    category: entry.category.to_string(),
                    tier: if entry.is_core { "core" } else { "extended" }.to_string(),
                    already_imported,
                };
                if entry.is_core {
                    core.push(view);
                } else {
                    extended.push(view);
                }
            }
            extended.sort_by_key(|a| a.system_name.to_lowercase());
            core.extend(extended);
            Ok(core)
        })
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
    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DatRefresh,
        "Preloading Catalog DATs",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let dats_dir = state.paths.dats_dir.clone();

    let targets: Vec<DatBatchTarget> = catalog_ids
        .iter()
        .filter_map(|id| DAT_CATALOG.iter().find(|e| e.id == id))
        .map(|entry| DatBatchTarget {
            system_id: 0,
            entry,
            previous_etag: None,
        })
        .collect();

    let client = build_http_client()?;
    let app_clone = app.clone();
    let handle_prog = handle.clone();
    let batch = download_dats_batch_async(
        &client,
        &dats_dir,
        targets,
        false,
        std::sync::Arc::clone(&cancel_flag),
        move |current, total, sys_name, file_name| {
            handle_prog.update_progress("downloading DAT", current, total, file_name);
            let _ = app_clone.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: sys_name.to_string(),
                    phase: "downloading DAT".to_string(),
                    current,
                    total,
                    current_file: file_name.to_string(),
                },
            );
        },
    )
    .await;

    let mut downloaded: Vec<(PathBuf, Option<String>, ParsedDat)> = Vec::new();
    let mut first_err: Option<AppError> = None;
    for item in batch {
        match item.result {
            Ok(DownloadOutcome::Updated { path, etag }) => {
                let p_clone = path.clone();
                match tauri::async_runtime::spawn_blocking(move || parse_dat_file(&p_clone)).await {
                    Ok(Ok(parsed)) => downloaded.push((path, etag, parsed)),
                    Ok(Err(e)) => {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(AppError::Internal(e.to_string()));
                        }
                    }
                }
            }
            Ok(DownloadOutcome::NotModified) => {}
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }

    if downloaded.is_empty() {
        if let Some(err) = first_err {
            handle.fail(&err);
            return Err(err);
        }
    }

    let checked_at = crate::portable::now_epoch_string();
    let db = state.db.clone();
    let dats_dir = state.paths.dats_dir.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut imported = db.write(|guard| {
            let settings = guard.get_settings()?;
            let mut list = Vec::with_capacity(downloaded.len());
            for (path, etag, parsed) in downloaded {
                let id = if let Some(existing_id) = guard.find_system_id_by_name(&parsed.name) {
                    guard.update_system_dat_etag(existing_id, etag.as_deref(), &checked_at)?;
                    existing_id
                } else {
                    let stored_path = format_stored_dat_path(&dats_dir, &path);
                    let id = guard.insert_system(&stored_path, &parsed)?;
                    guard.update_system_dat_etag(id, etag.as_deref(), &checked_at)?;
                    id
                };
                let sys = guard.get_system(id)?;
                if settings.library_mode == "managed"
                    && !settings.main_rom_folder.trim().is_empty()
                    && sys
                        .rom_folder
                        .as_deref()
                        .map(str::trim)
                        .unwrap_or("")
                        .is_empty()
                {
                    let target = std::path::Path::new(&settings.main_rom_folder).join(
                        crate::services::file_ops::sanitize_filename(&sys.name),
                    );
                    guard.set_system_folder(id, &target.display().to_string())?;
                }
                list.push(guard.get_system(id)?);
            }
            Ok(list)
        })?;
        populate_folder_status(&mut imported);
        Ok(imported)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    match &res {
        Ok(list) => handle.complete(format!("{} loaded", list.len()), None),
        Err(e) => handle.fail(e),
    }
    res
}

#[tauri::command]
pub async fn get_activity_log(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> AppResult<Vec<ActivityEntry>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| guard.get_activity_log(limit.unwrap_or(100)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn clear_activity_log(state: State<'_, AppState>) -> AppResult<()> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.write(|guard| guard.clear_activity_log()))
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

#[tauri::command]
pub async fn open_logs_dir(state: State<'_, AppState>) -> AppResult<()> {
    let dir = state.paths.logs_dir.clone();
    tauri::async_runtime::spawn_blocking(move || open_folder_in_explorer(&dir))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_diagnostics_report(
    state: State<'_, AppState>,
) -> AppResult<crate::services::diagnostics::DiagnosticsReport> {
    let db = state.db.clone();
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|guard| crate::services::diagnostics::build_diagnostics_report(&paths, guard))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn export_diagnostics_log(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<()> {
    let db = state.db.clone();
    let paths = state.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let report = db.read(|guard| {
            crate::services::diagnostics::build_diagnostics_report(&paths, guard)
        })?;
        std::fs::write(&path, report.formatted_text.as_bytes())?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn check_app_updates(
    state: State<'_, AppState>,
) -> AppResult<crate::services::updater::UpdateCheckResult> {
    let client = build_http_client()?;
    let is_portable = state.paths.is_portable_mode();
    crate::services::updater::check_github_updates_async(
        &client,
        env!("CARGO_PKG_VERSION"),
        is_portable,
    )
    .await
}
