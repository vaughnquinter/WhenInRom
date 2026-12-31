use crate::db::DbPool;
use crate::portable::PortablePaths;
use crate::services::file_ops::ingest::CachedIngestPlan;
use crate::services::inbox_watcher::InboxWatcherManager;
use crate::services::jobs::JobManager;
use crate::window_state::WindowState;
use std::sync::{Arc, Mutex};

pub struct AppState {
    pub db: DbPool,
    pub paths: PortablePaths,
    pub window_state: Arc<Mutex<WindowState>>,
    pub window_state_has_pos: Arc<Mutex<bool>>,
    pub jobs: Arc<JobManager>,
    pub inbox: Arc<InboxWatcherManager>,
    pub pending_ingest: Arc<Mutex<Option<CachedIngestPlan>>>,
}
