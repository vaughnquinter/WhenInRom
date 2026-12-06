mod catalog;
mod classify;
mod dat;
mod db;
mod file_ops;
mod models;
mod one_g1r;
mod scanner;

use catalog::{CatalogEntry, CatalogEntryView, DAT_CATALOG};
use db::Database;
use models::{
    ActivityEntry, AppSettings, DiscoverResult, ExtraFileView, FileOpPreview, FileOpResult,
    IngestResult, OrganizeOptions, ParsedDat, ParsedRomEntry, RomEntryView, ScanProgress,
    SystemSummary,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1340,
            height: 860,
            maximized: false,
        }
    }
}

pub struct AppState {
    pub db: Arc<Mutex<Database>>,
    pub dats_dir: PathBuf,
    pub data_dir: PathBuf,
    pub window_state: Arc<Mutex<WindowState>>,
    pub window_state_has_pos: Arc<Mutex<bool>>,
    pub cancel_flag: Arc<AtomicBool>,
}

pub(crate) fn resolve_portable_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if let Some(target_dir) = exe_dir.parent() {
                if target_dir.file_name().and_then(|s| s.to_str()) == Some("target") {
                    if let Some(src_tauri_dir) = target_dir.parent() {
                        if src_tauri_dir.file_name().and_then(|s| s.to_str()) == Some("src-tauri") {
                            if let Some(project_root) = src_tauri_dir.parent() {
                                return project_root.to_path_buf();
                            }
                        }
                    }
                }
            }
            return exe_dir.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub(crate) fn resolve_tool_path(configured: &str, candidates: &[&str]) -> String {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && Path::new(trimmed).exists() {
        return trimmed.to_string();
    }
    let root = resolve_portable_root();
    for name in candidates {
        let in_tools = root.join("tools").join(name);
        if in_tools.exists() {
            return in_tools.display().to_string();
        }
        let next_to_exe = root.join(name);
        if next_to_exe.exists() {
            return next_to_exe.display().to_string();
        }
    }
    trimmed.to_string()
}

fn format_stored_dat_path(dats_dir: &Path, dat_path: &Path) -> String {
    if dat_path.starts_with(dats_dir) {
        if let Some(file_name) = dat_path.file_name().and_then(|s| s.to_str()) {
            return format!("dats/{}", file_name);
        }
    }
    dat_path.display().to_string()
}

fn resolve_dat_path(dats_dir: &Path, stored: &str) -> PathBuf {
    if let Some(rel) = stored.strip_prefix("dats/") {
        return dats_dir.join(rel);
    }
    let direct = PathBuf::from(stored);
    if direct.exists() {
        return direct;
    }
    if let Some(file_name) = direct.file_name().and_then(|s| s.to_str()) {
        let candidate = dats_dir.join(file_name);
        if candidate.exists() {
            return candidate;
        }
    }
    direct
}

fn migrate_legacy_app_data(legacy_dir: &Path, data_dir: &Path, dats_dir: &Path) {
    let target_db = data_dir.join("wheninrom.db");
    if target_db.exists() || legacy_dir == data_dir {
        return;
    }

    let legacy_pairs = [
        ("wheninrom.db", "wheninrom.db-wal", "wheninrom.db-shm"),
        ("romulation.db", "romulation.db-wal", "romulation.db-shm"),
    ];
    let matched_pair = legacy_pairs
        .iter()
        .find(|(db, _, _)| legacy_dir.join(db).exists());
    let Some((src_db, src_wal, src_shm)) = matched_pair else {
        return;
    };

    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::create_dir_all(dats_dir);

    for (src_name, dst_name) in [
        (*src_db, "wheninrom.db"),
        (*src_wal, "wheninrom.db-wal"),
        (*src_shm, "wheninrom.db-shm"),
    ] {
        let src = legacy_dir.join(src_name);
        if src.is_file() {
            let _ = std::fs::copy(&src, data_dir.join(dst_name));
        }
    }

    let legacy_dats = legacy_dir.join("dats");
    if legacy_dats.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&legacy_dats) {
            for entry in entries.flatten() {
                let src = entry.path();
                if src.is_file() {
                    if let Some(fname) = src.file_name() {
                        let dst = dats_dir.join(fname);
                        if !dst.exists() {
                            let _ = std::fs::copy(&src, &dst);
                        }
                    }
                }
            }
        }
    }

    eprintln!(
        "[WhenInRom] Migrated existing data from {} to {}",
        legacy_dir.display(),
        data_dir.display()
    );
}

fn now_iso_approx() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

#[tauri::command]
async fn get_systems(state: State<'_, AppState>) -> Result<Vec<SystemSummary>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.get_systems().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn import_dat_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<SystemSummary>, String> {
    let parsed_list = tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::with_capacity(paths.len());
        for p in paths {
            let parsed = dat::parse_dat_file(Path::new(&p)).map_err(|e| e.to_string())?;
            out.push((p, parsed));
        }
        Ok::<_, String>(out)
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let mut imported = Vec::new();
    for (p, parsed) in parsed_list {
        let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
            db.replace_system_dat(existing_id, &p, &parsed)
                .map_err(|e| e.to_string())?;
            existing_id
        } else {
            db.insert_system(&p, &parsed).map_err(|e| e.to_string())?
        };
        let summary = db.get_system(id).map_err(|e| e.to_string())?;
        imported.push(summary);
    }
    Ok(imported)
}

#[tauri::command]
async fn import_dat_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<SystemSummary>, String> {
    let pack_path = PathBuf::from(&path);
    if !pack_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let dats_dir = state.dats_dir.clone();
    let parsed_list = tauri::async_runtime::spawn_blocking(move || {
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
                if let Ok(parsed) = dat::parse_dat_file(&file_path) {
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
            let file = std::fs::File::open(&pack_path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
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
                    if let Ok(parsed) = dat::parse_dat_str(&content, fallback) {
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

        Ok::<_, String>(results)
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let mut imported = Vec::new();
    for (stored_path, parsed) in parsed_list {
        let id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
            db.replace_system_dat(existing_id, &stored_path, &parsed)
                .map_err(|e| e.to_string())?;
            existing_id
        } else {
            db.insert_system(&stored_path, &parsed)
                .map_err(|e| e.to_string())?
        };
        imported.push(db.get_system(id).map_err(|e| e.to_string())?);
    }
    Ok(imported)
}

#[tauri::command]
fn load_sample_dat(state: State<AppState>) -> Result<SystemSummary, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let sample = ParsedDat {
        name: "Nintendo - Super Nintendo Entertainment System (Sample)".to_string(),
        description: "Sample No-Intro SNES set to preview Romulation".to_string(),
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
    let id = db
        .insert_system("built-in://sample-snes.dat", &sample)
        .map_err(|e| e.to_string())?;
    db.get_system(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_system_folder(
    state: State<AppState>,
    system_id: i64,
    folder_path: String,
) -> Result<SystemSummary, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.set_system_folder(system_id, &folder_path)
        .map_err(|e| e.to_string())?;
    db.get_system(system_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_system(state: State<AppState>, system_id: i64) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_system(system_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_active_operation(state: State<'_, AppState>) {
    state.cancel_flag.store(true, Ordering::Relaxed);
}

async fn scan_system_inner(
    app: AppHandle,
    state: &AppState,
    system_id: i64,
) -> Result<SystemSummary, String> {
    let (system, mut dat_roms, settings, scan_cache) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let system = db.get_system(system_id).map_err(|e| e.to_string())?;
        let dat_roms = db.get_system_roms_raw(system_id).map_err(|e| e.to_string())?;
        let settings = db.get_settings().map_err(|e| e.to_string())?;
        let scan_cache = db.load_scan_cache().unwrap_or_default();
        (system, dat_roms, settings, scan_cache)
    };

    let resolved_dat_path = resolve_dat_path(&state.dats_dir, &system.dat_path);
    if !dat_roms.is_empty()
        && dat_roms.iter().all(|r| r.serial.is_none())
        && resolved_dat_path.exists()
    {
        if let Ok(Ok(parsed)) = tauri::async_runtime::spawn_blocking(move || {
            dat::parse_dat_file(&resolved_dat_path)
        })
        .await
        {
            if parsed.entries.iter().any(|e| e.serial.is_some()) {
                let mut db = state.db.lock().map_err(|e| e.to_string())?;
                if db.backfill_serials(system_id, &parsed.entries).is_ok() {
                    if let Ok(refreshed) = db.get_system_roms_raw(system_id) {
                        dat_roms = refreshed;
                    }
                }
            }
        }
    }

    let folder = system
        .rom_folder
        .clone()
        .ok_or_else(|| "No ROM folder linked to this system yet.".to_string())?;

    let folder_path = std::path::PathBuf::from(&folder);
    if !folder_path.exists() {
        return Err(format!("Linked ROM folder does not exist: {}", folder));
    }

    let app_clone = app.clone();
    let sys_name = system.name.clone();
    let cancel_flag = Arc::clone(&state.cancel_flag);
    let output = tauri::async_runtime::spawn_blocking(move || {
        scanner::run_scan(
            &app_clone,
            system_id,
            &sys_name,
            &folder_path,
            &dat_roms,
            &settings,
            &scan_cache,
            &cancel_flag,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let _ = db.upsert_scan_cache(&output.new_cache_entries);
    let ts = now_iso_approx();
    db.apply_scan_results(system_id, &ts, &output.updates, &output.extras)
        .map_err(|e| e.to_string())?;
    let summary = db.get_system(system_id).map_err(|e| e.to_string())?;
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
}

#[tauri::command]
async fn scan_system(
    app: AppHandle,
    state: State<'_, AppState>,
    system_id: i64,
) -> Result<SystemSummary, String> {
    state.cancel_flag.store(false, Ordering::Relaxed);
    scan_system_inner(app, &state, system_id).await
}

fn collect_candidate_rom_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        if catalog::match_folder_to_catalog(name).is_some() {
            out.push((name.to_string(), p));
        } else {
            // Check 2nd level (e.g. Manufacturer/Console)
            let mut found_nested = false;
            if let Ok(sub_entries) = std::fs::read_dir(&p) {
                for sub in sub_entries.flatten() {
                    let sp = sub.path();
                    if !sp.is_dir() {
                        continue;
                    }
                    let Some(sub_name) = sp.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if sub_name.starts_with('.') || sub_name.starts_with('_') {
                        continue;
                    }
                    let combined = format!("{} - {}", name, sub_name);
                    if catalog::match_folder_to_catalog(&combined).is_some() {
                        out.push((combined, sp));
                        found_nested = true;
                    } else if catalog::match_folder_to_catalog(sub_name).is_some() {
                        out.push((sub_name.to_string(), sp));
                        found_nested = true;
                    }
                }
            }
            if !found_nested {
                out.push((name.to_string(), p));
            }
        }
    }
    out
}

fn scan_populated_alias_folders(main_folder: &str) -> std::collections::HashMap<String, PathBuf> {
    let mut populated_by_system: std::collections::HashMap<String, PathBuf> =
        std::collections::HashMap::new();
    if main_folder.trim().is_empty() {
        return populated_by_system;
    }
    let root = PathBuf::from(main_folder);
    if !root.exists() || !root.is_dir() {
        return populated_by_system;
    }

    for (name, p) in collect_candidate_rom_dirs(&root) {
        let Some(cat) = catalog::match_folder_to_catalog(&name) else {
            continue;
        };
        let has_files = p
            .to_str()
            .map(db::folder_contains_files)
            .unwrap_or(false);
        if has_files {
            populated_by_system
                .entry(cat.system_name.to_lowercase())
                .or_insert(p);
        }
    }
    populated_by_system
}

fn apply_populated_alias_folders(
    db: &Database,
    populated_by_system: &std::collections::HashMap<String, PathBuf>,
) -> bool {
    if populated_by_system.is_empty() {
        return false;
    }
    let mut changed = false;
    if let Ok(systems) = db.get_systems() {
        for sys in systems {
            if sys.rom_folder.is_none() || !sys.folder_has_files {
                if let Some(better_path) = populated_by_system.get(&sys.name.to_lowercase()) {
                    if db
                        .set_system_folder(sys.id, &better_path.display().to_string())
                        .is_ok()
                    {
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

fn reconcile_alias_folders(db: &Database) {
    let main_folder = match db.get_settings() {
        Ok(s) if !s.main_rom_folder.trim().is_empty() => s.main_rom_folder,
        _ => return,
    };
    let populated = scan_populated_alias_folders(&main_folder);
    apply_populated_alias_folders(db, &populated);
}

fn reconcile_alias_folders_unlocked(db_arc: &Arc<Mutex<Database>>) -> bool {
    let main_folder = {
        let Ok(db) = db_arc.lock() else {
            return false;
        };
        match db.get_settings() {
            Ok(s) if !s.main_rom_folder.trim().is_empty() => s.main_rom_folder,
            _ => return false,
        }
    };
    let populated = scan_populated_alias_folders(&main_folder);
    if populated.is_empty() {
        return false;
    }
    let Ok(db) = db_arc.lock() else {
        return false;
    };
    apply_populated_alias_folders(&db, &populated)
}

#[tauri::command]
async fn scan_all_systems(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<SystemSummary>, String> {
    state.cancel_flag.store(false, Ordering::Relaxed);
    let systems = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        reconcile_alias_folders(&db);
        db.get_systems().map_err(|e| e.to_string())?
    };

    let mut scan_errors: Vec<String> = Vec::new();
    for sys in systems {
        if state.cancel_flag.load(Ordering::Relaxed) {
            return Err("Scan cancelled by user.".to_string());
        }
        if sys.rom_folder.is_some() {
            if let Err(e) = scan_system_inner(app.clone(), &state, sys.id).await {
                if state.cancel_flag.load(Ordering::Relaxed) {
                    return Err("Scan cancelled by user.".to_string());
                }
                scan_errors.push(format!("{}: {}", sys.name, e));
            }
        }
    }

    if !scan_errors.is_empty() {
        return Err(format!(
            "Some systems failed to scan: {}",
            scan_errors.into_iter().take(3).collect::<Vec<_>>().join("; ")
        ));
    }

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_systems().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_system_roms(
    state: State<'_, AppState>,
    system_id: i64,
    status_filter: Option<String>,
    search: Option<String>,
    region: Option<String>,
    classification: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<RomEntryView>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard
            .get_system_roms_filtered(
                system_id,
                status_filter.as_deref(),
                search.as_deref(),
                region.as_deref(),
                classification.as_deref(),
                limit,
            )
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> Result<(), String> {
    let clean_path = path.split(" :: ").next().unwrap_or(&path).trim();
    Command::new("explorer.exe")
        .args(["/select,", clean_path])
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {}", e))?;
    Ok(())
}

#[tauri::command]
fn open_data_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = &state.data_dir;
    let _ = std::fs::create_dir_all(dir);
    Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .map_err(|e| format!("Failed to open data folder: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn get_all_missing_roms(
    state: State<'_, AppState>,
    search: Option<String>,
    region: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<RomEntryView>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        let hide_empty = guard
            .get_settings()
            .map(|s| s.hide_empty_consoles)
            .unwrap_or(false);
        guard
            .get_all_missing_roms(search.as_deref(), region.as_deref(), hide_empty, limit)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_extras(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> Result<Vec<ExtraFileView>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.get_extras(system_id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<AppSettings, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: AppSettings) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.save_settings(&settings).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_dat_catalog(state: State<AppState>) -> Result<Vec<CatalogEntryView>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(DAT_CATALOG.len());
    for entry in DAT_CATALOG {
        let already_imported = db.find_system_id_by_name(entry.system_name).is_some();
        out.push(CatalogEntryView {
            id: entry.id.to_string(),
            system_name: entry.system_name.to_string(),
            category: entry.category.to_string(),
            already_imported,
        });
    }
    Ok(out)
}

fn ensure_dat_downloaded(
    dats_dir: &Path,
    entry: &CatalogEntry,
    force_refresh: bool,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dats_dir).map_err(|e| e.to_string())?;
    let dest = dats_dir.join(entry.file_name);
    if !force_refresh && dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(dest);
    }

    let tmp_dest = dats_dir.join(format!("{}.part", entry.file_name));
    let output = Command::new("curl.exe")
        .args(["-fsSL", entry.dat_url, "-o", &tmp_dest.display().to_string()])
        .output()
        .map_err(|e| format!("Failed to invoke curl.exe: {}", e))?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_dest);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Failed to download {}: {}",
            entry.file_name,
            stderr.trim()
        ));
    }

    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp_dest, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[tauri::command]
async fn preload_dats(
    app: AppHandle,
    state: State<'_, AppState>,
    catalog_ids: Vec<String>,
) -> Result<Vec<SystemSummary>, String> {
    let dats_dir = state.dats_dir.clone();
    let total = catalog_ids.len();

    let entries: Vec<&'static CatalogEntry> = catalog_ids
        .iter()
        .filter_map(|id| DAT_CATALOG.iter().find(|e| e.id == id))
        .collect();

    let downloaded = tauri::async_runtime::spawn_blocking(move || {
        let mut results: Vec<(PathBuf, ParsedDat)> = Vec::new();
        for (idx, entry) in entries.iter().enumerate() {
            let _ = app.emit(
                "scan-progress",
                ScanProgress {
                    system_id: 0,
                    system_name: entry.system_name.to_string(),
                    phase: "downloading DAT".to_string(),
                    current: idx + 1,
                    total,
                    current_file: entry.file_name.to_string(),
                },
            );
            let path = ensure_dat_downloaded(&dats_dir, entry, false)?;
            let parsed = dat::parse_dat_file(&path).map_err(|e| e.to_string())?;
            results.push((path, parsed));
        }
        Ok::<_, String>(results)
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let mut imported = Vec::new();
    for (path, parsed) in downloaded {
        if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
            imported.push(db.get_system(existing_id).map_err(|e| e.to_string())?);
        } else {
            let stored_path = format_stored_dat_path(&state.dats_dir, &path);
            let id = db
                .insert_system(&stored_path, &parsed)
                .map_err(|e| e.to_string())?;
            imported.push(db.get_system(id).map_err(|e| e.to_string())?);
        }
    }
    Ok(imported)
}

#[tauri::command]
async fn discover_main_rom_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
    auto_download_dats: bool,
) -> Result<DiscoverResult, String> {
    let root = PathBuf::from(&folder_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Folder does not exist: {}", folder_path));
    }

    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut settings = db.get_settings().map_err(|e| e.to_string())?;
        settings.main_rom_folder = folder_path.clone();
        db.save_settings(&settings).map_err(|e| e.to_string())?;
    }

    let subdirs = collect_candidate_rom_dirs(&root);

    let mut matched_entries: Vec<(PathBuf, Option<&'static CatalogEntry>, Option<i64>)> = Vec::new();
    let mut unmatched_folders: Vec<String> = Vec::new();
    let mut cat_index_map: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();

    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        for (dir_name, dir_path) in subdirs {
            if let Some(cat) = catalog::match_folder_to_catalog(&dir_name) {
                let existing_id = db.find_system_id_by_name(cat.system_name);
                if let Some(&prev_idx) = cat_index_map.get(cat.id) {
                    let prev_has_files = matched_entries[prev_idx]
                        .0
                        .to_str()
                        .map(db::folder_contains_files)
                        .unwrap_or(false);
                    let cur_has_files = dir_path
                        .to_str()
                        .map(db::folder_contains_files)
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

    let dats_dir = state.dats_dir.clone();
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
    let downloaded_parsed = tauri::async_runtime::spawn_blocking(move || {
        let mut out: Vec<(PathBuf, PathBuf, ParsedDat)> = Vec::new();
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
                if let Ok(parsed) = dat::parse_dat_file(&dat_path) {
                    out.push((rom_dir, dat_path, parsed));
                }
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?;

    let downloaded_count = downloaded_parsed.len();
    let mut matched_count = 0;

    {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        // Link already-imported systems
        for (rom_dir, _cat, existing_opt) in &matched_entries {
            if let Some(sys_id) = existing_opt {
                db.set_system_folder(*sys_id, &rom_dir.display().to_string())
                    .map_err(|e| e.to_string())?;
                matched_count += 1;
            }
        }
        // Insert newly downloaded DATs and link their folders
        for (rom_dir, dat_path, parsed) in downloaded_parsed {
            let sys_id = if let Some(existing_id) = db.find_system_id_by_name(&parsed.name) {
                existing_id
            } else {
                let stored_path = format_stored_dat_path(&state.dats_dir, &dat_path);
                db.insert_system(&stored_path, &parsed)
                    .map_err(|e| e.to_string())?
            };
            db.set_system_folder(sys_id, &rom_dir.display().to_string())
                .map_err(|e| e.to_string())?;
            matched_count += 1;
        }
    }

    Ok(DiscoverResult {
        main_folder: folder_path,
        matched_count,
        downloaded_count,
        unmatched_folders,
    })
}

#[tauri::command]
async fn refresh_system_dat(
    app: AppHandle,
    state: State<'_, AppState>,
    system_id: i64,
    local_dat_path: Option<String>,
) -> Result<SystemSummary, String> {
    let system = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_system(system_id).map_err(|e| e.to_string())?
    };

    let (dat_path_str, parsed) = match local_dat_path {
        Some(p) => {
            let path_clone = p.clone();
            let parsed = tauri::async_runtime::spawn_blocking(move || {
                dat::parse_dat_file(Path::new(&path_clone)).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;
            (p, parsed)
        }
        None => {
            let entry = catalog::find_catalog_by_system_name(&system.name).ok_or_else(|| {
                format!(
                    "System \"{}\" is not in the built-in catalog. Use Replace DAT to load a local .dat/.xml file.",
                    system.name
                )
            })?;
            let dats_dir = state.dats_dir.clone();
            let app_clone = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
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
                let parsed = dat::parse_dat_file(&path).map_err(|e| e.to_string())?;
                let stored = format_stored_dat_path(&dats_dir, &path);
                Ok::<_, String>((stored, parsed))
            })
            .await
            .map_err(|e| e.to_string())??
        }
    };

    {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        db.replace_system_dat(system_id, &dat_path_str, &parsed)
            .map_err(|e| e.to_string())?;
    }

    if let Some(ref folder) = system.rom_folder {
        if Path::new(folder).exists() {
            return scan_system(app, state, system_id).await;
        }
    }

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_system(system_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn refresh_all_dats(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<SystemSummary>, String> {
    let systems = {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        let _ = db.deduplicate_systems().map_err(|e| e.to_string())?;
        reconcile_alias_folders(&db);
        db.get_systems().map_err(|e| e.to_string())?
    };

    let targets: Vec<(i64, &'static CatalogEntry)> = systems
        .iter()
        .filter_map(|s| catalog::find_catalog_by_system_name(&s.name).map(|c| (s.id, c)))
        .collect();

    let total = targets.len();
    let dats_dir = state.dats_dir.clone();
    let app_clone = app.clone();

    let downloaded = tauri::async_runtime::spawn_blocking(move || {
        let mut results: Vec<(i64, PathBuf, ParsedDat)> = Vec::new();
        for (idx, (sys_id, entry)) in targets.into_iter().enumerate() {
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
            let parsed = dat::parse_dat_file(&path).map_err(|e| e.to_string())?;
            results.push((sys_id, path, parsed));
        }
        Ok::<_, String>(results)
    })
    .await
    .map_err(|e| e.to_string())??;

    {
        let mut db = state.db.lock().map_err(|e| e.to_string())?;
        for (sys_id, dat_path, parsed) in downloaded {
            let stored = format_stored_dat_path(&state.dats_dir, &dat_path);
            db.replace_system_dat(sys_id, &stored, &parsed)
                .map_err(|e| e.to_string())?;
        }
    }

    let mut scan_errors: Vec<String> = Vec::new();
    for sys in &systems {
        if sys.rom_folder.is_some() && sys.folder_has_files {
            if let Err(e) = scan_system(app.clone(), state.clone(), sys.id).await {
                scan_errors.push(format!("{}: {}", sys.name, e));
            }
        }
    }

    if !scan_errors.is_empty() {
        return Err(format!(
            "DATs refreshed, but some systems failed to scan: {}",
            scan_errors.into_iter().take(3).collect::<Vec<_>>().join("; ")
        ));
    }

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_systems().map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> Result<FileOpPreview, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        file_ops::build_rename_preview(&guard, system_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_canonical_rename(
    state: State<'_, AppState>,
    system_id: i64,
) -> Result<FileOpResult, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = db.lock().map_err(|e| e.to_string())?;
        let res = file_ops::apply_canonical_rename(&mut guard, system_id)?;
        let _ = guard.log_activity(
            &now_iso_approx(),
            "file_op",
            "Canonical rename",
            &format!("{} succeeded, {} skipped, {} failed", res.succeeded, res.skipped, res.failed),
        );
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn preview_move_wrong_system(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> Result<FileOpPreview, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        file_ops::build_move_wrong_system_preview(&guard, system_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_move_wrong_system(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> Result<FileOpResult, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = db.lock().map_err(|e| e.to_string())?;
        let res = file_ops::apply_move_wrong_system(&mut guard, system_id)?;
        let _ = guard.log_activity(
            &now_iso_approx(),
            "file_op",
            "Moved wrong-system ROMs",
            &format!("{} succeeded, {} skipped, {} failed", res.succeeded, res.skipped, res.failed),
        );
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn preview_move_duplicates(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> Result<FileOpPreview, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        file_ops::build_move_duplicates_preview(&guard, system_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_move_duplicates(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> Result<FileOpResult, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = db.lock().map_err(|e| e.to_string())?;
        let res = file_ops::apply_move_duplicates(&mut guard, system_id)?;
        let _ = guard.log_activity(
            &now_iso_approx(),
            "file_op",
            "Moved duplicate ROMs",
            &format!("{} succeeded, {} skipped, {} failed", res.succeeded, res.skipped, res.failed),
        );
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn preview_organize_collection(
    state: State<'_, AppState>,
    options: OrganizeOptions,
) -> Result<FileOpPreview, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        file_ops::build_organize_preview(&guard, &options)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_organize_collection(
    state: State<'_, AppState>,
    options: OrganizeOptions,
) -> Result<FileOpResult, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = db.lock().map_err(|e| e.to_string())?;
        let res = file_ops::apply_organize_collection(&mut guard, &options)?;
        let _ = guard.log_activity(
            &now_iso_approx(),
            "file_op",
            "Organized collection",
            &format!("{} succeeded, {} skipped, {} failed", res.succeeded, res.skipped, res.failed),
        );
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ingest_dropped_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<IngestResult, String> {
    state.cancel_flag.store(false, Ordering::Relaxed);
    let db = Arc::clone(&state.db);
    let cancel_flag = Arc::clone(&state.cancel_flag);
    let db_for_log = Arc::clone(&state.db);
    let res = tauri::async_runtime::spawn_blocking(move || {
        file_ops::ingest_dropped_paths(&app, &db, paths, &cancel_flag)
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Ok(guard) = db_for_log.lock() {
        let _ = guard.log_activity(
            &now_iso_approx(),
            "ingest",
            "Ingested dropped ROMs",
            &format!(
                "{} moved, {} skipped, {} unmatched",
                res.moved_count, res.skipped_count, res.unmatched_count
            ),
        );
    }
    Ok(res)
}

#[tauri::command]
async fn get_activity_log(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<ActivityEntry>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.get_activity_log(limit.unwrap_or(100)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clear_activity_log(state: State<'_, AppState>) -> Result<(), String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.clear_activity_log().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_all_roms(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
) -> Result<Vec<RomEntryView>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard
            .search_all_roms(&query, limit.unwrap_or(30))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let portable_root = resolve_portable_root();
    let data_dir = portable_root.join("data");
    let webview_dir = data_dir.join("webview");
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(&webview_dir);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let db_path = data_dir.join("wheninrom.db");
            let dats_dir = data_dir.join("dats");
            let _ = std::fs::create_dir_all(&dats_dir);

            if !db_path.exists() && data_dir.join("romulation.db").exists() {
                for (old_name, new_name) in [
                    ("romulation.db", "wheninrom.db"),
                    ("romulation.db-wal", "wheninrom.db-wal"),
                    ("romulation.db-shm", "wheninrom.db-shm"),
                ] {
                    let old_path = data_dir.join(old_name);
                    if old_path.is_file() {
                        let _ = std::fs::rename(&old_path, data_dir.join(new_name));
                    }
                }
            }

            if let Ok(legacy_dir) = app.path().app_data_dir() {
                migrate_legacy_app_data(&legacy_dir, &data_dir, &dats_dir);
            }

            eprintln!("[WhenInRom] Opening database at: {}", db_path.display());
            let db = Database::open(&db_path).expect("failed to initialize database");
            let db_arc = Arc::new(Mutex::new(db));

            let window_state_path = data_dir.join("window-state.json");
            let loaded_ws = std::fs::read_to_string(&window_state_path)
                .ok()
                .and_then(|s| serde_json::from_str::<WindowState>(&s).ok());
            let has_saved_pos = loaded_ws.is_some();
            let initial_ws = loaded_ws.unwrap_or_default();
            let ws_arc = Arc::new(Mutex::new(initial_ws.clone()));
            let ws_has_pos_arc = Arc::new(Mutex::new(has_saved_pos));

            if let Some(win) = app.get_webview_window("main") {
                if initial_ws.width >= 1000 && initial_ws.height >= 640 {
                    let _ = win.set_size(PhysicalSize::new(initial_ws.width, initial_ws.height));
                }
                if has_saved_pos {
                    let pos_visible = win
                        .available_monitors()
                        .map(|monitors| {
                            monitors.iter().any(|m| {
                                let mp = m.position();
                                let ms = m.size();
                                initial_ws.x >= mp.x - 100
                                    && initial_ws.y >= mp.y - 50
                                    && initial_ws.x < mp.x + ms.width as i32 - 100
                                    && initial_ws.y < mp.y + ms.height as i32 - 50
                            })
                        })
                        .unwrap_or(false);
                    if pos_visible {
                        let _ = win.set_position(PhysicalPosition::new(initial_ws.x, initial_ws.y));
                    }
                }
                if initial_ws.maximized {
                    let _ = win.maximize();
                }
            }

            app.manage(AppState {
                db: Arc::clone(&db_arc),
                dats_dir: dats_dir.clone(),
                data_dir: data_dir.clone(),
                window_state: ws_arc,
                window_state_has_pos: ws_has_pos_arc,
                cancel_flag: Arc::new(AtomicBool::new(false)),
            });

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Ok(mut guard) = db_arc.lock() {
                    let _ = guard.rewrite_portable_dat_paths(&dats_dir);
                }
                let changed = reconcile_alias_folders_unlocked(&db_arc);
                let _ = app_handle.emit("startup-sync-complete", changed);
                eprintln!("[WhenInRom] Background startup sync complete (changed={}).", changed);
            });

            eprintln!("[WhenInRom] Backend initialized.");
            Ok(())
        })
        .on_window_event(|window, event| {
            let state = window.state::<AppState>();
            match event {
                WindowEvent::Resized(size) => {
                    let maximized = window.is_maximized().unwrap_or(false);
                    if let Ok(mut ws) = state.window_state.lock() {
                        ws.maximized = maximized;
                        if !maximized && size.width >= 1000 && size.height >= 640 {
                            ws.width = size.width;
                            ws.height = size.height;
                        }
                    }
                }
                WindowEvent::Moved(pos) => {
                    let maximized = window.is_maximized().unwrap_or(false);
                    if !maximized {
                        if let Ok(mut ws) = state.window_state.lock() {
                            ws.x = pos.x;
                            ws.y = pos.y;
                        }
                        if let Ok(mut has_pos) = state.window_state_has_pos.lock() {
                            *has_pos = true;
                        }
                    }
                }
                WindowEvent::CloseRequested { .. } => {
                    let maximized = window.is_maximized().unwrap_or(false);
                    if let Ok(mut ws) = state.window_state.lock() {
                        ws.maximized = maximized;
                        let path = state.data_dir.join("window-state.json");
                        if let Ok(json) = serde_json::to_string_pretty(&*ws) {
                            let _ = std::fs::write(path, json);
                        }
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_systems,
            import_dat_files,
            import_dat_pack,
            load_sample_dat,
            set_system_folder,
            delete_system,
            scan_system,
            scan_all_systems,
            cancel_active_operation,
            get_system_roms,
            get_all_missing_roms,
            get_extras,
            get_settings,
            save_settings,
            get_dat_catalog,
            preload_dats,
            discover_main_rom_folder,
            reveal_in_explorer,
            open_data_dir,
            get_activity_log,
            clear_activity_log,
            search_all_roms,
            refresh_system_dat,
            refresh_all_dats,
            preview_canonical_rename,
            apply_canonical_rename,
            preview_move_wrong_system,
            apply_move_wrong_system,
            preview_move_duplicates,
            apply_move_duplicates,
            preview_organize_collection,
            apply_organize_collection,
            ingest_dropped_paths,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WhenInRom");
}
