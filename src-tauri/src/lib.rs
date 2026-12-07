mod app_state;
mod commands;
mod db;
mod error;
mod models;
mod portable;
pub mod services;
mod window_state;

use app_state::{AppState, OperationCoordinator};
use db::Database;
use error::lock_mutex;
use portable::{migrate_legacy_app_data, PortablePaths};
use services::folder_discovery::reconcile_alias_folders_unlocked;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};
use window_state::{handle_window_event, load_window_state, restore_window_state};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = PortablePaths::detect();
    if let Err(err) = paths.ensure_dirs() {
        eprintln!("[WhenInRom] Failed to create portable directories: {}", err);
    }
    paths.configure_webview_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            if let Ok(legacy_dir) = app.path().app_data_dir() {
                migrate_legacy_app_data(&legacy_dir, &paths.data_dir, &paths.dats_dir);
            }
            paths.migrate_legacy_db_files();

            let db = Arc::new(Mutex::new(Database::open(&paths.db_path)?));
            let (ws, has_pos) = load_window_state(&paths.window_state_path);

            app.manage(AppState {
                db: Arc::clone(&db),
                paths: paths.clone(),
                window_state: Arc::new(Mutex::new(ws.clone())),
                window_state_has_pos: Arc::new(Mutex::new(has_pos)),
                ops: Arc::new(OperationCoordinator::default()),
            });

            if let Some(win) = app.get_webview_window("main") {
                restore_window_state(&win, &ws, has_pos);
            }

            let app_handle = app.handle().clone();
            let db_bg = Arc::clone(&db);
            let dats_dir_bg = paths.dats_dir.clone();
            tauri::async_runtime::spawn(async move {
                let alias_changed = tauri::async_runtime::spawn_blocking(move || {
                    let cache_paths = if let Ok(mut guard) = lock_mutex(&db_bg) {
                        let _ = guard.rewrite_portable_dat_paths(&dats_dir_bg);
                        guard.list_scan_cache_paths().unwrap_or_default()
                    } else {
                        Vec::new()
                    };

                    if !cache_paths.is_empty() {
                        let stale_paths: Vec<String> = cache_paths
                            .into_iter()
                            .filter(|p| !Path::new(p).exists())
                            .collect();
                        if !stale_paths.is_empty() {
                            if let Ok(mut guard) = lock_mutex(&db_bg) {
                                let _ = guard.prune_stale_scan_cache(&stale_paths);
                            }
                        }
                    }

                    reconcile_alias_folders_unlocked(&db_bg)
                })
                .await
                .unwrap_or(false);

                let _ = app_handle.emit("startup-sync-complete", alias_changed);
            });

            Ok(())
        })
        .on_window_event(handle_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::systems::get_systems,
            commands::systems::import_dat_files,
            commands::systems::import_dat_pack,
            commands::systems::load_sample_dat,
            commands::systems::set_system_folder,
            commands::systems::delete_system,
            commands::systems::refresh_system_dat,
            commands::systems::refresh_all_dats,
            commands::systems::get_onboarding_info,
            commands::systems::preview_rom_folder,
            commands::systems::run_onboarding_setup,
            commands::scanning::scan_system,
            commands::scanning::scan_all_systems,
            commands::scanning::cancel_active_operation,
            commands::scanning::discover_main_rom_folder,
            commands::roms::get_system_roms,
            commands::roms::get_all_missing_roms,
            commands::roms::get_extras,
            commands::roms::search_all_roms,
            commands::file_ops::preview_canonical_rename,
            commands::file_ops::apply_canonical_rename,
            commands::file_ops::preview_move_wrong_system,
            commands::file_ops::apply_move_wrong_system,
            commands::file_ops::preview_move_duplicates,
            commands::file_ops::apply_move_duplicates,
            commands::file_ops::preview_organize_collection,
            commands::file_ops::apply_organize_collection,
            commands::file_ops::ingest_dropped_paths,
            commands::file_ops::write_export_file,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::get_dat_catalog,
            commands::settings::preload_dats,
            commands::settings::get_activity_log,
            commands::settings::clear_activity_log,
            commands::settings::reveal_in_explorer,
            commands::settings::open_data_dir,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            eprintln!("[WhenInRom] Error while running Tauri application: {}", err);
        });
}
