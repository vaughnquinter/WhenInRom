mod app_state;
mod commands;
mod db;
mod error;
mod models;
mod portable;
pub mod services;
mod window_state;

use app_state::AppState;
use db::DbPool;
use portable::{migrate_legacy_app_data, PortablePaths};
use services::folder_discovery::reconcile_alias_folders_unlocked;
use services::inbox_watcher::InboxWatcherManager;
use services::jobs::JobManager;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};
use window_state::{handle_window_event, load_window_state, restore_window_state};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = PortablePaths::detect();
    let dirs_err = paths.ensure_dirs().err();
    let _log_guard = services::diagnostics::init_logging(&paths.logs_dir);
    if let Some(err) = dirs_err {
        tracing::error!(error = %err, "Failed to create portable directories");
    }
    paths.configure_webview_env();

    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(feature = "updater")]
    let builder = if !paths.is_portable_mode() {
        builder.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        builder
    };

    builder
        .setup(move |app| {
            let _ = app
                .asset_protocol_scope()
                .allow_directory(&paths.media_dir, true);

            if let Ok(legacy_dir) = app.path().app_data_dir() {
                migrate_legacy_app_data(&legacy_dir, &paths.data_dir, &paths.dats_dir);
            }
            paths.migrate_legacy_db_files();

            let db = DbPool::open(&paths.db_path)?;
            let _ = db.write(|guard| guard.reconcile_startup_library_state(&paths));
            let (ws, has_pos) = load_window_state(&paths.window_state_path);
            let jobs = Arc::new(JobManager::default());
            let app_for_jobs = app.handle().clone();
            jobs.set_emitter(Arc::new(move |snap| {
                let _ = app_for_jobs.emit("job-updated", snap);
            }));

            let inbox = Arc::new(InboxWatcherManager::default());
            if let Ok(settings) = db.read(|guard| guard.get_settings()) {
                if settings.inbox_mode != "off" && !settings.inbox_folder.trim().is_empty() {
                    let app_for_inbox = app.handle().clone();
                    let _ = inbox.configure(
                        &settings.inbox_folder,
                        &settings.inbox_mode,
                        db.clone(),
                        move |payload| {
                            let _ = app_for_inbox.emit("inbox-event", payload);
                        },
                    );
                }
            }

            app.manage(AppState {
                db: db.clone(),
                paths: paths.clone(),
                window_state: Arc::new(Mutex::new(ws.clone())),
                window_state_has_pos: Arc::new(Mutex::new(has_pos)),
                jobs,
                inbox,
                pending_ingest: Arc::new(Mutex::new(None)),
            });

            if let Some(win) = app.get_webview_window("main") {
                restore_window_state(&win, &ws, has_pos);
            }

            let app_handle = app.handle().clone();
            let db_bg = db.clone();
            let db_bg_2 = db.clone();
            let dats_dir_bg = paths.dats_dir.clone();
            tauri::async_runtime::spawn(async move {
                let alias_changed = tauri::async_runtime::spawn_blocking(move || {
                    let cache_paths = db_bg
                        .write(|guard| {
                            let _ = guard.rewrite_portable_dat_paths(&dats_dir_bg);
                            guard.list_scan_cache_paths()
                        })
                        .unwrap_or_default();

                    if !cache_paths.is_empty() {
                        let stale_paths: Vec<String> = cache_paths
                            .into_iter()
                            .filter(|p| !Path::new(p).exists())
                            .collect();
                        if !stale_paths.is_empty() {
                            let _ = db_bg.write(|guard| {
                                let _ = guard.prune_stale_scan_cache(&stale_paths);
                                Ok(())
                            });
                        }
                    }

                    reconcile_alias_folders_unlocked(&db_bg)
                })
                .await
                .unwrap_or(false);

                let _ = app_handle.emit("startup-sync-complete", alias_changed);

                // Opt-in automatic DAT update check (Manual / Weekly / On startup)
                let db_dat = db_bg_2.clone();
                let check_cfg = tauri::async_runtime::spawn_blocking(move || {
                    db_dat.read(|guard| {
                        let s = guard.get_settings()?;
                        let last = guard.get_setting_value("dat_last_auto_check");
                        let rows = guard.list_catalog_systems_for_dat_check()?;
                        Ok::<_, error::AppError>((s.dat_update_frequency, last, rows))
                    })
                })
                .await;

                if let Ok(Ok((freq, last_opt, rows))) = check_cfg {
                    let now_secs: u64 = portable::now_epoch_string().parse().unwrap_or(0);
                    let last_secs: u64 = last_opt
                        .as_deref()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    let should_check = match freq.as_str() {
                        "startup" => true,
                        "weekly" => last_secs == 0 || now_secs.saturating_sub(last_secs) >= 604_800,
                        _ => false,
                    };
                    if should_check {
                        let targets: Vec<services::dat_downloader::DatBatchTarget> = rows
                            .into_iter()
                            .filter_map(|(sys_id, name, _cat, etag, _chk)| {
                                services::catalog::find_catalog_by_system_name(&name).map(|entry| {
                                    services::dat_downloader::DatBatchTarget {
                                        system_id: sys_id,
                                        entry,
                                        previous_etag: etag,
                                    }
                                })
                            })
                            .collect();
                        if !targets.is_empty() {
                            if let Ok(client) = services::dat_downloader::build_http_client() {
                                let cancel = std::sync::atomic::AtomicBool::new(false);
                                let res = services::dat_downloader::check_dat_updates_async(
                                    &client, targets, &cancel,
                                )
                                .await;
                                let checked_at = res.checked_at.clone();
                                let db_save = db_bg_2.clone();
                                let _ = tauri::async_runtime::spawn_blocking(move || {
                                    db_save.write(|g| {
                                        g.set_setting_value("dat_last_auto_check", &checked_at)
                                    })
                                })
                                .await;
                                if !res.outdated_systems.is_empty() {
                                    let _ = app_handle.emit("dat-updates-available", res);
                                }
                            }
                        }
                    }
                }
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
            commands::systems::check_dat_updates,
            commands::systems::get_onboarding_info,
            commands::systems::preview_rom_folder,
            commands::systems::run_onboarding_setup,
            commands::scanning::scan_system,
            commands::scanning::scan_all_systems,
            commands::scanning::cancel_active_operation,
            commands::scanning::discover_main_rom_folder,
            commands::scanning::apply_external_folder_mappings,
            commands::roms::get_system_roms,
            commands::roms::get_system_games,
            commands::roms::get_game_detail,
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
            commands::file_ops::preview_ingest_dropped_paths,
            commands::file_ops::apply_ingest_plan,
            commands::file_ops::cancel_ingest_preview,
            commands::file_ops::write_export_file,
            commands::file_ops::get_file_op_batches,
            commands::file_ops::undo_file_op_batch,
            commands::file_ops::preview_trash_files,
            commands::file_ops::apply_trash_files,
            commands::file_ops::get_inbox_status,
            commands::converter::preview_convert_games,
            commands::converter::apply_convert_games,
            commands::converter::verify_game_files,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::get_dat_catalog,
            commands::settings::preload_dats,
            commands::settings::get_activity_log,
            commands::settings::clear_activity_log,
            commands::settings::reveal_in_explorer,
            commands::settings::open_data_dir,
            commands::settings::open_logs_dir,
            commands::settings::get_diagnostics_report,
            commands::settings::export_diagnostics_log,
            commands::settings::check_app_updates,
            commands::jobs::get_jobs,
            commands::jobs::cancel_job,
            commands::jobs::clear_completed_jobs,
            commands::tools::get_tool_statuses,
            commands::tools::install_tool,
            commands::tools::verify_tool,
            commands::media::fetch_system_boxart,
            commands::media::fetch_game_boxart,
            commands::media::clear_media_cache,
            commands::media::get_media_cache_stats,
            commands::integrations::test_ra_connection,
            commands::integrations::sync_retroachievements,
            commands::integrations::get_native_port_sources,
            commands::integrations::save_native_port_source,
            commands::integrations::autodetect_native_port_sources,
            commands::integrations::sync_native_ports,
            commands::integrations::launch_native_port_handoff,
            commands::integrations::open_external_url,
            commands::collections::list_collections,
            commands::collections::get_library_counts,
            commands::collections::create_collection,
            commands::collections::rename_collection,
            commands::collections::delete_collection,
            commands::collections::set_game_favorite,
            commands::collections::set_game_play_status,
            commands::collections::add_games_to_collection,
            commands::collections::remove_games_from_collection,
            commands::collections::get_collection_games,
            commands::metadata::test_metadata_provider,
            commands::metadata::fetch_game_metadata,
            commands::metadata::fetch_system_metadata,
            commands::launcher::get_emulator_presets,
            commands::launcher::autodetect_emulators,
            commands::launcher::list_emulator_profiles,
            commands::launcher::save_emulator_profile,
            commands::launcher::delete_emulator_profile,
            commands::launcher::set_default_emulator_profile,
            commands::launcher::set_native_port_launch_override,
            commands::launcher::get_game_play_sessions,
            commands::launcher::launch_game_emulator,
            commands::launcher::launch_game_native_port,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Error while running Tauri application");
        });
}
