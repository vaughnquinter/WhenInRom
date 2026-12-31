use crate::error::{AppError, AppResult};
use crate::portable::now_epoch_string;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Scan,
    DatRefresh,
    DropIngest,
    Convert,
    MediaFetch,
    MetadataFetch,
    RaSync,
    PortSync,
    ToolInstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Cancelled,
    Failed,
}

impl JobStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSnapshot {
    pub id: String,
    pub kind: JobKind,
    pub title: String,
    pub phase: String,
    pub status: JobStatus,
    pub current: usize,
    pub total: usize,
    pub bytes_current: u64,
    pub bytes_total: u64,
    pub current_item: String,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub undo_batch_id: Option<i64>,
    pub cancellable: bool,
}

type JobEventEmitter = Arc<dyn Fn(JobSnapshot) + Send + Sync>;

struct JobEntry {
    snapshot: JobSnapshot,
    cancel_flag: Arc<AtomicBool>,
}

struct JobManagerInner {
    next_id: u64,
    jobs: Vec<JobEntry>,
    emitter: Option<JobEventEmitter>,
}

pub struct JobManager {
    inner: Arc<Mutex<JobManagerInner>>,
}

impl Default for JobManager {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(JobManagerInner {
                next_id: 1,
                jobs: Vec::new(),
                emitter: None,
            })),
        }
    }
}

impl JobManager {
    pub fn set_emitter(&self, emitter: JobEventEmitter) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.emitter = Some(emitter);
        }
    }

    pub fn begin_job(&self, kind: JobKind, title: impl Into<String>, exclusive: bool) -> AppResult<JobHandle> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|e| AppError::Internal(format!("Job manager lock poisoned: {e}")))?;

        if exclusive
            && guard
                .jobs
                .iter()
                .any(|j| j.snapshot.kind == kind && j.snapshot.status == JobStatus::Running)
        {
            return Err(AppError::InvalidInput(format!(
                "A {} operation is already in progress.",
                match kind {
                    JobKind::Scan => "scan",
                    JobKind::DatRefresh => "DAT refresh",
                    JobKind::DropIngest => "drop & sort ingest",
                    JobKind::Convert => "conversion",
                    JobKind::MediaFetch => "artwork fetch",
                    JobKind::MetadataFetch => "metadata fetch",
                    JobKind::RaSync => "RetroAchievements sync",
                    JobKind::PortSync => "native port sync",
                    JobKind::ToolInstall => "tool install",
                }
            )));
        }

        let id = format!("job-{}", guard.next_id);
        guard.next_id += 1;
        let now = now_epoch_string();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let snapshot = JobSnapshot {
            id: id.clone(),
            kind,
            title: title.into(),
            phase: "starting".to_string(),
            status: JobStatus::Running,
            current: 0,
            total: 0,
            bytes_current: 0,
            bytes_total: 0,
            current_item: String::new(),
            error: None,
            created_at: now.clone(),
            updated_at: now,
            undo_batch_id: None,
            cancellable: true,
        };
        guard.jobs.push(JobEntry {
            snapshot: snapshot.clone(),
            cancel_flag: Arc::clone(&cancel_flag),
        });
        trim_history(&mut guard.jobs);
        let emitter = guard.emitter.clone();
        drop(guard);

        if let Some(cb) = emitter {
            cb(snapshot);
        }

        Ok(JobHandle {
            id,
            cancel_flag,
            inner: Arc::clone(&self.inner),
            finished: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn list_jobs(&self) -> Vec<JobSnapshot> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        guard.jobs.iter().rev().map(|j| j.snapshot.clone()).collect()
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        let Ok(guard) = self.inner.lock() else {
            return false;
        };
        if let Some(entry) = guard.jobs.iter().find(|j| j.snapshot.id == job_id) {
            entry.cancel_flag.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }

    pub fn cancel_all(&self) {
        if let Ok(guard) = self.inner.lock() {
            for entry in &guard.jobs {
                if entry.snapshot.status == JobStatus::Running {
                    entry.cancel_flag.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    pub fn clear_completed(&self) -> usize {
        let Ok(mut guard) = self.inner.lock() else {
            return 0;
        };
        let before = guard.jobs.len();
        guard.jobs.retain(|j| !j.snapshot.status.is_terminal());
        before.saturating_sub(guard.jobs.len())
    }
}

fn trim_history(jobs: &mut Vec<JobEntry>) {
    const MAX_JOBS: usize = 50;
    if jobs.len() <= MAX_JOBS {
        return;
    }
    let mut excess = jobs.len() - MAX_JOBS;
    let mut i = 0;
    while i < jobs.len() && excess > 0 {
        if jobs[i].snapshot.status.is_terminal() {
            jobs.remove(i);
            excess -= 1;
        } else {
            i += 1;
        }
    }
}

#[derive(Clone)]
pub struct JobHandle {
    id: String,
    cancel_flag: Arc<AtomicBool>,
    inner: Arc<Mutex<JobManagerInner>>,
    finished: Arc<AtomicBool>,
}

impl JobHandle {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    pub fn update_progress(
        &self,
        phase: impl Into<String>,
        current: usize,
        total: usize,
        current_item: impl Into<String>,
    ) {
        self.update_full(phase, current, total, 0, 0, current_item);
    }

    pub fn update_full(
        &self,
        phase: impl Into<String>,
        current: usize,
        total: usize,
        bytes_current: u64,
        bytes_total: u64,
        current_item: impl Into<String>,
    ) {
        let (snap_opt, emitter) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let Some(entry) = guard.jobs.iter_mut().find(|j| j.snapshot.id == self.id) else {
                return;
            };
            if entry.snapshot.status.is_terminal() {
                return;
            }
            entry.snapshot.phase = phase.into();
            entry.snapshot.current = current;
            entry.snapshot.total = total;
            entry.snapshot.bytes_current = bytes_current;
            entry.snapshot.bytes_total = bytes_total;
            entry.snapshot.current_item = current_item.into();
            entry.snapshot.updated_at = now_epoch_string();
            (Some(entry.snapshot.clone()), guard.emitter.clone())
        };
        if let (Some(snap), Some(cb)) = (snap_opt, emitter) {
            cb(snap);
        }
    }

    pub fn complete(&self, phase: impl Into<String>, undo_batch_id: Option<i64>) {
        self.finish(JobStatus::Completed, phase.into(), None, undo_batch_id);
    }

    pub fn fail(&self, err: &AppError) {
        if matches!(err, AppError::Cancelled(_)) || self.is_cancelled() {
            self.finish(JobStatus::Cancelled, "cancelled".to_string(), Some(err.to_string()), None);
        } else {
            self.finish(JobStatus::Failed, "failed".to_string(), Some(err.to_string()), None);
        }
    }

    fn finish(
        &self,
        status: JobStatus,
        phase: String,
        error: Option<String>,
        undo_batch_id: Option<i64>,
    ) {
        if self.finished.swap(true, Ordering::SeqCst) {
            return;
        }
        let (snap_opt, emitter) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let Some(entry) = guard.jobs.iter_mut().find(|j| j.snapshot.id == self.id) else {
                return;
            };
            entry.snapshot.status = status;
            entry.snapshot.phase = phase;
            entry.snapshot.error = error;
            entry.snapshot.undo_batch_id = undo_batch_id;
            entry.snapshot.cancellable = false;
            entry.snapshot.updated_at = now_epoch_string();
            (Some(entry.snapshot.clone()), guard.emitter.clone())
        };
        if let (Some(snap), Some(cb)) = (snap_opt, emitter) {
            cb(snap);
        }
    }
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        // Only finalize when the last clone of JobHandle drops without explicit completion
        if Arc::strong_count(&self.finished) == 1 && !self.finished.load(Ordering::SeqCst) {
            if self.is_cancelled() {
                self.finish(
                    JobStatus::Cancelled,
                    "cancelled".to_string(),
                    Some("Operation cancelled.".to_string()),
                    None,
                );
            } else {
                self.finish(JobStatus::Completed, "done".to_string(), None, None);
            }
        }
    }
}

#[allow(dead_code)]
pub fn summarize_jobs_by_kind(jobs: &[JobSnapshot]) -> HashMap<JobKind, usize> {
    let mut map = HashMap::new();
    for j in jobs {
        *map.entry(j.kind).or_insert(0) += 1;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_manager_tracks_lifecycle_and_cancellation() {
        let mgr = JobManager::default();
        let events = Arc::new(Mutex::new(Vec::<JobSnapshot>::new()));
        let events_cb = Arc::clone(&events);
        mgr.set_emitter(Arc::new(move |snap| {
            events_cb.lock().unwrap().push(snap);
        }));

        let handle = mgr.begin_job(JobKind::Scan, "Scanning SNES", true).unwrap();
        assert!(mgr.begin_job(JobKind::Scan, "Duplicate scan", true).is_err());

        handle.update_progress("hashing", 5, 10, "ct.sfc");
        assert!(mgr.cancel_job(handle.id()));
        assert!(handle.is_cancelled());
        handle.complete("done", Some(42));

        let jobs = mgr.list_jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].status, JobStatus::Completed);
        assert_eq!(jobs[0].undo_batch_id, Some(42));
        assert!(events.lock().unwrap().len() >= 3);

        assert_eq!(mgr.clear_completed(), 1);
        assert!(mgr.list_jobs().is_empty());
    }
}
