use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::portable::now_epoch_string;
use crate::services::launcher::{
    self, build_launch_args, resolve_rom_launch_path, spawn_tracked_process,
    DetectedEmulatorView, EmulatorPresetView, EmulatorProfileInput, EmulatorProfileView,
    LaunchResult, PlaySessionEndedPayload, PlaySessionView,
};
use crate::services::platform::open_folder;
use std::path::Path;
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub fn get_emulator_presets() -> Vec<EmulatorPresetView> {
    launcher::get_emulator_presets()
}

#[tauri::command]
pub async fn autodetect_emulators() -> AppResult<Vec<DetectedEmulatorView>> {
    tauri::async_runtime::spawn_blocking(launcher::autodetect_emulators)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[tauri::command]
pub async fn list_emulator_profiles(
    state: State<'_, AppState>,
    system_id: Option<i64>,
) -> AppResult<Vec<EmulatorProfileView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.read(|g| g.list_emulator_profiles(system_id)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn save_emulator_profile(
    state: State<'_, AppState>,
    profile: EmulatorProfileInput,
) -> AppResult<EmulatorProfileView> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.write(|g| g.save_emulator_profile(&profile)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn delete_emulator_profile(
    state: State<'_, AppState>,
    profile_id: i64,
) -> AppResult<()> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || db.write(|g| g.delete_emulator_profile(profile_id)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn set_default_emulator_profile(
    state: State<'_, AppState>,
    system_id: i64,
    profile_id: i64,
) -> AppResult<()> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| g.set_default_emulator_profile(system_id, profile_id))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn set_native_port_launch_override(
    state: State<'_, AppState>,
    port_key: String,
    custom_exe_path: Option<String>,
    custom_args: Option<String>,
) -> AppResult<()> {
    let db = state.db.clone();
    let now = now_epoch_string();
    tauri::async_runtime::spawn_blocking(move || {
        db.write(|g| {
            g.set_native_port_launch_override(
                &port_key,
                custom_exe_path.as_deref(),
                custom_args.as_deref(),
                &now,
            )
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn get_game_play_sessions(
    state: State<'_, AppState>,
    game_id: i64,
    limit: Option<i64>,
) -> AppResult<Vec<PlaySessionView>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| g.get_game_play_sessions(game_id, limit.unwrap_or(20)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn launch_game_emulator(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
    profile_id: Option<i64>,
) -> AppResult<LaunchResult> {
    let db = state.db.clone();
    let launch_cache_dir = state.paths.data_dir.join("launch_cache");
    let now = now_epoch_string();

    let (profile, matched_path) = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| {
            let detail = g.get_game_detail(game_id)?;
            let matched = detail
                .game
                .primary_matched_path
                .clone()
                .or_else(|| detail.roms.iter().find_map(|r| r.matched_file_path.clone()))
                .ok_or_else(|| {
                    AppError::InvalidInput("No verified ROM file found for this game.".to_string())
                })?;
            let profile = if let Some(pid) = profile_id {
                g.get_emulator_profile(pid)?
            } else {
                g.get_default_emulator_profile(detail.game.system_id)?
                    .ok_or_else(|| {
                        AppError::NotFound(
                            "No emulator profile configured for this system yet. Add one in Settings -> Emulators."
                                .to_string(),
                        )
                    })?
            };
            Ok((profile, matched))
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let profile_for_spawn = profile.clone();
    let (mut child, rom_path_display) = tauri::async_runtime::spawn_blocking(move || {
        let rom_path = resolve_rom_launch_path(
            &matched_path,
            profile_for_spawn.extract_archives,
            &launch_cache_dir,
            game_id,
        )?;
        let core_path = profile_for_spawn
            .core_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(Path::new);
        let args = build_launch_args(&profile_for_spawn.args_template, &rom_path, core_path);
        let child = spawn_tracked_process(Path::new(&profile_for_spawn.exe_path), &args)?;
        Ok::<_, AppError>((child, rom_path.display().to_string()))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let launcher_name = profile.name.clone();
    let profile_id_used = profile.id;
    let db_start = state.db.clone();
    let session_id = tauri::async_runtime::spawn_blocking(move || {
        let _ = db_start.write(|g| g.touch_emulator_profile_used(profile_id_used, &now));
        db_start.write(|g| g.start_play_session(game_id, "emulator", &launcher_name, &now))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    tracing::info!(
        game_id,
        session_id,
        emulator = %profile.name,
        rom = %rom_path_display,
        "Launched game via emulator"
    );

    let db_wait = state.db.clone();
    let launcher_wait = profile.name.clone();
    let started_instant = Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = child.wait();
        let duration_secs = started_instant.elapsed().as_secs() as i64;
        let ended_at = now_epoch_string();
        if let Ok((total_play_time_secs, play_count)) = db_wait.write(|g| {
            g.finish_play_session(session_id, game_id, &ended_at, duration_secs)
        }) {
            let _ = app.emit(
                "play-session-ended",
                PlaySessionEndedPayload {
                    game_id,
                    session_id,
                    launcher_name: launcher_wait,
                    duration_secs,
                    total_play_time_secs,
                    play_count,
                },
            );
        }
    });

    Ok(LaunchResult {
        game_id,
        session_id: Some(session_id),
        launcher_name: profile.name,
        launch_kind: "emulator".to_string(),
        tracking_play_time: true,
    })
}

#[tauri::command]
pub async fn launch_game_native_port(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
    port_id: i64,
) -> AppResult<LaunchResult> {
    let db = state.db.clone();
    let spec = tauri::async_runtime::spawn_blocking(move || {
        db.read(|g| g.get_native_port_launch_spec(port_id))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??
    .ok_or_else(|| {
        AppError::NotFound(
            "No local executable or launcher path linked for this native port yet.".to_string(),
        )
    })?;

    let target = Path::new(&spec.path);
    if !target.exists() {
        return Err(AppError::NotFound(format!(
            "Native port path does not exist: {}",
            spec.path
        )));
    }
    if target.is_dir() {
        open_folder(target)?;
        return Ok(LaunchResult {
            game_id,
            session_id: None,
            launcher_name: spec.project_name,
            launch_kind: "native_port".to_string(),
            tracking_play_time: false,
        });
    }

    let args: Vec<String> = spec
        .custom_args
        .as_deref()
        .map(|raw| raw.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default();
    let mut child = spawn_tracked_process(target, &args)?;

    let now = now_epoch_string();
    let db_start = state.db.clone();
    let launcher_name = spec.project_name.clone();
    let session_id = tauri::async_runtime::spawn_blocking(move || {
        db_start.write(|g| g.start_play_session(game_id, "native_port", &launcher_name, &now))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let db_wait = state.db.clone();
    let launcher_wait = spec.project_name.clone();
    let started_instant = Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = child.wait();
        let duration_secs = started_instant.elapsed().as_secs() as i64;
        let ended_at = now_epoch_string();
        if let Ok((total_play_time_secs, play_count)) = db_wait.write(|g| {
            g.finish_play_session(session_id, game_id, &ended_at, duration_secs)
        }) {
            let _ = app.emit(
                "play-session-ended",
                PlaySessionEndedPayload {
                    game_id,
                    session_id,
                    launcher_name: launcher_wait,
                    duration_secs,
                    total_play_time_secs,
                    play_count,
                },
            );
        }
    });

    Ok(LaunchResult {
        game_id,
        session_id: Some(session_id),
        launcher_name: spec.project_name,
        launch_kind: "native_port".to_string(),
        tracking_play_time: true,
    })
}
