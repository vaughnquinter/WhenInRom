use crate::error::{AppError, AppResult};
use crate::services::process::no_window_command;
use std::path::Path;

#[cfg(target_os = "windows")]
use std::process::Command;

pub fn executable_name(base: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        if base.to_ascii_lowercase().ends_with(".exe") {
            base.to_string()
        } else {
            format!("{base}.exe")
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        base.to_string()
    }
}

pub fn reveal_in_file_manager(raw_path: &str) -> AppResult<()> {
    let clean_path = raw_path.split(" :: ").next().unwrap_or(raw_path).trim();
    if clean_path.is_empty() || clean_path.starts_with('-') {
        return Err(AppError::InvalidInput(
            "Invalid path for file manager.".to_string(),
        ));
    }
    if !Path::new(clean_path).exists() {
        return Err(AppError::NotFound(format!(
            "Target path does not exist: {}",
            clean_path
        )));
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .args(["/select,", clean_path])
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open Explorer: {}", e)))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        no_window_command("open")
            .args(["-R", clean_path])
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open Finder: {}", e)))?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let parent = Path::new(clean_path)
            .parent()
            .unwrap_or_else(|| Path::new("."));
        no_window_command("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open file manager: {}", e)))?;
        Ok(())
    }
}

pub fn open_folder(dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open folder: {}", e)))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        no_window_command("open")
            .arg(dir)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open folder: {}", e)))?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        no_window_command("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open folder: {}", e)))?;
        Ok(())
    }
}

/// Moves a file or directory to the OS Recycle Bin / Trash.
/// Never performs permanent deletion (`fs::remove_file`).
pub fn move_to_trash(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "File does not exist: {}",
            path.display()
        )));
    }
    trash::delete(path)
        .map_err(|e| AppError::Io(std::io::Error::other(format!("Recycle Bin error: {e}"))))
}

pub fn available_disk_space(path: &Path) -> AppResult<u64> {
    let target = if path.exists() {
        path
    } else {
        path.parent().unwrap_or_else(|| Path::new("."))
    };
    fs4::available_space(target).map_err(AppError::Io)
}

/// Searches `PATH` for the first matching executable name.
pub fn find_in_path(names: &[&str]) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Returns OS-standard user application data/config directories for launcher auto-detection.
pub fn user_data_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE"] {
            if let Ok(val) = std::env::var(key) {
                if !val.trim().is_empty() {
                    dirs.push(std::path::PathBuf::from(val));
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                let h = std::path::PathBuf::from(home);
                dirs.push(h.join("Library").join("Application Support"));
                dirs.push(h);
            }
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                dirs.push(std::path::PathBuf::from(xdg));
            }
        }
        if let Ok(xdg_cfg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg_cfg.trim().is_empty() {
                dirs.push(std::path::PathBuf::from(xdg_cfg));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                let h = std::path::PathBuf::from(home);
                dirs.push(h.join(".local").join("share"));
                dirs.push(h.join(".config"));
                dirs.push(h);
            }
        }
    }
    dirs
}

/// Helper to spawn a headless tool probe without flashing a console window.
pub fn probe_tool_version(path: &Path, args: &[&str]) -> Option<String> {
    let program = path.to_str()?;
    let output = no_window_command(program).args(args).output().ok()?;
    let combined = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).to_string()
    };
    combined
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.chars().take(80).collect())
}
