use crate::error::AppResult;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct PortablePaths {
    pub data_dir: PathBuf,
    pub dats_dir: PathBuf,
    pub db_path: PathBuf,
    pub webview_dir: PathBuf,
    pub window_state_path: PathBuf,
    pub roms_dir: PathBuf,
}

impl PortablePaths {
    pub fn detect() -> Self {
        let root = resolve_portable_root();
        let data_dir = root.join("data");
        Self {
            dats_dir: data_dir.join("dats"),
            db_path: data_dir.join("wheninrom.db"),
            webview_dir: data_dir.join("webview"),
            window_state_path: data_dir.join("window-state.json"),
            roms_dir: root.join("ROMs"),
            data_dir,
        }
    }

    pub fn ensure_dirs(&self) -> AppResult<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.dats_dir)?;
        std::fs::create_dir_all(&self.webview_dir)?;
        Ok(())
    }

    pub fn configure_webview_env(&self) {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &self.webview_dir);
    }

    pub fn migrate_legacy_db_files(&self) {
        if self.db_path.exists() || !self.data_dir.join("romulation.db").exists() {
            return;
        }
        for (old_name, new_name) in [
            ("romulation.db", "wheninrom.db"),
            ("romulation.db-wal", "wheninrom.db-wal"),
            ("romulation.db-shm", "wheninrom.db-shm"),
        ] {
            let old_path = self.data_dir.join(old_name);
            if old_path.is_file() {
                let _ = std::fs::rename(&old_path, self.data_dir.join(new_name));
            }
        }
    }
}

pub fn resolve_portable_root() -> PathBuf {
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

pub fn resolve_tool_path(configured: &str, candidates: &[&str]) -> String {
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

pub fn format_stored_dat_path(dats_dir: &Path, dat_path: &Path) -> String {
    if dat_path.starts_with(dats_dir) {
        if let Some(file_name) = dat_path.file_name().and_then(|s| s.to_str()) {
            return format!("dats/{}", file_name);
        }
    }
    dat_path.display().to_string()
}

pub fn resolve_dat_path(dats_dir: &Path, stored: &str) -> PathBuf {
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

pub fn migrate_legacy_app_data(legacy_dir: &Path, data_dir: &Path, dats_dir: &Path) {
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

pub fn now_epoch_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_resolves_portable_dat_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let dats_dir = tmp.path().join("dats");
        std::fs::create_dir_all(&dats_dir).unwrap();
        let inside = dats_dir.join("Nintendo - SNES.dat");
        std::fs::write(&inside, "test").unwrap();

        let stored = format_stored_dat_path(&dats_dir, &inside);
        assert_eq!(stored, "dats/Nintendo - SNES.dat");
        assert_eq!(resolve_dat_path(&dats_dir, &stored), inside);
        assert_eq!(
            resolve_dat_path(&dats_dir, "C:\\old\\path\\Nintendo - SNES.dat"),
            inside
        );
    }
}
