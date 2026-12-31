use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::models::system::FolderMappingInput;
use crate::models::{DiscoverResult, ParsedDat, ScanProgress, SystemSummary};
use crate::portable::{format_stored_dat_path, now_epoch_string, resolve_dat_path};
use crate::services::catalog::{find_catalog_by_id, match_folder_to_catalog, CatalogEntry};
use crate::services::dat_downloader::{
    build_http_client, download_dats_batch_async, ensure_dat_downloaded, DatBatchTarget,
    DownloadOutcome,
};
use crate::services::dat_parser::parse_dat_file;
use crate::services::folder_discovery::{
    collect_candidate_rom_dirs, folder_contains_files, populate_folder_status,
    populate_single_folder_status, reconcile_alias_folders_unlocked,
};
use crate::services::scanner::{run_scan, ScanRequest};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub async fn scan_system_inner(
    app: AppHandle,
    state: &AppState,
    system_id: i64,
    cancel_flag: &Arc<AtomicBool>,
) -> AppResult<SystemSummary> {
    let db_pool = state.db.clone();
    let dats_dir = state.paths.dats_dir.clone();

    let (system, mut dat_roms, settings, scan_cache) =
        tauri::async_runtime::spawn_blocking(move || {
            db_pool.read(|db| {
                let system = db.get_system(system_id)?;
                let dat_roms = db.get_system_roms_raw(system_id)?;
                let settings = db.get_settings()?;
                let scan_cache = db.load_scan_cache().unwrap_or_default();
                Ok((system, dat_roms, settings, scan_cache))
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let resolved_dat_path = resolve_dat_path(&dats_dir, &system.dat_path);
    if !dat_roms.is_empty()
        && dat_roms.iter().all(|r| r.serial.is_none())
        && resolved_dat_path.exists()
    {
        let db_pool = state.db.clone();
        if let Ok(Ok(parsed)) =
            tauri::async_runtime::spawn_blocking(move || parse_dat_file(&resolved_dat_path)).await
        {
            if parsed.iter_roms().any(|e| e.serial.is_some()) {
                if let Ok(Ok(refreshed)) = tauri::async_runtime::spawn_blocking(move || {
                    db_pool.write(|db| {
                        let entries: Vec<_> = parsed.iter_roms().collect();
                        db.backfill_serials(system_id, &entries)?;
                        db.get_system_roms_raw(system_id)
                    })
                })
                .await
                {
                    dat_roms = refreshed;
                }
            }
        }
    }

    let folder = system.rom_folder.clone().ok_or_else(|| {
        AppError::InvalidInput("No ROM folder linked to this system yet.".to_string())
    })?;

    let folder_path = PathBuf::from(&folder);
    if !folder_path.exists() {
        let is_lazy_managed = settings.library_mode == "managed"
            && !settings.main_rom_folder.trim().is_empty()
            && Path::new(&settings.main_rom_folder).is_dir()
            && folder_path.starts_with(Path::new(&settings.main_rom_folder));
        if is_lazy_managed {
            let db_pool = state.db.clone();
            return tauri::async_runtime::spawn_blocking(move || {
                let mut summary = db_pool.write(|db| {
                    let ts = now_epoch_string();
                    db.apply_scan_results(system_id, &ts, &[], &[])?;
                    db.get_system(system_id)
                })?;
                populate_single_folder_status(&mut summary);
                Ok(summary)
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        return Err(AppError::NotFound(format!(
            "Linked ROM folder does not exist: {}",
            folder
        )));
    }

    let app_clone = app.clone();
    let sys_name = system.name.clone();
    let cancel_clone = Arc::clone(cancel_flag);
    let output = tauri::async_runtime::spawn_blocking(move || {
        let req = ScanRequest {
            system_id,
            system_name: &sys_name,
            folder: &folder_path,
            dat_roms: &dat_roms,
            settings: &settings,
            scan_cache: &scan_cache,
            cancel_flag: &cancel_clone,
        };
        run_scan(&req, |progress| {
            let _ = app_clone.emit("scan-progress", progress);
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let db_pool = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut summary = db_pool.write(|db| {
            let _ = db.upsert_scan_cache(&output.new_cache_entries);
            let ts = now_epoch_string();
            db.apply_scan_results(system_id, &ts, &output.updates, &output.extras)?;
            let summary = db.get_system(system_id)?;
            let _ = db.log_activity(
                &ts,
                "scan",
                &format!("Scanned {}", summary.name),
                &format!(
                    "{} / {} verified, {} extras",
                    summary.have_count, summary.total_roms, summary.extra_count
                ),
            );
            Ok(summary)
        })?;
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn scan_system(
    app: AppHandle,
    state: State<'_, AppState>,
    system_id: i64,
) -> AppResult<SystemSummary> {
    let handle = state
        .jobs
        .begin_job(crate::services::jobs::JobKind::Scan, "Scanning system", true)?;
    let cancel_flag = handle.cancel_flag();
    match scan_system_inner(app, &state, system_id, &cancel_flag).await {
        Ok(summary) => {
            handle.complete("done", None);
            Ok(summary)
        }
        Err(e) => {
            handle.fail(&e);
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn scan_all_systems(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<SystemSummary>> {
    let handle = state
        .jobs
        .begin_job(crate::services::jobs::JobKind::Scan, "Scanning all systems", true)?;
    let cancel_flag = handle.cancel_flag();

    let db_pool = state.db.clone();
    let (library_mode, systems) = match tauri::async_runtime::spawn_blocking(move || {
        reconcile_alias_folders_unlocked(&db_pool);
        db_pool.read(|db| {
            let s = db.get_settings()?;
            let systems = db.get_systems()?;
            Ok((s.library_mode, systems))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
    {
        Ok(Ok(data)) => data,
        Ok(Err(e)) | Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    let systems_to_scan: Vec<SystemSummary> = systems
        .into_iter()
        .filter(|s| {
            let Some(ref folder) = s.rom_folder else {
                return false;
            };
            !(library_mode == "managed"
                && !Path::new(folder).exists()
                && s.have_count == 0
                && s.bad_hash_count == 0
                && s.extra_count == 0)
        })
        .collect();

    let total_sys = systems_to_scan.len();
    let mut done_sys = 0usize;
    let mut scan_errors: Vec<String> = Vec::new();
    for sys in systems_to_scan {
        if cancel_flag.load(Ordering::Relaxed) {
            let err = AppError::Cancelled("Scan cancelled by user.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        done_sys += 1;
        handle.update_progress("scanning", done_sys, total_sys, &sys.name);
        if let Err(e) = scan_system_inner(app.clone(), &state, sys.id, &cancel_flag).await {
            if matches!(e, AppError::Cancelled(_)) || cancel_flag.load(Ordering::Relaxed) {
                let err = AppError::Cancelled("Scan cancelled by user.".to_string());
                handle.fail(&err);
                return Err(err);
            }
            scan_errors.push(format!("{}: {}", sys.name, e));
        }
    }

    if !scan_errors.is_empty() {
        let err = AppError::ExternalTool(format!(
            "Some systems failed to scan: {}",
            scan_errors.into_iter().take(3).collect::<Vec<_>>().join("; ")
        ));
        handle.fail(&err);
        return Err(err);
    }

    let db_pool = state.db.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut final_systems = db_pool.read(|db| db.get_systems())?;
        populate_folder_status(&mut final_systems);
        Ok(final_systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    handle.complete("done", None);
    res
}

#[tauri::command]
pub fn cancel_active_operation(state: State<'_, AppState>) {
    state.jobs.cancel_all();
}

#[tauri::command]
pub async fn discover_main_rom_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
    auto_download_dats: bool,
) -> AppResult<DiscoverResult> {
    let db_pool = state.db.clone();
    let dats_dir = state.paths.dats_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&folder_path);
        if !root.exists() || !root.is_dir() {
            return Err(AppError::NotFound(format!(
                "Folder does not exist: {}",
                folder_path
            )));
        }

        db_pool.write(|db| {
            let mut settings = db.get_settings()?;
            settings.main_rom_folder = folder_path.clone();
            db.save_settings(&settings)
        })?;

        let subdirs = collect_candidate_rom_dirs(&root);

        let mut matched_entries: Vec<(PathBuf, Option<&'static CatalogEntry>, Option<i64>)> =
            Vec::new();
        let mut unmatched_folders: Vec<String> = Vec::new();
        let mut cat_index_map: HashMap<&'static str, usize> = HashMap::new();

        db_pool.read(|db| {
            for (dir_name, dir_path) in subdirs {
                if let Some(cat) = match_folder_to_catalog(&dir_name) {
                    let existing_id = db.find_system_id_by_name(cat.system_name);
                    if let Some(&prev_idx) = cat_index_map.get(cat.id) {
                        let prev_has_files = matched_entries[prev_idx]
                            .0
                            .to_str()
                            .map(folder_contains_files)
                            .unwrap_or(false);
                        let cur_has_files = dir_path
                            .to_str()
                            .map(folder_contains_files)
                            .unwrap_or(false);
                        if !prev_has_files && cur_has_files {
                            matched_entries[prev_idx] = (dir_path, Some(cat), existing_id);
                        }
                    } else {
                        let idx = matched_entries.len();
                        cat_index_map.insert(cat.id, idx);
                        matched_entries.push((dir_path, Some(cat), existing_id));
                    }
                } else if let Some(existing_id) = db.find_system_id_by_name(&dir_name) {
                    matched_entries.push((dir_path, None, Some(existing_id)));
                } else {
                    unmatched_folders.push(dir_name);
                }
            }
            Ok(())
        })?;

        let to_download: Vec<(PathBuf, &'static CatalogEntry)> = matched_entries
            .iter()
            .filter_map(|(dir_path, cat_opt, existing_opt)| {
                if existing_opt.is_none() && auto_download_dats {
                    cat_opt.map(|c| (dir_path.clone(), c))
                } else {
                    None
                }
            })
            .collect();

        let total_dl = to_download.len();
        let mut downloaded_parsed: Vec<(PathBuf, PathBuf, ParsedDat)> = Vec::new();
        for (idx, (rom_dir, cat)) in to_download.into_iter().enumerate() {
            let _ = app.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: cat.system_name.to_string(),
                    phase: "downloading DAT".to_string(),
                    current: idx + 1,
                    total: total_dl,
                    current_file: cat.file_name.to_string(),
                },
            );
            if let Ok(dat_path) = ensure_dat_downloaded(&dats_dir, cat, false) {
                if let Ok(parsed) = parse_dat_file(&dat_path) {
                    downloaded_parsed.push((rom_dir, dat_path, parsed));
                }
            }
        }

        let downloaded_count = downloaded_parsed.len();
        let matched_count = db_pool.write(|db| {
            let mut matched_count = 0;
            for (rom_dir, _cat, existing_opt) in &matched_entries {
                if let Some(sys_id) = existing_opt {
                    db.set_system_folder(*sys_id, &rom_dir.display().to_string())?;
                    matched_count += 1;
                }
            }
            for (rom_dir, dat_path, parsed) in downloaded_parsed {
                let sys_id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    existing_id
                } else {
                    let stored_path = format_stored_dat_path(&dats_dir, &dat_path);
                    db.insert_system(&stored_path, &parsed)?
                };
                db.set_system_folder(sys_id, &rom_dir.display().to_string())?;
                matched_count += 1;
            }
            Ok(matched_count)
        })?;

        Ok(DiscoverResult {
            main_folder: folder_path,
            matched_count,
            downloaded_count,
            unmatched_folders,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn apply_external_folder_mappings(
    app: AppHandle,
    state: State<'_, AppState>,
    main_folder: String,
    folder_mappings: Vec<FolderMappingInput>,
) -> AppResult<Vec<SystemSummary>> {
    let trimmed_main = main_folder.trim().to_string();
    if trimmed_main.is_empty() || !Path::new(&trimmed_main).is_dir() {
        return Err(AppError::NotFound(format!(
            "Folder does not exist: {}",
            main_folder
        )));
    }
    if folder_mappings.is_empty() {
        return Err(AppError::InvalidInput(
            "Select at least one console folder to link.".to_string(),
        ));
    }

    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DatRefresh,
        "Linking External Folders",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();
    let db_pool = state.db.clone();
    let dats_dir = state.paths.dats_dir.clone();

    let mut folder_by_catalog: HashMap<&'static str, String> = HashMap::new();
    for m in &folder_mappings {
        if let Some(cat) = find_catalog_by_id(&m.catalog_id) {
            folder_by_catalog
                .entry(cat.id)
                .or_insert_with(|| m.folder_path.clone());
        }
    }
    if folder_by_catalog.is_empty() {
        let err = AppError::InvalidInput("No valid console catalog mappings provided.".to_string());
        handle.fail(&err);
        return Err(err);
    }

    let (missing_entries, existing_links) = {
        let db_r = db_pool.clone();
        let cat_map = folder_by_catalog.clone();
        let res = tauri::async_runtime::spawn_blocking(move || {
            db_r.read(|db| {
                let mut missing: Vec<&'static CatalogEntry> = Vec::new();
                let mut existing: Vec<(i64, String, String)> = Vec::new();
                for (cat_id, folder_path) in cat_map {
                    let Some(entry) = find_catalog_by_id(cat_id) else {
                        continue;
                    };
                    if let Some(sys_id) = db.find_system_id_by_name(entry.system_name) {
                        existing.push((sys_id, entry.system_name.to_string(), folder_path));
                    } else {
                        missing.push(entry);
                    }
                }
                Ok::<_, AppError>((missing, existing))
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
        match res {
            Ok(v) => v,
            Err(e) => {
                handle.fail(&e);
                return Err(e);
            }
        }
    };

    let mut newly_parsed: Vec<(&'static CatalogEntry, PathBuf, Option<String>, ParsedDat)> =
        Vec::new();
    if !missing_entries.is_empty() {
        let client = match build_http_client() {
            Ok(c) => c,
            Err(e) => {
                handle.fail(&e);
                return Err(e);
            }
        };
        let targets: Vec<DatBatchTarget> = missing_entries
            .into_iter()
            .map(|entry| DatBatchTarget {
                system_id: 0,
                entry,
                previous_etag: None,
            })
            .collect();
        let app_dl = app.clone();
        let handle_prog = handle.clone();
        let batch = download_dats_batch_async(
            &client,
            &dats_dir,
            targets,
            false,
            Arc::clone(&cancel_flag),
            move |current, total, sys_name, file_name| {
                handle_prog.update_progress("downloading DAT", current, total, file_name);
                let _ = app_dl.emit(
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
        if cancel_flag.load(Ordering::Relaxed) {
            let err = AppError::Cancelled("Operation cancelled by user.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        for item in batch {
            if let Ok(DownloadOutcome::Updated { path, etag }) = item.result {
                let p_clone = path.clone();
                if let Ok(Ok(parsed)) =
                    tauri::async_runtime::spawn_blocking(move || parse_dat_file(&p_clone)).await
                {
                    newly_parsed.push((item.entry, path, etag, parsed));
                }
            }
        }
    }

    let checked_at = now_epoch_string();
    let linked_to_scan = {
        let db_w = db_pool.clone();
        let dats_dir_w = dats_dir.clone();
        let main_save = trimmed_main.clone();
        let cat_map = folder_by_catalog.clone();
        let res = tauri::async_runtime::spawn_blocking(move || {
            db_w.write(|db| {
                let mut settings = db.get_settings()?;
                settings.library_mode = "external".to_string();
                settings.main_rom_folder = main_save;
                db.save_settings(&settings)?;

                let mut to_scan: Vec<(i64, String, String)> = existing_links;
                for (sys_id, _name, folder_path) in &to_scan {
                    db.set_system_folder(*sys_id, folder_path)?;
                }

                for (entry, dat_path, etag, parsed) in newly_parsed {
                    let sys_id = if let Some(eid) = db.find_system_id_by_name(&parsed.name) {
                        eid
                    } else {
                        let stored = format_stored_dat_path(&dats_dir_w, &dat_path);
                        db.insert_system(&stored, &parsed)?
                    };
                    let _ = db.update_system_dat_etag(sys_id, etag.as_deref(), &checked_at);
                    if let Some(folder_path) = cat_map.get(entry.id) {
                        db.set_system_folder(sys_id, folder_path)?;
                        to_scan.push((sys_id, entry.system_name.to_string(), folder_path.clone()));
                    }
                }
                Ok::<_, AppError>(to_scan)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
        match res {
            Ok(v) => v,
            Err(e) => {
                handle.fail(&e);
                return Err(e);
            }
        }
    };

    for (sys_id, sys_name, folder_path) in &linked_to_scan {
        if cancel_flag.load(Ordering::Relaxed) {
            let err = AppError::Cancelled("Operation cancelled by user.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        let f_clone = folder_path.clone();
        let has_files = tauri::async_runtime::spawn_blocking(move || {
            Path::new(&f_clone).is_dir() && folder_contains_files(&f_clone)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
        if has_files {
            handle.update_progress("scanning", 0, 1, sys_name);
            let _ = scan_system_inner(app.clone(), &state, *sys_id, &cancel_flag).await;
        }
    }

    let db_final = db_pool.clone();
    let final_res = tauri::async_runtime::spawn_blocking(move || {
        let mut final_systems = db_final.read(|db| db.get_systems())?;
        populate_folder_status(&mut final_systems);
        Ok(final_systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    match &final_res {
        Ok(_) => handle.complete(format!("{} linked", linked_to_scan.len()), None),
        Err(e) => handle.fail(e),
    }
    final_res
}
