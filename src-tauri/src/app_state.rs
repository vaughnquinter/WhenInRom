use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::portable::PortablePaths;
use crate::window_state::WindowState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct OperationGuard {
    active: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
}

impl OperationGuard {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }
}

impl Drop for OperationGuard {
    fn drop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
    }
}

pub struct OperationCoordinator {
    scan_active: Arc<AtomicBool>,
    scan_cancel: Arc<AtomicBool>,
    ingest_active: Arc<AtomicBool>,
    ingest_cancel: Arc<AtomicBool>,
}

impl Default for OperationCoordinator {
    fn default() -> Self {
        Self {
            scan_active: Arc::new(AtomicBool::new(false)),
            scan_cancel: Arc::new(AtomicBool::new(false)),
            ingest_active: Arc::new(AtomicBool::new(false)),
            ingest_cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl OperationCoordinator {
    pub fn begin_scan(&self) -> AppResult<OperationGuard> {
        if self
            .scan_active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::InvalidInput(
                "A scan or DAT operation is already in progress.".to_string(),
            ));
        }
        self.scan_cancel.store(false, Ordering::SeqCst);
        Ok(OperationGuard {
            active: Arc::clone(&self.scan_active),
            cancel_flag: Arc::clone(&self.scan_cancel),
        })
    }

    pub fn begin_ingest(&self) -> AppResult<OperationGuard> {
        if self
            .ingest_active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::InvalidInput(
                "A drag-and-drop ingest operation is already in progress.".to_string(),
            ));
        }
        self.ingest_cancel.store(false, Ordering::SeqCst);
        Ok(OperationGuard {
            active: Arc::clone(&self.ingest_active),
            cancel_flag: Arc::clone(&self.ingest_cancel),
        })
    }

    pub fn cancel_all(&self) {
        self.scan_cancel.store(true, Ordering::SeqCst);
        self.ingest_cancel.store(true, Ordering::SeqCst);
    }
}

pub struct AppState {
    pub db: Arc<Mutex<Database>>,
    pub paths: PortablePaths,
    pub window_state: Arc<Mutex<WindowState>>,
    pub window_state_has_pos: Arc<Mutex<bool>>,
    pub ops: Arc<OperationCoordinator>,
}
