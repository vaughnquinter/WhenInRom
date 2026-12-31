use crate::app_state::AppState;
use crate::services::jobs::JobSnapshot;
use tauri::State;

#[tauri::command]
pub fn get_jobs(state: State<'_, AppState>) -> Vec<JobSnapshot> {
    state.jobs.list_jobs()
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>, job_id: String) -> bool {
    state.jobs.cancel_job(&job_id)
}

#[tauri::command]
pub fn clear_completed_jobs(state: State<'_, AppState>) -> usize {
    state.jobs.clear_completed()
}
