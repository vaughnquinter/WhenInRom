use crate::db::DbPool;
use crate::error::{AppError, AppResult};
use crate::services::file_ops::ingest::ingest_dropped_paths_with_options;
use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxEventPayload {
    pub folder: String,
    pub paths: Vec<String>,
    pub count: usize,
    pub auto_sorted: bool,
    pub moved_count: usize,
    pub batch_id: Option<i64>,
}

pub fn is_temp_download_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "crdownload" | "part" | "tmp" | "!qb" | "download")
}

pub fn normalize_path_for_compare(path: &str) -> String {
    path.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

pub fn paths_overlap(a: &str, b: &str) -> bool {
    let na = normalize_path_for_compare(a);
    let nb = normalize_path_for_compare(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    na == nb || na.starts_with(&format!("{nb}\\")) || nb.starts_with(&format!("{na}\\"))
}

pub fn validate_inbox_folder_against_library(
    inbox_folder: &str,
    main_rom_folder: &str,
    linked_system_folders: &[String],
) -> AppResult<()> {
    if inbox_folder.trim().is_empty() {
        return Ok(());
    }
    if !main_rom_folder.trim().is_empty() && paths_overlap(inbox_folder, main_rom_folder) {
        return Err(AppError::InvalidInput(
            "Downloads Inbox cannot be the same as, inside, or above your Main ROMs folder. Pick a separate downloads folder (e.g. E:\\Downloads\\ROMs)."
                .to_string(),
        ));
    }
    for folder in linked_system_folders {
        if !folder.trim().is_empty() && paths_overlap(inbox_folder, folder) {
            return Err(AppError::InvalidInput(format!(
                "Downloads Inbox overlaps linked console folder \"{folder}\". Pick a separate downloads folder."
            )));
        }
    }
    Ok(())
}

pub struct InboxWatcherManager {
    debouncer: Mutex<Option<Debouncer<notify::RecommendedWatcher>>>,
    active_folder: Mutex<Option<String>>,
    active_mode: Mutex<String>,
}

impl Default for InboxWatcherManager {
    fn default() -> Self {
        Self {
            debouncer: Mutex::new(None),
            active_folder: Mutex::new(None),
            active_mode: Mutex::new("off".to_string()),
        }
    }
}

impl InboxWatcherManager {
    pub fn configure<F>(
        &self,
        folder: &str,
        mode: &str,
        db_pool: DbPool,
        on_event: F,
    ) -> AppResult<()>
    where
        F: Fn(InboxEventPayload) + Send + Sync + 'static,
    {
        // Stop existing watcher
        if let Ok(mut guard) = self.debouncer.lock() {
            *guard = None;
        }
        if let Ok(mut m) = self.active_mode.lock() {
            *m = mode.to_string();
        }
        if let Ok(mut f) = self.active_folder.lock() {
            *f = if folder.trim().is_empty() {
                None
            } else {
                Some(folder.to_string())
            };
        }

        if mode == "off" || folder.trim().is_empty() {
            return Ok(());
        }
        let watch_path = PathBuf::from(folder);
        if !watch_path.is_dir() {
            return Ok(());
        }

        let mode_owned = mode.to_string();
        let folder_owned = folder.to_string();
        let cb = Arc::new(on_event);
        let mut debouncer = new_debouncer(
            Duration::from_secs(2),
            move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                let mut paths: Vec<String> = Vec::new();
                for ev in events {
                    if ev.path.is_file() && !is_temp_download_file(&ev.path) {
                        let s = ev.path.display().to_string();
                        if !paths.contains(&s) {
                            paths.push(s);
                        }
                    }
                }
                if paths.is_empty() {
                    return;
                }
                if mode_owned == "auto_sort" {
                    let cancel = AtomicBool::new(false);
                    if let Ok(ingest_res) =
                        ingest_dropped_paths_with_options(&db_pool, paths.clone(), &cancel, true, |_| {})
                    {
                        cb(InboxEventPayload {
                            folder: folder_owned.clone(),
                            paths,
                            count: ingest_res.total_files,
                            auto_sorted: true,
                            moved_count: ingest_res.moved_count,
                            batch_id: ingest_res.batch_id,
                        });
                    }
                } else {
                    cb(InboxEventPayload {
                        folder: folder_owned.clone(),
                        count: paths.len(),
                        paths,
                        auto_sorted: false,
                        moved_count: 0,
                        batch_id: None,
                    });
                }
            },
        )
        .map_err(|e| crate::error::AppError::Internal(format!("Inbox watcher error: {e}")))?;

        debouncer
            .watcher()
            .watch(&watch_path, RecursiveMode::NonRecursive)
            .map_err(|e| crate::error::AppError::Internal(format!("Watch error: {e}")))?;

        if let Ok(mut guard) = self.debouncer.lock() {
            *guard = Some(debouncer);
        }
        Ok(())
    }

    pub fn status(&self) -> (Option<String>, String) {
        let folder = self.active_folder.lock().ok().and_then(|g| g.clone());
        let mode = self
            .active_mode
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_else(|| "off".to_string());
        (folder, mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_temp_download_extensions() {
        assert!(is_temp_download_file(Path::new("game.zip.crdownload")));
        assert!(is_temp_download_file(Path::new("game.part")));
        assert!(is_temp_download_file(Path::new("game.tmp")));
        assert!(!is_temp_download_file(Path::new("game.sfc")));
        assert!(!is_temp_download_file(Path::new("game.chd")));
    }

    #[test]
    fn allows_separate_and_prefix_similar_inbox_folders() {
        let linked = vec![r"E:\ROMs\SNES".to_string(), r"E:\ROMs\NES".to_string()];
        assert!(validate_inbox_folder_against_library(
            r"E:\Downloads\ROMs",
            r"E:\ROMs",
            &linked
        )
        .is_ok());
        assert!(validate_inbox_folder_against_library(
            r"E:\ROMs_Inbox",
            r"E:\ROMs",
            &linked
        )
        .is_ok());
    }

    #[test]
    fn rejects_overlapping_inbox_folders() {
        let linked = vec![r"E:\Games\ROMs\SNES".to_string()];
        assert!(validate_inbox_folder_against_library(
            r"e:/games/roms/",
            r"E:\Games\ROMs",
            &linked
        )
        .is_err());
        assert!(validate_inbox_folder_against_library(
            r"E:\Games\ROMs\Inbox",
            r"E:\Games\ROMs",
            &linked
        )
        .is_err());
        assert!(validate_inbox_folder_against_library(
            r"E:\Games\ROMs\SNES\New",
            r"",
            &linked
        )
        .is_err());
        assert!(validate_inbox_folder_against_library(
            r"E:\",
            r"E:\Games\ROMs",
            &linked
        )
        .is_err());
        assert!(validate_inbox_folder_against_library(
            r"E:\Games",
            r"E:\Games\ROMs",
            &linked
        )
        .is_err());
    }
}
