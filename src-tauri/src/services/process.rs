use crate::error::{AppError, AppResult};
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn no_window_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn reveal_in_explorer(raw_path: &str) -> AppResult<()> {
    let clean_path = raw_path.split(" :: ").next().unwrap_or(raw_path).trim();
    if clean_path.is_empty() || clean_path.starts_with('-') || clean_path.starts_with('/') {
        return Err(AppError::InvalidInput("Invalid path for Explorer.".to_string()));
    }
    if !Path::new(clean_path).exists() {
        return Err(AppError::NotFound(format!(
            "Target path does not exist: {}",
            clean_path
        )));
    }
    Command::new("explorer.exe")
        .args(["/select,", clean_path])
        .spawn()
        .map_err(|e| AppError::ExternalTool(format!("Failed to open Explorer: {}", e)))?;
    Ok(())
}

pub fn open_folder_in_explorer(dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dir)?;
    Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .map_err(|e| AppError::ExternalTool(format!("Failed to open folder: {}", e)))?;
    Ok(())
}
