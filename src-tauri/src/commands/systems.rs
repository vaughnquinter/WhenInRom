use crate::app_state::AppState;
use crate::commands::scanning::scan_system_inner;
use crate::error::{lock_mutex, AppError, AppResult};
use crate::models::{
    FolderDiscoveryPreview, FolderPreviewMatch, OnboardingInfo, OnboardingSetupRequest, ParsedDat,
    ParsedRomEntry, ScanProgress, SystemSummary,
};
use crate::portable::{format_stored_dat_path, resolve_tool_path};
use crate::services::catalog::{
    find_catalog_by_id, find_catalog_by_system_name, is_unofficial_dat, match_folder_to_catalog,
    CatalogEntry, DAT_CATALOG,
};
use crate::services::dat_downloader::{ensure_dat_downloaded, store_local_dat_copy};
use crate::services::dat_parser::{parse_dat_file, parse_dat_str};
use crate::services::file_ops::copy_verified::copy_verified_roms_for_system;
use crate::services::file_ops::sanitize_filename;
use crate::services::folder_discovery::{
    collect_candidate_rom_dirs, collect_populated_system_ids, folder_contains_files,
    populate_folder_status, populate_single_folder_status, reconcile_alias_folders_unlocked,
};
use crate::services::one_g1r::{select_1g1r_ids, OneG1RCandidate};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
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
                    if !parsed.entries.is_empty() && !is_unofficial_dat(&parsed.name, &fname) {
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
                        if !parsed.entries.is_empty() && !is_unofficial_dat(&parsed.name, &fname) {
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
            let id = if let Some(existing_id) = db.find_system_id_by_name(&sample.name) {
                existing_id
            } else {
                db.insert_system("built-in://sample-snes.dat", &sample)?
            };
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

#[tauri::command]
pub async fn get_onboarding_info(state: State<'_, AppState>) -> AppResult<OnboardingInfo> {
    let db_arc = Arc::clone(&state.db);
    let portable_roms_path = state.paths.roms_dir.display().to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = {
            let db = lock_mutex(&db_arc)?;
            db.get_settings()?
        };
        let seven_zip = resolve_tool_path(&settings.seven_zip_path, &["7z.exe", "7z/7z.exe"]);
        let seven_zip_found = (!seven_zip.is_empty() && Path::new(&seven_zip).exists())
            || Path::new(r"C:\Program Files\7-Zip\7z.exe").exists();

        let chdman = resolve_tool_path(&settings.chdman_path, &["chdman.exe", "chdman/chdman.exe"]);
        let chdman_found = !chdman.is_empty() && Path::new(&chdman).exists();

        Ok(OnboardingInfo {
            portable_roms_path,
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
    if !matches!(mode, "fresh" | "catalog_in_place" | "copy_verified") {
        return Err(AppError::InvalidInput(format!(
            "Unsupported onboarding mode: {}",
            request.mode
        )));
    }
    if mode != "fresh"
        && request
            .source_folder
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(AppError::InvalidInput(
            "Source ROMs folder is required for existing collections.".to_string(),
        ));
    }

    let guard = state.ops.begin_scan()?;
    let cancel_flag = guard.cancel_flag();

    let roms_dir = state.paths.roms_dir.clone();
    let dats_dir = state.paths.dats_dir.clone();
    let db_arc = Arc::clone(&state.db);

    let entries: Vec<&'static CatalogEntry> = DAT_CATALOG.iter().collect();
    let mut folder_by_catalog: HashMap<&'static str, String> = HashMap::new();

    for mapping in &request.folder_mappings {
        if let Some(cat) = find_catalog_by_id(&mapping.catalog_id) {
            folder_by_catalog
                .entry(cat.id)
                .or_insert_with(|| mapping.folder_path.clone());
        }
    }

    let target_main_folder = if mode == "catalog_in_place" {
        request.source_folder.clone().unwrap_or_default()
    } else {
        roms_dir.display().to_string()
    };

    {
        let db_save = Arc::clone(&db_arc);
        let main_folder_val = target_main_folder.clone();
        let one_g1r = request.one_g1r_enabled;
        let filter_imports = one_g1r && request.one_g1r_filter_imports;
        let region_order = request.one_g1r_region_order.clone();
        let is_portable_target = mode != "catalog_in_place";
        let hide_empty = mode != "fresh";
        let roms_dir_create = roms_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if is_portable_target {
                std::fs::create_dir_all(&roms_dir_create)?;
            }
            let mut db = lock_mutex(&db_save)?;
            let mut settings = db.get_settings()?;
            settings.main_rom_folder = main_folder_val;
            settings.one_g1r_enabled = one_g1r;
            settings.one_g1r_filter_imports = filter_imports;
            if !region_order.trim().is_empty() {
                settings.one_g1r_region_order = region_order;
            }
            settings.hide_empty_consoles = hide_empty;
            db.save_settings(&settings)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    }

    let total_entries = entries.len();
    let app_dl = app.clone();
    let cancel_dl = Arc::clone(&cancel_flag);
    let dats_dir_dl = dats_dir.clone();

    let downloaded = tauri::async_runtime::spawn_blocking(move || {
        let mut results: Vec<(&'static CatalogEntry, PathBuf, ParsedDat)> =
            Vec::with_capacity(total_entries);
        for (idx, entry) in entries.into_iter().enumerate() {
            if cancel_dl.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled("Setup cancelled by user.".to_string()));
            }
            let cached = dats_dir_dl.join(entry.file_name).exists();
            let _ = app_dl.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: entry.system_name.to_string(),
                    phase: if cached {
                        "parsing DAT".to_string()
                    } else {
                        "downloading DAT".to_string()
                    },
                    current: idx + 1,
                    total: total_entries,
                    current_file: entry.file_name.to_string(),
                },
            );
            let path = ensure_dat_downloaded(&dats_dir_dl, entry, false)?;
            let parsed = parse_dat_file(&path)?;
            results.push((entry, path, parsed));
        }
        Ok::<_, AppError>(results)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let mode_owned = mode.to_string();
    let roms_dir_insert = roms_dir.clone();
    let setup_systems = {
        let db_ins = Arc::clone(&db_arc);
        let dats_dir_ins = dats_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut db = lock_mutex(&db_ins)?;
            let mut out: Vec<(i64, String, Option<String>)> = Vec::with_capacity(downloaded.len());
            for (entry, dat_path, parsed) in downloaded {
                let sys_id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                    existing_id
                } else {
                    let stored = format_stored_dat_path(&dats_dir_ins, &dat_path);
                    db.insert_system(&stored, &parsed)?
                };

                let linked_folder = if mode_owned == "fresh" {
                    let sys_dir = roms_dir_insert.join(sanitize_filename(entry.system_name));
                    std::fs::create_dir_all(&sys_dir)?;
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
            Ok::<_, AppError>(out)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??
    };

    if mode != "fresh" {
        for (sys_id, _sys_name, folder_opt) in &setup_systems {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled("Setup cancelled by user.".to_string()));
            }
            if let Some(folder) = folder_opt {
                let folder_clone = folder.clone();
                let has_files = tauri::async_runtime::spawn_blocking(move || {
                    folder_contains_files(&folder_clone)
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
                if has_files {
                    scan_system_inner(app.clone(), &state, *sys_id, &cancel_flag).await?;
                }
            }
        }
    }

    if mode == "copy_verified" {
        let filter_imports = request.one_g1r_enabled && request.one_g1r_filter_imports;
        for (sys_id, sys_name, _folder_opt) in &setup_systems {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled("Setup cancelled by user.".to_string()));
            }
            let target_dir = roms_dir.join(sanitize_filename(sys_name));
            let mut roms = {
                let db_roms = Arc::clone(&db_arc);
                let sid = *sys_id;
                tauri::async_runtime::spawn_blocking(move || {
                    let db = lock_mutex(&db_roms)?;
                    db.get_system_roms_raw(sid)
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))??
            };

            if filter_imports && !roms.is_empty() {
                let winners = select_1g1r_ids(
                    roms.iter().map(|r| OneG1RCandidate {
                        id: r.id,
                        system_id: r.system_id,
                        game_name: &r.game_name,
                        rom_name: &r.rom_name,
                        region: &r.region,
                        status: &r.status,
                    }),
                    &request.one_g1r_region_order,
                );
                roms.retain(|r| winners.contains(&r.id));
            }

            let app_cp = app.clone();
            let cancel_cp = Arc::clone(&cancel_flag);
            let target_cp = target_dir.clone();
            let name_cp = sys_name.clone();
            let sid = *sys_id;

            let updates = tauri::async_runtime::spawn_blocking(move || {
                std::fs::create_dir_all(&target_cp)?;
                copy_verified_roms_for_system(&roms, &target_cp, &cancel_cp, |cur, tot, fname| {
                    let _ = app_cp.emit(
                        "scan-progress",
                        ScanProgress {
                            system_id: sid,
                            system_name: name_cp.clone(),
                            phase: "copying verified".to_string(),
                            current: cur,
                            total: tot,
                            current_file: fname.to_string(),
                        },
                    );
                })
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;

            let db_upd = Arc::clone(&db_arc);
            let target_str = target_dir.display().to_string();
            let copied_ids: HashSet<i64> = updates.iter().map(|(id, _)| *id).collect();
            tauri::async_runtime::spawn_blocking(move || {
                let mut db = lock_mutex(&db_upd)?;
                db.set_system_folder(sid, &target_str)?;
                if filter_imports {
                    db.clear_uncopied_rom_matches(sid, &copied_ids)?;
                }
                if !updates.is_empty() {
                    db.update_matched_rom_paths(&updates)?;
                }
                Ok::<_, AppError>(())
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
        }
    }

    let db_final = Arc::clone(&db_arc);
    tauri::async_runtime::spawn_blocking(move || {
        let mut final_systems = {
            let db = lock_mutex(&db_final)?;
            db.get_systems()?
        };
        populate_folder_status(&mut final_systems);
        Ok(final_systems)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
