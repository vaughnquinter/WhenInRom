use crate::app_state::AppState;
use crate::commands::scanning::scan_system_inner;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{ParsedDat, ParsedRomEntry, ScanProgress, SystemSummary};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::{find_catalog_by_system_name, CatalogEntry};
use crate::services::dat_downloader::{ensure_dat_downloaded, store_local_dat_copy};
use crate::services::dat_parser::{parse_dat_file, parse_dat_str};
use crate::services::folder_discovery::{
    collect_populated_system_ids, populate_folder_status, populate_single_folder_status,
    reconcile_alias_folders_unlocked,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn get_systems(state: State<'_, AppState>) -> AppResult<Vec<SystemSummary>> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut systems = {
            let guard = lock_mutex(&db)?;
            guard.get_systems()?
        };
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
    let db_arc = Arc::clone(&state.db);
    let dats_dir = state.paths.dats_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let mut parsed_list = Vec::with_capacity(paths.len());
        for p in paths {
            let src_path = PathBuf::from(&p);
            let parsed = parse_dat_file(&src_path)?;
            let stored_path = store_local_dat_copy(&dats_dir, &src_path)?;
            parsed_list.push((stored_path, parsed));
        }

        let mut imported = {
            let mut db = lock_mutex(&db_arc)?;
            let mut list = Vec::with_capacity(parsed_list.len());
            for (stored_path, parsed) in parsed_list {
                let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    db.replace_system_dat(existing_id, &stored_path, &parsed)?;
                    existing_id
                } else {
                    db.insert_system(&stored_path, &parsed)?
                };
                list.push(db.get_system(id)?);
            }
            list
        };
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
    let db_arc = Arc::clone(&state.db);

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
                    if !parsed.entries.is_empty() {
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
                        if !parsed.entries.is_empty() {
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

        let mut imported = {
            let mut db = lock_mutex(&db_arc)?;
            let mut list = Vec::with_capacity(results.len());
            for (stored_path, parsed) in results {
                let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    db.replace_system_dat(existing_id, &stored_path, &parsed)?;
                    existing_id
                } else {
                    db.insert_system(&stored_path, &parsed)?
                };
                list.push(db.get_system(id)?);
            }
            list
        };
        populate_folder_status(&mut imported);
        Ok(imported)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn load_sample_dat(state: State<'_, AppState>) -> AppResult<SystemSummary> {
    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let sample = ParsedDat {
            name: "Nintendo - Super Nintendo Entertainment System (Sample)".to_string(),
            description: "Sample No-Intro SNES set to preview WhenInRom".to_string(),
            version: "2026-11-17".to_string(),
            entries: vec![
                ParsedRomEntry {
                    game_name: "Chrono Trigger (USA)".to_string(),
                    rom_name: "Chrono Trigger (USA).sfc".to_string(),
                    region: "USA".to_string(),
                    size: Some(4194304),
                    crc: Some("2d206bf7".to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                },
                ParsedRomEntry {
                    game_name: "Super Metroid (Japan, USA) (En,Ja)".to_string(),
                    rom_name: "Super Metroid (Japan, USA) (En,Ja).sfc".to_string(),
                    region: "Japan, USA".to_string(),
                    size: Some(3145728),
                    crc: Some("d63ed5f8".to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                },
                ParsedRomEntry {
                    game_name: "Legend of Zelda, The - A Link to the Past (USA)".to_string(),
                    rom_name: "Legend of Zelda, The - A Link to the Past (USA).sfc".to_string(),
                    region: "USA".to_string(),
                    size: Some(1048576),
                    crc: Some("777aac2f".to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                },
                ParsedRomEntry {
                    game_name: "EarthBound (USA)".to_string(),
                    rom_name: "EarthBound (USA).sfc".to_string(),
                    region: "USA".to_string(),
                    size: Some(3145728),
                    crc: Some("dc9bb451".to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                },
                ParsedRomEntry {
                    game_name: "Terranigma (Europe)".to_string(),
                    rom_name: "Terranigma (Europe).sfc".to_string(),
                    region: "Europe".to_string(),
                    size: Some(4194304),
                    crc: Some("271732ee".to_string()),
                    md5: None,
                    sha1: None,
                    serial: None,
                },
            ],
        };
        let mut summary = {
            let mut db = lock_mutex(&db_arc)?;
            let id = db.insert_system("built-in://sample-snes.dat", &sample)?;
            db.get_system(id)?
        };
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
    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut summary = {
            let db = lock_mutex(&db_arc)?;
            db.set_system_folder(system_id, &folder_path)?;
            db.get_system(system_id)?
        };
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn delete_system(state: State<'_, AppState>, system_id: i64) -> AppResult<()> {
    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let db = lock_mutex(&db_arc)?;
        db.delete_system(system_id)
    })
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
    let guard = state.ops.begin_scan()?;
    let cancel_flag = guard.cancel_flag();

    let system = {
        let db_arc = Arc::clone(&state.db);
        let mut sys = tauri::async_runtime::spawn_blocking(move || {
            let db = lock_mutex(&db_arc)?;
            db.get_system(system_id)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
        populate_single_folder_status(&mut sys);
        sys
    };

    let dats_dir = state.paths.dats_dir.clone();
    let app_clone = app.clone();
    let sys_name = system.name.clone();

    let (dat_path_str, parsed) = tauri::async_runtime::spawn_blocking(move || match local_dat_path {
        Some(p) => {
            let src_path = PathBuf::from(&p);
            let parsed = parse_dat_file(&src_path)?;
            let stored = store_local_dat_copy(&dats_dir, &src_path)?;
            Ok::<_, AppError>((stored, parsed))
        }
        None => {
            let entry = find_catalog_by_system_name(&sys_name).ok_or_else(|| {
                AppError::NotFound(format!(
                    "System \"{}\" is not in the built-in catalog. Use Replace DAT to load a local .dat/.xml file.",
                    sys_name
                ))
            })?;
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
            let path = ensure_dat_downloaded(&dats_dir, entry, true)?;
            let parsed = parse_dat_file(&path)?;
            let stored = format_stored_dat_path(&dats_dir, &path);
            Ok((stored, parsed))
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    {
        let db_arc = Arc::clone(&state.db);
        tauri::async_runtime::spawn_blocking(move || {
            let mut db = lock_mutex(&db_arc)?;
            db.replace_system_dat(system_id, &dat_path_str, &parsed)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    }

    if let Some(ref folder) = system.rom_folder {
        if Path::new(folder).exists() {
            return scan_system_inner(app, &state, system_id, &cancel_flag).await;
        }
    }

    let db_arc = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut summary = {
            let db = lock_mutex(&db_arc)?;
            db.get_system(system_id)?
        };
        populate_single_folder_status(&mut summary);
        Ok(summary)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn refresh_all_dats(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<SystemSummary>> {
    let guard = state.ops.begin_scan()?;
    let cancel_flag = guard.cancel_flag();

    let db_arc = Arc::clone(&state.db);
    let systems = tauri::async_runtime::spawn_blocking(move || {
        let raw_systems = {
            let db = lock_mutex(&db_arc)?;
            db.get_systems()?
        };
        let populated_ids = collect_populated_system_ids(&raw_systems);
        {
            let mut db = lock_mutex(&db_arc)?;
            let _ = db.deduplicate_systems(&populated_ids)?;
        }
        reconcile_alias_folders_unlocked(&db_arc);
        let mut refreshed = {
            let db = lock_mutex(&db_arc)?;
            db.get_systems()?
        };
        populate_folder_status(&mut refreshed);
        Ok::<_, AppError>(refreshed)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let targets: Vec<(i64, &'static CatalogEntry)> = systems
        .iter()
        .filter_map(|s| find_catalog_by_system_name(&s.name).map(|c| (s.id, c)))
        .collect();

    let total = targets.len();
    let dats_dir = state.paths.dats_dir.clone();
    let app_clone = app.clone();
    let cancel_dl = Arc::clone(&cancel_flag);

    let downloaded = tauri::async_runtime::spawn_blocking(move || {
        let mut results: Vec<(i64, PathBuf, ParsedDat)> = Vec::new();
        for (idx, (sys_id, entry)) in targets.into_iter().enumerate() {
            if cancel_dl.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(AppError::Cancelled("DAT refresh cancelled by user.".to_string()));
            }
            let _ = app_clone.emit(
                "scan-progress",
                ScanProgress {
                    system_id: sys_id,
                    system_name: entry.system_name.to_string(),
                    phase: "refreshing DAT".to_string(),
                    current: idx + 1,
                    total,
                    current_file: entry.file_name.to_string(),
                },
            );
            let path = ensure_dat_downloaded(&dats_dir, entry, true)?;
            let parsed = parse_dat_file(&path)?;
            results.push((sys_id, path, parsed));
        }
        Ok::<_, AppError>(results)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    {
        let db_arc = Arc::clone(&state.db);
        let dats_dir = state.paths.dats_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut db = lock_mutex(&db_arc)?;
            for (sys_id, dat_path, parsed) in downloaded {
                let stored = format_stored_dat_path(&dats_dir, &dat_path);
                db.replace_system_dat(sys_id, &stored, &parsed)?;
            }
            Ok::<_, AppError>(())
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    }

    let mut scan_errors: Vec<String> = Vec::new();
    for sys in &systems {
        if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(AppError::Cancelled("Scan cancelled by user.".to_string()));
        }
        if sys.rom_folder.is_some() && sys.folder_has_files {
            if let Err(e) = scan_system_inner(app.clone(), &state, sys.id, &cancel_flag).await {
                if matches!(e, AppError::Cancelled(_))
                    || cancel_flag.load(std::sync::atomic::Ordering::Relaxed)
                {
                    return Err(AppError::Cancelled("Scan cancelled by user.".to_string()));
                }
                scan_errors.push(format!("{}: {}", sys.name, e));
            }
        }
    }

    if !scan_errors.is_empty() {
        return Err(AppError::ExternalTool(format!(
            "DATs refreshed, but some systems failed to scan: {}",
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
