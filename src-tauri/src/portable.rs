use crate::error::AppResult;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct PortablePaths {
    pub data_dir: PathBuf,
    pub dats_dir: PathBuf,
    pub tools_dir: PathBuf,
    pub media_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub db_path: PathBuf,
    pub webview_dir: PathBuf,
    pub window_state_path: PathBuf,
    pub roms_dir: PathBuf,
}

impl PortablePaths {
    pub fn is_portable_mode(&self) -> bool {
        is_portable_mode_detected()
    }

    pub fn portable_root(&self) -> PathBuf {
        self.data_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(resolve_portable_root)
    }

    pub fn detect() -> Self {
        let root = resolve_portable_root();
        let data_dir = root.join("data");
        let roms_dir = if is_portable_mode_detected() {
            root.join("ROMs")
        } else {
            default_installed_roms_dir(&root)
        };
        Self {
            dats_dir: data_dir.join("dats"),
            tools_dir: data_dir.join("tools"),
            media_dir: data_dir.join("media"),
            logs_dir: data_dir.join("logs"),
            db_path: data_dir.join("wheninrom.db"),
            webview_dir: data_dir.join("webview"),
            window_state_path: data_dir.join("window-state.json"),
            roms_dir,
            data_dir,
        }
    }

    pub fn ensure_dirs(&self) -> AppResult<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.dats_dir)?;
        std::fs::create_dir_all(&self.tools_dir)?;
        std::fs::create_dir_all(&self.media_dir)?;
        std::fs::create_dir_all(&self.logs_dir)?;
        std::fs::create_dir_all(&self.webview_dir)?;
        Ok(())
    }

    pub fn configure_webview_env(&self) {
        #[cfg(target_os = "windows")]
        {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &self.webview_dir);
        }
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

pub fn is_portable_mode_detected() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let has_marker = exe_dir.join("portable.mode").is_file();
            #[cfg(target_os = "windows")]
            {
                let pf_dirs: Vec<String> = ["PROGRAMFILES", "PROGRAMFILES(X86)", "ProgramW6432"]
                    .iter()
                    .filter_map(|k| std::env::var(k).ok())
                    .collect();
                let local_app_data = std::env::var("LOCALAPPDATA").ok();
                return is_portable_mode_for_dir(
                    exe_dir,
                    has_marker,
                    &pf_dirs,
                    local_app_data.as_deref(),
                );
            }
            #[cfg(target_os = "macos")]
            {
                return is_portable_mode_for_unix(exe_dir, has_marker, true, None);
            }
            #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
            {
                let appimage = std::env::var("APPIMAGE").ok();
                return is_portable_mode_for_unix(exe_dir, has_marker, false, appimage.as_deref());
            }
        }
    }
    true
}

#[cfg(any(target_os = "windows", test))]
fn is_portable_mode_for_dir(
    exe_dir: &Path,
    has_portable_marker: bool,
    program_files_dirs: &[String],
    local_app_data: Option<&str>,
) -> bool {
    if is_dev_target_exe(exe_dir) || has_portable_marker {
        return true;
    }
    if is_inside_any_prefix(exe_dir, program_files_dirs) {
        return false;
    }
    if let Some(local) = local_app_data {
        if is_inside_any_prefix(exe_dir, &[local.to_string()]) {
            return false;
        }
    }
    true
}

#[cfg(any(not(target_os = "windows"), test))]
fn is_portable_mode_for_unix(
    exe_dir: &Path,
    has_portable_marker: bool,
    is_macos: bool,
    appimage_env: Option<&str>,
) -> bool {
    if is_dev_target_exe(exe_dir) {
        return true;
    }
    if is_macos {
        let lower = exe_dir.to_string_lossy().to_ascii_lowercase();
        if lower.contains(".app/contents/macos") {
            return false;
        }
        return has_portable_marker;
    }
    if appimage_env.is_some_and(|v| !v.trim().is_empty()) {
        return false;
    }
    let dir_str = exe_dir.to_string_lossy();
    if dir_str.starts_with("/tmp/.mount_")
        || dir_str == "/usr"
        || dir_str.starts_with("/usr/")
        || dir_str == "/opt"
        || dir_str.starts_with("/opt/")
        || dir_str == "/app"
        || dir_str.starts_with("/app/")
    {
        return false;
    }
    has_portable_marker
}

fn default_installed_roms_dir(fallback_root: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.trim().is_empty() {
                return PathBuf::from(profile)
                    .join("Documents")
                    .join("WhenInRom")
                    .join("ROMs");
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join("Documents")
                    .join("WhenInRom")
                    .join("ROMs");
            }
        }
    }
    fallback_root.join("ROMs")
}

fn is_dev_target_exe(exe_dir: &Path) -> bool {
    if let Some(target_dir) = exe_dir.parent() {
        if target_dir.file_name().and_then(|s| s.to_str()) == Some("target") {
            if let Some(src_tauri_dir) = target_dir.parent() {
                if src_tauri_dir.file_name().and_then(|s| s.to_str()) == Some("src-tauri") {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(any(target_os = "windows", test))]
fn is_inside_any_prefix(dir: &Path, prefixes: &[String]) -> bool {
    let lower = dir
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    for raw in prefixes {
        let prefix = raw
            .trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        if prefix.is_empty() {
            continue;
        }
        if lower == prefix || lower.starts_with(&format!("{prefix}\\")) {
            return true;
        }
    }
    false
}

pub fn resolve_portable_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if is_dev_target_exe(exe_dir) {
                if let Some(project_root) = exe_dir
                    .parent()
                    .and_then(Path::parent)
                    .and_then(Path::parent)
                {
                    return project_root.to_path_buf();
                }
            }
            let has_marker = exe_dir.join("portable.mode").is_file();
            #[cfg(target_os = "windows")]
            {
                let pf_dirs: Vec<String> = ["PROGRAMFILES", "PROGRAMFILES(X86)", "ProgramW6432"]
                    .iter()
                    .filter_map(|k| std::env::var(k).ok())
                    .collect();
                let local_app_data = std::env::var("LOCALAPPDATA").ok();
                if !is_portable_mode_for_dir(
                    exe_dir,
                    has_marker,
                    &pf_dirs,
                    local_app_data.as_deref(),
                ) {
                    if let Some(local) = local_app_data {
                        if !local.trim().is_empty() {
                            return PathBuf::from(local).join("WhenInRom");
                        }
                    }
                }
            }
            #[cfg(target_os = "macos")]
            {
                if !is_portable_mode_for_unix(exe_dir, has_marker, true, None) {
                    if let Ok(home) = std::env::var("HOME") {
                        if !home.trim().is_empty() {
                            return PathBuf::from(home)
                                .join("Library")
                                .join("Application Support")
                                .join("WhenInRom");
                        }
                    }
                }
            }
            #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
            {
                let appimage = std::env::var("APPIMAGE").ok();
                if !is_portable_mode_for_unix(exe_dir, has_marker, false, appimage.as_deref()) {
                    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                        if !xdg.trim().is_empty() {
                            return PathBuf::from(xdg).join("WhenInRom");
                        }
                    }
                    if let Ok(home) = std::env::var("HOME") {
                        if !home.trim().is_empty() {
                            return PathBuf::from(home)
                                .join(".local")
                                .join("share")
                                .join("WhenInRom");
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
    let data_tools = root.join("data").join("tools");
    for name in candidates {
        let in_data_tools = data_tools.join(name);
        if in_data_tools.exists() {
            return in_data_tools.display().to_string();
        }
        let in_tools = root.join("tools").join(name);
        if in_tools.exists() {
            return in_tools.display().to_string();
        }
        let next_to_exe = root.join(name);
        if next_to_exe.exists() {
            return next_to_exe.display().to_string();
        }
    }
    if let Some(found) = crate::services::platform::find_in_path(candidates) {
        return found.display().to_string();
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
    if let Some(file_name) = stored.rsplit(['\\', '/']).next().filter(|s| !s.is_empty()) {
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

    tracing::info!(
        from = %legacy_dir.display(),
        to = %data_dir.display(),
        "Migrated existing data directory"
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

    #[test]
    fn detects_portable_vs_installed_modes() {
        let pf = vec![
            r"C:\Program Files".to_string(),
            r"C:\Program Files (x86)".to_string(),
        ];
        let local = Some(r"C:\Users\Alice\AppData\Local");

        assert!(is_portable_mode_for_dir(
            Path::new(r"E:\Projects\WhenInRom\src-tauri\target\debug"),
            false,
            &pf,
            local
        ));
        assert!(is_portable_mode_for_dir(
            Path::new(r"C:\Users\Alice\AppData\Local\WhenInRom"),
            true,
            &pf,
            local
        ));
        assert!(!is_portable_mode_for_dir(
            Path::new(r"C:\Program Files\WhenInRom"),
            false,
            &pf,
            local
        ));
        assert!(!is_portable_mode_for_dir(
            Path::new(r"C:\Users\Alice\AppData\Local\WhenInRom"),
            false,
            &pf,
            local
        ));
        assert!(is_portable_mode_for_dir(
            Path::new(r"D:\Portable\WhenInRom"),
            false,
            &pf,
            local
        ));
    }

    #[test]
    fn detects_portable_vs_installed_modes_on_unix() {
        assert!(is_portable_mode_for_unix(
            Path::new("/home/dev/WhenInRom/src-tauri/target/debug"),
            false,
            false,
            None
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/Applications/WhenInRom.app/Contents/MacOS"),
            false,
            true,
            None
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/Applications/WhenInRom.app/Contents/MacOS"),
            true,
            true,
            None
        ));
        assert!(is_portable_mode_for_unix(
            Path::new("/Volumes/USB/WhenInRom"),
            true,
            true,
            None
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/home/alice/Applications"),
            true,
            false,
            Some("/home/alice/Applications/WhenInRom.AppImage")
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/tmp/.mount_WhenIn123/usr/bin"),
            true,
            false,
            None
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/usr/bin"),
            false,
            false,
            None
        ));
        assert!(!is_portable_mode_for_unix(
            Path::new("/home/alice/wheninrom"),
            false,
            false,
            None
        ));
        assert!(is_portable_mode_for_unix(
            Path::new("/home/alice/wheninrom"),
            true,
            false,
            None
        ));
    }
}
