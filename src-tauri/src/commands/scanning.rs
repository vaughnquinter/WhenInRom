use crate::app_state::AppState;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{DiscoverResult, ParsedDat, ScanProgress, SystemSummary};
use crate::portable::{format_stored_dat_path, now_epoch_string, resolve_dat_path};
use crate::services::catalog::{match_folder_to_catalog, CatalogEntry};
use crate::services::dat_downloader::ensure_dat_downloaded;
use crate::services::dat_parser::parse_dat_file;
use crate::services::folder_discovery::{
    collect_candidate_rom_dirs, folder_contains_files, populate_folder_status,
    populate_single_folder_status, reconcile_alias_folders_unlocked,
};
use crate::services::scanner::{run_scan, ScanRequest};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub async fn scan_system_inner(
    app: AppHandle,
    state: &AppState,
    system_id: i64,
    cancel_flag: &Arc<AtomicBool>,
) -> AppResult<SystemSummary> {
    let db_arc = Arc::clone(&state.db);
    let dats_dir = state.paths.dats_dir.clone();

    let (system, mut dat_roms, settings, scan_cache) =
        tauri::async_runtime::spawn_blocking(move || {
            let db = lock_mutex(&db_arc)?;
            let system = db.get_system(system_id)?;
            let dat_roms = db.get_system_roms_raw(system_id)?;
            let settings = db.get_settings()?;
            let scan_cache = db.load_scan_cache().unwrap_or_default();
            Ok::<_, AppError>((system, dat_roms, settings, scan_cache))
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let resolved_dat_path = resolve_dat_path(&dats_dir, &system.dat_path);
    if !dat_roms.is_empty()
        && dat_roms.iter().all(|r| r.serial.is_none())
        && resolved_dat_path.exists()
    {
        let db_arc = Arc::clone(&state.db);
        if let Ok(Ok(parsed)) =
            tauri::async_runtime::spawn_blocking(move || parse_dat_file(&resolved_dat_path)).await
        {
            if parsed.entries.iter().any(|e| e.serial.is_some()) {
                if let Ok(Ok(refreshed)) = tauri::async_runtime::spawn_blocking(move || {
                    let mut db = lock_mutex(&db_arc)?;
                    db.backfill_serials(system_id, &parsed.entries)?;
                    db.get_system_roms_raw(system_id)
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

    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut summary = {
            let mut db = lock_mutex(&db_arc)?;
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
            summary
        };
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
    let guard = state.ops.begin_scan()?;
    let cancel_flag = guard.cancel_flag();
    scan_system_inner(app, &state, system_id, &cancel_flag).await
}

#[tauri::command]
pub async fn scan_all_systems(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<SystemSummary>> {
    let guard = state.ops.begin_scan()?;
    let cancel_flag = guard.cancel_flag();

    let db_arc = Arc::clone(&state.db);
    let systems = tauri::async_runtime::spawn_blocking(move || {
        reconcile_alias_folders_unlocked(&db_arc);
        let db = lock_mutex(&db_arc)?;
        db.get_systems()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let mut scan_errors: Vec<String> = Vec::new();
    for sys in systems {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("Scan cancelled by user.".to_string()));
        }
        if sys.rom_folder.is_some() {
            if let Err(e) = scan_system_inner(app.clone(), &state, sys.id, &cancel_flag).await {
                if matches!(e, AppError::Cancelled(_)) || cancel_flag.load(Ordering::Relaxed) {
                    return Err(AppError::Cancelled("Scan cancelled by user.".to_string()));
                }
                scan_errors.push(format!("{}: {}", sys.name, e));
            }
        }
    }

    if !scan_errors.is_empty() {
        return Err(AppError::ExternalTool(format!(
            "Some systems failed to scan: {}",
            scan_errors.into_iter().take(3).collect::<Vec<_>>().join("; ")
        )));
    }

    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut final_systems = {
            let db = lock_mutex(&db_arc)?;
            db.get_systems()?
        };
        populate_folder_status(&mut final_systems);
        Ok(final_systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub fn cancel_active_operation(state: State<'_, AppState>) {
    state.ops.cancel_all();
}

#[tauri::command]
pub async fn discover_main_rom_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
    auto_download_dats: bool,
) -> AppResult<DiscoverResult> {
    let db_arc = Arc::clone(&state.db);
    let dats_dir = state.paths.dats_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&folder_path);
        if !root.exists() || !root.is_dir() {
            return Err(AppError::NotFound(format!(
                "Folder does not exist: {}",
                folder_path
            )));
        }

        {
            let mut db = lock_mutex(&db_arc)?;
            let mut settings = db.get_settings()?;
            settings.main_rom_folder = folder_path.clone();
            db.save_settings(&settings)?;
        }

        let subdirs = collect_candidate_rom_dirs(&root);

        let mut matched_entries: Vec<(PathBuf, Option<&'static CatalogEntry>, Option<i64>)> =
            Vec::new();
        let mut unmatched_folders: Vec<String> = Vec::new();
        let mut cat_index_map: HashMap<&'static str, usize> = HashMap::new();

        {
            let db = lock_mutex(&db_arc)?;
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
        }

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
        let mut matched_count = 0;

        {
            let mut db = lock_mutex(&db_arc)?;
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
        }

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
