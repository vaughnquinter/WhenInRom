use crate::app_state::AppState;
use crate::commands::scanning::scan_system_inner;
use crate::error::{AppError, AppResult};
use crate::models::{
    FolderDiscoveryPreview, FolderPreviewMatch, OnboardingInfo, OnboardingSetupRequest, ParsedDat,
    ParsedGame, ParsedRomEntry, ScanProgress, SystemSummary,
};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::{
    find_catalog_by_id, find_catalog_by_system_name, is_unofficial_dat, match_folder_to_catalog,
    CatalogEntry, DAT_CATALOG,
};
use crate::services::dat_downloader::{
    build_http_client, download_dats_batch_async, store_local_dat_copy, DatBatchTarget,
    DownloadOutcome,
};
use crate::services::dat_parser::{parse_dat_file, parse_dat_str};
use crate::services::file_ops::sanitize_filename;
use crate::services::folder_discovery::{
    collect_candidate_rom_dirs, collect_populated_system_ids, folder_contains_files,
    populate_folder_status, populate_single_folder_status, reconcile_alias_folders_unlocked,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

fn maybe_lazy_link_managed_system(
    db: &crate::db::Database,
    system_id: i64,
    system_name: &str,
    existing_folder: Option<&str>,
    library_mode: &str,
    main_rom_folder: &str,
) -> AppResult<()> {
    if library_mode != "managed" || main_rom_folder.trim().is_empty() {
        return Ok(());
    }
    if existing_folder.is_some_and(|f| !f.trim().is_empty()) {
        return Ok(());
    }
    let target = Path::new(main_rom_folder).join(sanitize_filename(system_name));
    db.set_system_folder(system_id, &target.display().to_string())
}

#[tauri::command]
pub async fn get_systems(state: State<'_, AppState>) -> AppResult<Vec<SystemSummary>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut systems = db.read(|guard| guard.get_systems())?;
        populate_folder_status(&mut systems);
        Ok(systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn import_dat_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<Vec<SystemSummary>> {
    let db_pool = state.db.clone();
    let dats_dir = state.paths.dats_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let mut parsed_list = Vec::with_capacity(paths.len());
        for p in paths {
            let src_path = PathBuf::from(&p);
            let parsed = parse_dat_file(&src_path)?;
            let stored_path = store_local_dat_copy(&dats_dir, &src_path)?;
            parsed_list.push((stored_path, parsed));
        }

        let mut imported = db_pool.write(|db| {
            let settings = db.get_settings()?;
            let mut list = Vec::with_capacity(parsed_list.len());
            for (stored_path, parsed) in parsed_list {
                let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    db.replace_system_dat(existing_id, &stored_path, &parsed)?;
                    existing_id
                } else {
                    db.insert_system(&stored_path, &parsed)?
                };
                let sys = db.get_system(id)?;
                maybe_lazy_link_managed_system(
                    db,
                    id,
                    &sys.name,
                    sys.rom_folder.as_deref(),
                    &settings.library_mode,
                    &settings.main_rom_folder,
                )?;
                list.push(db.get_system(id)?);
            }
            Ok(list)
        })?;
        populate_folder_status(&mut imported);
        Ok(imported)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn import_dat_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Vec<SystemSummary>> {
    let pack_path = PathBuf::from(&path);
    if !pack_path.exists() {
        return Err(AppError::NotFound(format!("Path does not exist: {}", path)));
    }

    let dats_dir = state.paths.dats_dir.clone();
    let db_pool = state.db.clone();

    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Read;
        let mut results: Vec<(String, ParsedDat)> = Vec::new();
        let _ = std::fs::create_dir_all(&dats_dir);

        if pack_path.is_dir() {
            let dat_files: Vec<PathBuf> = walkdir::WalkDir::new(&pack_path)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .map(|e| e.into_path())
                .filter(|p| {
                    p.extension()
                        .and_then(|s| s.to_str())
                        .map(|e| e.eq_ignore_ascii_case("dat") || e.eq_ignore_ascii_case("xml"))
                        .unwrap_or(false)
                })
                .collect();

            let total = dat_files.len();
            for (idx, file_path) in dat_files.into_iter().enumerate() {
                let fname = file_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown.dat")
                    .to_string();
                if is_unofficial_dat(&fname, &fname) {
                    continue;
                }
                let _ = app.emit(
                    "scan-progress",
                    ScanProgress {
                        system_id: 0,
                        system_name: "Importing DAT Pack".to_string(),
                        phase: "parsing DAT".to_string(),
                        current: idx + 1,
                        total,
                        current_file: fname.clone(),
                    },
                );
                if let Ok(parsed) = parse_dat_file(&file_path) {
                    if !parsed.games.is_empty() && !is_unofficial_dat(&parsed.name, &fname) {
                        let dest = dats_dir.join(&fname);
                        let stored = if std::fs::copy(&file_path, &dest).is_ok() {
                            format_stored_dat_path(&dats_dir, &dest)
                        } else {
                            file_path.display().to_string()
                        };
                        results.push((stored, parsed));
                    }
                }
            }
        } else {
            let file = std::fs::File::open(&pack_path)?;
            let mut archive = zip::ZipArchive::new(file)?;
            let total = archive.len();
            for i in 0..total {
                let Ok(mut entry) = archive.by_index(i) else {
                    continue;
                };
                if entry.is_dir() {
                    continue;
                }
                let entry_name = entry.name().to_string();
                let is_dat = Path::new(&entry_name)
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|e| e.eq_ignore_ascii_case("dat") || e.eq_ignore_ascii_case("xml"))
                    .unwrap_or(false);
                if !is_dat {
                    continue;
                }
                let fname = Path::new(&entry_name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown.dat")
                    .to_string();
                if is_unofficial_dat(&entry_name, &fname) {
                    continue;
                }
                let _ = app.emit(
                    "scan-progress",
                    ScanProgress {
                        system_id: 0,
                        system_name: "Importing DAT Pack".to_string(),
                        phase: "parsing DAT".to_string(),
                        current: i + 1,
                        total,
                        current_file: fname.clone(),
                    },
                );
                let mut content = String::new();
                if entry.read_to_string(&mut content).is_ok() {
                    let fallback = Path::new(&fname)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown System");
                    if let Ok(parsed) = parse_dat_str(&content, fallback) {
                        if !parsed.games.is_empty() && !is_unofficial_dat(&parsed.name, &fname) {
                            let dest = dats_dir.join(&fname);
                            let stored = if std::fs::write(&dest, content.as_bytes()).is_ok() {
                                format_stored_dat_path(&dats_dir, &dest)
                            } else {
                                format!("{} :: {}", pack_path.display(), entry_name)
                            };
                            results.push((stored, parsed));
                        }
                    }
                }
            }
        }

        let mut imported = db_pool.write(|db| {
            let settings = db.get_settings()?;
            let mut list = Vec::with_capacity(results.len());
            for (stored_path, parsed) in results {
                let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    db.replace_system_dat(existing_id, &stored_path, &parsed)?;
                    existing_id
                } else {
                    db.insert_system(&stored_path, &parsed)?
                };
                let sys = db.get_system(id)?;
                maybe_lazy_link_managed_system(
                    db,
                    id,
                    &sys.name,
                    sys.rom_folder.as_deref(),
                    &settings.library_mode,
                    &settings.main_rom_folder,
                )?;
                list.push(db.get_system(id)?);
            }
            Ok(list)
        })?;
        populate_folder_status(&mut imported);
        Ok(imported)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn load_sample_dat(state: State<'_, AppState>) -> AppResult<SystemSummary> {
    let db_pool = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let make_game = |name: &str, rom_name: &str, region: &str, size: i64, crc: &str| {
            ParsedGame {
                name: name.to_string(),
                description: name.to_string(),
                clone_of: None,
                rom_of: None,
                category: "Games".to_string(),
                region: region.to_string(),
                languages: crate::services::dat_parser::extract_languages(name),
                revision_score: crate::services::dat_parser::extract_revision_score(name),
                disc_number: crate::services::dat_parser::extract_disc_number(name),
                roms: vec![ParsedRomEntry {
                    game_name: name.to_string(),
                    rom_name: rom_name.to_string(),
                    region: region.to_string(),
                    size: Some(size),
                    crc: Some(crc.to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                }],
            }
        };
        let sample = ParsedDat {
            name: "Nintendo - Super Nintendo Entertainment System (Sample)".to_string(),
            description: "Sample No-Intro SNES set to preview WhenInRom".to_string(),
            version: "2026-11-17".to_string(),
            games: vec![
                make_game("Chrono Trigger (USA)", "Chrono Trigger (USA).sfc", "USA", 4194304, "2d206bf7"),
                make_game("Super Metroid (Japan, USA) (En,Ja)", "Super Metroid (Japan, USA) (En,Ja).sfc", "Japan, USA", 3145728, "d63ed5f8"),
                make_game("Legend of Zelda, The - A Link to the Past (USA)", "Legend of Zelda, The - A Link to the Past (USA).sfc", "USA", 1048576, "777aac2f"),
                make_game("EarthBound (USA)", "EarthBound (USA).sfc", "USA", 3145728, "dc9bb451"),
                make_game("Terranigma (Europe)", "Terranigma (Europe).sfc", "Europe", 4194304, "271732ee"),
            ],
        };
        let mut summary = db_pool.write(|db| {
            let id = if let Some(existing_id) = db.find_system_id_by_name(&sample.name) {
                existing_id
            } else {
                db.insert_system("built-in://sample-snes.dat", &sample)?
            };
            db.get_system(id)
        })?;
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn set_system_folder(
    state: State<'_, AppState>,
    system_id: i64,
    folder_path: String,
) -> AppResult<SystemSummary> {
    let db_pool = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut summary = db_pool.write(|db| {
            db.set_system_folder(system_id, &folder_path)?;
            db.get_system(system_id)
        })?;
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn delete_system(state: State<'_, AppState>, system_id: i64) -> AppResult<()> {
    let db_pool = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db_pool.write(|db| db.delete_system(system_id)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn refresh_system_dat(
    app: AppHandle,
    state: State<'_, AppState>,
    system_id: i64,
    local_dat_path: Option<String>,
) -> AppResult<SystemSummary> {
    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DatRefresh,
        "DAT / Setup Operation",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();

    let system = {
        let db_pool = state.db.clone();
        let mut sys = tauri::async_runtime::spawn_blocking(move || db_pool.read(|db| db.get_system(system_id)))
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
        populate_single_folder_status(&mut sys);
        sys
    };

    let dats_dir = state.paths.dats_dir.clone();
    let app_clone = app.clone();
    let sys_name = system.name.clone();

    let (dat_path_str, parsed, new_etag, not_modified) = match local_dat_path {
        Some(p) => {
            let dats_dir = state.paths.dats_dir.clone();
            let (stored, parsed) = tauri::async_runtime::spawn_blocking(move || {
                let src_path = PathBuf::from(&p);
                let parsed = parse_dat_file(&src_path)?;
                let stored = store_local_dat_copy(&dats_dir, &src_path)?;
                Ok::<_, AppError>((stored, parsed))
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
            (stored, Some(parsed), None, false)
        }
        None => {
            let entry = find_catalog_by_system_name(&sys_name).ok_or_else(|| {
                AppError::NotFound(format!(
                    "System \"{}\" is not in the built-in catalog. Use Replace DAT to load a local .dat/.xml file.",
                    sys_name
                ))
            })?;
            let db_etag = state.db.clone();
            let prev_etag = tauri::async_runtime::spawn_blocking(move || {
                db_etag.read(|db| Ok(db.get_system_dat_etag(system_id)))
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;

            let _ = app_clone.emit(
                "scan-progress",
                ScanProgress {
                    system_id,
                    system_name: entry.system_name.to_string(),
                    phase: "refreshing DAT".to_string(),
                    current: 1,
                    total: 1,
                    current_file: entry.file_name.to_string(),
                },
            );
            handle.update_progress("checking upstream DAT", 0, 1, entry.file_name);

            let client = crate::services::dat_downloader::build_http_client()?;
            let outcome = crate::services::dat_downloader::download_dat_async(
                &client,
                &dats_dir,
                entry,
                true,
                prev_etag.as_deref(),
                &cancel_flag,
                |_, _| {},
            )
            .await?;

            match outcome {
                crate::services::dat_downloader::DownloadOutcome::NotModified => {
                    (String::new(), None, prev_etag, true)
                }
                crate::services::dat_downloader::DownloadOutcome::Updated { path, etag } => {
                    let dats_dir_parse = dats_dir.clone();
                    let (stored, parsed) = tauri::async_runtime::spawn_blocking(move || {
                        let parsed = parse_dat_file(&path)?;
                        let stored = format_stored_dat_path(&dats_dir_parse, &path);
                        Ok::<_, AppError>((stored, parsed))
                    })
                    .await
                    .map_err(|e| AppError::Internal(e.to_string()))??;
                    (stored, Some(parsed), etag, false)
                }
            }
        }
    };

    let checked_at = crate::portable::now_epoch_string();
    if not_modified {
        let db_pool = state.db.clone();
        let etag_keep = new_etag.clone();
        let mut summary = tauri::async_runtime::spawn_blocking(move || {
            db_pool.write(|db| {
                db.update_system_dat_etag(system_id, etag_keep.as_deref(), &checked_at)?;
                db.get_system(system_id)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
        populate_single_folder_status(&mut summary);
        handle.complete("up to date (304)", None);
        return Ok(summary);
    }

    if let Some(parsed) = parsed {
        let db_pool = state.db.clone();
        tauri::async_runtime::spawn_blocking(move || {
            db_pool.write(|db| {
                db.replace_system_dat(system_id, &dat_path_str, &parsed)?;
                db.update_system_dat_etag(system_id, new_etag.as_deref(), &checked_at)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    }

    if let Some(ref folder) = system.rom_folder {
        if Path::new(folder).exists() {
            let res = scan_system_inner(app, &state, system_id, &cancel_flag).await;
            match &res {
                Ok(_) => handle.complete("done", None),
                Err(e) => handle.fail(e),
            }
            return res;
        }
    }

    let db_pool = state.db.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut summary = db_pool.read(|db| db.get_system(system_id))?;
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    handle.complete("done", None);
    res
}

#[tauri::command]
pub async fn refresh_all_dats(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<SystemSummary>> {
    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DatRefresh,
        "DAT / Setup Operation",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();

    let db_pool = state.db.clone();
    let systems = tauri::async_runtime::spawn_blocking(move || {
        let raw_systems = db_pool.read(|db| db.get_systems())?;
        let populated_ids = collect_populated_system_ids(&raw_systems);
        db_pool.write(|db| {
            let _ = db.deduplicate_systems(&populated_ids)?;
            Ok(())
        })?;
        reconcile_alias_folders_unlocked(&db_pool);
        let mut refreshed = db_pool.read(|db| db.get_systems())?;
        populate_folder_status(&mut refreshed);
        Ok::<_, AppError>(refreshed)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let db_targets = state.db.clone();
    let targets: Vec<crate::services::dat_downloader::DatBatchTarget> =
        tauri::async_runtime::spawn_blocking(move || {
            let rows = db_targets.read(|db| db.list_catalog_systems_for_dat_check())?;
            Ok::<_, AppError>(
                rows.into_iter()
                    .filter_map(|(sys_id, name, _cat_id, etag, _checked)| {
                        find_catalog_by_system_name(&name).map(|entry| {
                            crate::services::dat_downloader::DatBatchTarget {
                                system_id: sys_id,
                                entry,
                                previous_etag: etag,
                            }
                        })
                    })
                    .collect(),
            )
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let dats_dir = state.paths.dats_dir.clone();
    let app_clone = app.clone();
    let handle_prog = handle.clone();
    let client = crate::services::dat_downloader::build_http_client()?;
    let batch_results = crate::services::dat_downloader::download_dats_batch_async(
        &client,
        &dats_dir,
        targets,
        true,
        Arc::clone(&cancel_flag),
        move |current, total, sys_name, file_name| {
            handle_prog.update_progress("refreshing DAT", current, total, file_name);
            let _ = app_clone.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: sys_name.to_string(),
                    phase: "refreshing DAT".to_string(),
                    current,
                    total,
                    current_file: file_name.to_string(),
                },
            );
        },
    )
    .await;

    if cancel_flag.load(Ordering::Relaxed) {
        let err = AppError::Cancelled("DAT refresh cancelled by user.".to_string());
        handle.fail(&err);
        return Err(err);
    }

    let checked_at = crate::portable::now_epoch_string();
    let mut updated_system_ids: HashSet<i64> = HashSet::new();
    let mut parsed_updates: Vec<(i64, PathBuf, Option<String>, ParsedDat)> = Vec::new();
    let mut unchanged_ids: Vec<i64> = Vec::new();
    let mut download_errors: Vec<String> = Vec::new();

    for item in batch_results {
        match item.result {
            Ok(crate::services::dat_downloader::DownloadOutcome::NotModified) => {
                unchanged_ids.push(item.system_id);
            }
            Ok(crate::services::dat_downloader::DownloadOutcome::Updated { path, etag }) => {
                let p_clone = path.clone();
                match tauri::async_runtime::spawn_blocking(move || parse_dat_file(&p_clone)).await {
                    Ok(Ok(parsed)) => {
                        updated_system_ids.insert(item.system_id);
                        parsed_updates.push((item.system_id, path, etag, parsed));
                    }
                    Ok(Err(e)) => download_errors.push(format!("{}: {}", item.entry.system_name, e)),
                    Err(e) => download_errors.push(format!("{}: {}", item.entry.system_name, e)),
                }
            }
            Err(AppError::Cancelled(_)) => {}
            Err(e) => download_errors.push(format!("{}: {}", item.entry.system_name, e)),
        }
    }

    {
        let db_pool = state.db.clone();
        let dats_dir = state.paths.dats_dir.clone();
        let checked_at_db = checked_at.clone();
        tauri::async_runtime::spawn_blocking(move || {
            db_pool.write(|db| {
                for sys_id in unchanged_ids {
                    let existing_etag = db.get_system_dat_etag(sys_id);
                    db.update_system_dat_etag(sys_id, existing_etag.as_deref(), &checked_at_db)?;
                }
                for (sys_id, dat_path, etag, parsed) in parsed_updates {
                    let stored = format_stored_dat_path(&dats_dir, &dat_path);
                    db.replace_system_dat(sys_id, &stored, &parsed)?;
                    db.update_system_dat_etag(sys_id, etag.as_deref(), &checked_at_db)?;
                }
                db.set_setting_value("dat_last_auto_check", &checked_at_db)?;
                Ok(())
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    }

    let mut scan_errors: Vec<String> = Vec::new();
    for sys in &systems {
        if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
            let err = AppError::Cancelled("Scan cancelled by user.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        if updated_system_ids.contains(&sys.id) && sys.rom_folder.is_some() && sys.folder_has_files
        {
            if let Err(e) = scan_system_inner(app.clone(), &state, sys.id, &cancel_flag).await {
                if matches!(e, AppError::Cancelled(_))
                    || cancel_flag.load(std::sync::atomic::Ordering::Relaxed)
                {
                    let err = AppError::Cancelled("Scan cancelled by user.".to_string());
                    handle.fail(&err);
                    return Err(err);
                }
                scan_errors.push(format!("{}: {}", sys.name, e));
            }
        }
    }

    let mut all_errors = download_errors;
    all_errors.extend(scan_errors);
    if !all_errors.is_empty() && updated_system_ids.is_empty() {
        let err = AppError::ExternalTool(format!(
            "Failed to refresh DATs: {}",
            all_errors.into_iter().take(3).collect::<Vec<_>>().join("; ")
        ));
        handle.fail(&err);
        return Err(err);
    }

    handle.complete(
        format!("{} updated", updated_system_ids.len()),
        None,
    );

    let db_pool = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut final_systems = db_pool.read(|db| db.get_systems())?;
        populate_folder_status(&mut final_systems);
        Ok(final_systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn check_dat_updates(
    state: State<'_, AppState>,
    force: Option<bool>,
) -> AppResult<crate::services::dat_downloader::DatUpdateCheckResult> {
    let _ = force;
    let db_targets = state.db.clone();
    let targets: Vec<crate::services::dat_downloader::DatBatchTarget> =
        tauri::async_runtime::spawn_blocking(move || {
            let rows = db_targets.read(|db| db.list_catalog_systems_for_dat_check())?;
            Ok::<_, AppError>(
                rows.into_iter()
                    .filter_map(|(sys_id, name, _cat_id, etag, _checked)| {
                        find_catalog_by_system_name(&name).map(|entry| {
                            crate::services::dat_downloader::DatBatchTarget {
                                system_id: sys_id,
                                entry,
                                previous_etag: etag,
                            }
                        })
                    })
                    .collect(),
            )
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let client = crate::services::dat_downloader::build_http_client()?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let result =
        crate::services::dat_downloader::check_dat_updates_async(&client, targets, &cancel).await;

    let db_save = state.db.clone();
    let checked_at = result.checked_at.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        db_save.write(|db| db.set_setting_value("dat_last_auto_check", &checked_at))
    })
    .await;

    Ok(result)
}

#[tauri::command]
pub async fn get_onboarding_info(state: State<'_, AppState>) -> AppResult<OnboardingInfo> {
    let db_pool = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    let portable_roms_path = state.paths.roms_dir.display().to_string();
    let is_portable_mode = state.paths.is_portable_mode();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = db_pool.read(|db| db.get_settings())?;
        let statuses = crate::services::tool_manager::get_tool_statuses(&tools_dir, &settings);
        let seven_zip_found = statuses
            .iter()
            .any(|t| t.id == "seven_zip" && t.installed);
        let chdman_found = statuses.iter().any(|t| t.id == "chdman" && t.installed);

        Ok(OnboardingInfo {
            portable_roms_path,
            is_portable_mode,
            seven_zip_found,
            chdman_found,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn preview_rom_folder(folder_path: String) -> AppResult<FolderDiscoveryPreview> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&folder_path);
        if !root.exists() || !root.is_dir() {
            return Err(AppError::NotFound(format!(
                "Selected folder does not exist: {}",
                folder_path
            )));
        }

        let subdirs = collect_candidate_rom_dirs(&root);
        let mut matched: Vec<FolderPreviewMatch> = Vec::new();
        let mut unmatched: Vec<FolderPreviewMatch> = Vec::new();
        let mut matched_by_id: HashMap<&'static str, usize> = HashMap::new();

        for (dir_name, dir_path) in subdirs {
            let path_str = dir_path.display().to_string();
            let has_files = folder_contains_files(&path_str);
            if let Some(cat) = match_folder_to_catalog(&dir_name) {
                let item = FolderPreviewMatch {
                    folder_name: dir_name,
                    folder_path: path_str,
                    catalog_id: Some(cat.id.to_string()),
                    system_name: Some(cat.system_name.to_string()),
                    has_files,
                };
                if let Some(&prev_idx) = matched_by_id.get(cat.id) {
                    if !matched[prev_idx].has_files && item.has_files {
                        matched[prev_idx] = item;
                    }
                } else {
                    let idx = matched.len();
                    matched_by_id.insert(cat.id, idx);
                    matched.push(item);
                }
            } else {
                unmatched.push(FolderPreviewMatch {
                    folder_name: dir_name,
                    folder_path: path_str,
                    catalog_id: None,
                    system_name: None,
                    has_files,
                });
            }
        }

        Ok(FolderDiscoveryPreview {
            main_folder: folder_path,
            matched,
            unmatched,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn run_onboarding_setup(
    app: AppHandle,
    state: State<'_, AppState>,
    request: OnboardingSetupRequest,
) -> AppResult<Vec<SystemSummary>> {
    let mode = request.mode.trim();
    if !matches!(mode, "managed" | "external") {
        return Err(AppError::InvalidInput(format!(
            "Unsupported onboarding mode: {}",
            request.mode
        )));
    }
    let trimmed_library_folder = request
        .library_folder
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if mode == "external" && trimmed_library_folder.is_none() {
        return Err(AppError::InvalidInput(
            "ROMs folder is required for tracking an existing collection.".to_string(),
        ));
    }

    let handle = state.jobs.begin_job(
        crate::services::jobs::JobKind::DatRefresh,
        "Setting up collection",
        true,
    )?;
    let cancel_flag = handle.cancel_flag();

    let dats_dir = state.paths.dats_dir.clone();
    let db_pool = state.db.clone();

    let mut folder_by_catalog: HashMap<&'static str, String> = HashMap::new();
    for mapping in &request.folder_mappings {
        if let Some(cat) = find_catalog_by_id(&mapping.catalog_id) {
            folder_by_catalog
                .entry(cat.id)
                .or_insert_with(|| mapping.folder_path.clone());
        }
    }

    let entries: Vec<&'static CatalogEntry> = if mode == "managed" {
        crate::services::catalog::core_catalog_entries().collect()
    } else {
        DAT_CATALOG
            .iter()
            .filter(|e| folder_by_catalog.contains_key(e.id))
            .collect()
    };

    if entries.is_empty() {
        let err = AppError::InvalidInput("Map at least one console folder to continue.".to_string());
        handle.fail(&err);
        return Err(err);
    }

    let vault_root: PathBuf = if mode == "managed" {
        trimmed_library_folder
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| state.paths.roms_dir.clone())
    } else {
        PathBuf::from(trimmed_library_folder.clone().unwrap_or_default())
    };
    let target_main_folder = vault_root.display().to_string();

    let settings_res = {
        let db_save = db_pool.clone();
        let main_folder_val = target_main_folder.clone();
        let mode_val = mode.to_string();
        let one_g1r = request.one_g1r_enabled;
        let filter_imports = one_g1r && request.one_g1r_filter_imports;
        let region_order = request.one_g1r_region_order.clone();
        let create_vault = mode == "managed";
        let vault_create = vault_root.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if create_vault {
                std::fs::create_dir_all(&vault_create)?;
            }
            db_save.write(|db| {
                let mut settings = db.get_settings()?;
                settings.library_mode = mode_val;
                settings.main_rom_folder = main_folder_val;
                settings.one_g1r_enabled = one_g1r;
                settings.one_g1r_filter_imports = filter_imports;
                if !region_order.trim().is_empty() {
                    settings.one_g1r_region_order = region_order;
                }
                settings.hide_empty_consoles = false;
                db.save_settings(&settings)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
    };
    if let Err(e) = settings_res.and_then(|r| r) {
        handle.fail(&e);
        return Err(e);
    }

    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    let targets: Vec<DatBatchTarget> = entries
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
        let err = AppError::Cancelled("Setup cancelled by user.".to_string());
        handle.fail(&err);
        return Err(err);
    }

    let mut downloaded: Vec<(&'static CatalogEntry, PathBuf, Option<String>, ParsedDat)> =
        Vec::new();
    let mut failed_systems: Vec<String> = Vec::new();
    for item in batch {
        match item.result {
            Ok(DownloadOutcome::Updated { path, etag }) => {
                let p_clone = path.clone();
                match tauri::async_runtime::spawn_blocking(move || parse_dat_file(&p_clone)).await {
                    Ok(Ok(parsed)) => downloaded.push((item.entry, path, etag, parsed)),
                    Ok(Err(e)) => {
                        tracing::warn!(system = item.entry.system_name, error = %e, "Skipping DAT during setup");
                        failed_systems.push(format!("{}: {}", item.entry.system_name, e));
                    }
                    Err(e) => failed_systems.push(format!("{}: {}", item.entry.system_name, e)),
                }
            }
            Ok(DownloadOutcome::NotModified) => {}
            Err(AppError::Cancelled(msg)) => {
                let err = AppError::Cancelled(msg);
                handle.fail(&err);
                return Err(err);
            }
            Err(e) => {
                tracing::warn!(system = item.entry.system_name, error = %e, "Skipping DAT during setup");
                failed_systems.push(format!("{}: {}", item.entry.system_name, e));
            }
        }
    }

    if downloaded.is_empty() && !failed_systems.is_empty() {
        let err = AppError::ExternalTool(format!(
            "Failed to load any DATs during setup. First error: {}",
            failed_systems[0]
        ));
        handle.fail(&err);
        return Err(err);
    }

    let mode_owned = mode.to_string();
    let vault_insert = vault_root.clone();
    let checked_at = crate::portable::now_epoch_string();
    let setup_res = {
        let db_ins = db_pool.clone();
        let dats_dir_ins = dats_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            db_ins.write(|db| {
                let mut out: Vec<(i64, String, Option<String>)> =
                    Vec::with_capacity(downloaded.len());
                for (entry, dat_path, etag, parsed) in downloaded {
                    let sys_id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name)
                    {
                        existing_id
                    } else {
                        let stored = format_stored_dat_path(&dats_dir_ins, &dat_path);
                        db.insert_system(&stored, &parsed)?
                    };
                    let _ = db.update_system_dat_etag(sys_id, etag.as_deref(), &checked_at);

                    let linked_folder = if mode_owned == "managed" {
                        // Lazy folder creation: link the expected subfolder without creating empty dirs on disk
                        let sys_dir = vault_insert.join(sanitize_filename(entry.system_name));
                        let path_str = sys_dir.display().to_string();
                        db.set_system_folder(sys_id, &path_str)?;
                        Some(path_str)
                    } else if let Some(mapped) = folder_by_catalog.get(entry.id) {
                        db.set_system_folder(sys_id, mapped)?;
                        Some(mapped.clone())
                    } else {
                        None
                    };

                    out.push((sys_id, entry.system_name.to_string(), linked_folder));
                }
                Ok(out)
            })
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
    };
    let setup_systems = match setup_res.and_then(|r| r) {
        Ok(s) => s,
        Err(e) => {
            handle.fail(&e);
            return Err(e);
        }
    };

    for (sys_id, sys_name, folder_opt) in &setup_systems {
        if cancel_flag.load(Ordering::Relaxed) {
            let err = AppError::Cancelled("Setup cancelled by user.".to_string());
            handle.fail(&err);
            return Err(err);
        }
        if let Some(folder) = folder_opt {
            let folder_clone = folder.clone();
            let has_files = tauri::async_runtime::spawn_blocking(move || {
                Path::new(&folder_clone).is_dir() && folder_contains_files(&folder_clone)
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
            if has_files {
                handle.update_progress("scanning", 0, 1, sys_name);
                if let Err(e) = scan_system_inner(app.clone(), &state, *sys_id, &cancel_flag).await {
                    if matches!(e, AppError::Cancelled(_)) || cancel_flag.load(Ordering::Relaxed) {
                        let err = AppError::Cancelled("Setup cancelled by user.".to_string());
                        handle.fail(&err);
                        return Err(err);
                    }
                    tracing::warn!(system = %sys_name, error = %e, "Skipping scan error during setup");
                }
            }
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
        Ok(list) => handle.complete(format!("{} ready", list.len()), None),
        Err(e) => handle.fail(e),
    }
    final_res
}
