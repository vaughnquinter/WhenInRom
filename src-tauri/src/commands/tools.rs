use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::jobs::JobKind;
use crate::services::tool_manager::{
    get_tool_statuses as inspect_tools, install_tool_async, ToolStatusView,
};
use tauri::State;

#[tauri::command]
pub async fn get_tool_statuses(state: State<'_, AppState>) -> AppResult<Vec<ToolStatusView>> {
    let db = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = db.read(|guard| guard.get_settings())?;
        Ok(inspect_tools(&tools_dir, &settings))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn install_tool(
    state: State<'_, AppState>,
    tool_id: String,
) -> AppResult<Vec<ToolStatusView>> {
    let handle = state
        .jobs
        .begin_job(JobKind::ToolInstall, format!("Installing {tool_id}"), false)?;
    let cancel_flag = handle.cancel_flag();
    let tools_dir = state.paths.tools_dir.clone();
    let handle_cb = handle.clone();

    let res = install_tool_async(&tools_dir, &tool_id, &cancel_flag, |phase, cur, total| {
        handle_cb.update_full(phase, cur as usize, total as usize, cur, total, &tool_id);
    })
    .await;

    match res {
        Ok(exe_path) => {
            let db = state.db.clone();
            let exe_str = exe_path.display().to_string();
            let tid = tool_id.clone();
            let statuses = tauri::async_runtime::spawn_blocking(move || {
                db.write(|guard| {
                    let mut settings = guard.get_settings()?;
                    match tid.as_str() {
                        "chdman" => settings.chdman_path = exe_str,
                        "dolphin_tool" => settings.dolphin_tool_path = exe_str,
                        _ => {}
                    }
                    guard.save_settings(&settings)?;
                    Ok(inspect_tools(&tools_dir, &settings))
                })
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
            handle.complete("installed", None);
            Ok(statuses)
        }
        Err(e) => {
            handle.fail(&e);
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn verify_tool(
    state: State<'_, AppState>,
    tool_id: String,
) -> AppResult<ToolStatusView> {
    let db = state.db.clone();
    let tools_dir = state.paths.tools_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = db.read(|guard| guard.get_settings())?;
        let all = inspect_tools(&tools_dir, &settings);
        all.into_iter()
            .find(|t| t.id == tool_id)
            .ok_or_else(|| AppError::NotFound(format!("Unknown tool: {tool_id}")))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}
