use crate::error::{AppError, AppResult};
use crate::services::process::no_window_command;
use crate::services::scanner::formats::verify_chd_file;
use std::fs;
use std::path::{Path, PathBuf};

pub fn convert_to_chd(
    source_path: &Path,
    is_dvd: bool,
    chdman_path: &str,
) -> AppResult<(PathBuf, u64)> {
    if chdman_path.trim().is_empty() || !Path::new(chdman_path).exists() {
        return Err(AppError::ExternalTool(
            "chdman is not installed. Install it from Settings → Companion Tools.".to_string(),
        ));
    }
    if !source_path.is_file() {
        return Err(AppError::NotFound(format!(
            "Source disc file not found: {}",
            source_path.display()
        )));
    }

    let parent = source_path
        .parent()
        .ok_or_else(|| AppError::InvalidInput("Source has no parent directory.".to_string()))?;
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("disc");

    let dest = parent.join(format!("{stem}.chd"));
    let tmp = parent.join(format!("{stem}.tmp.chd"));
    if dest.exists() {
        return Err(AppError::InvalidInput(format!(
            "Target CHD already exists: {}",
            dest.display()
        )));
    }

    let cmd = if is_dvd { "createdvd" } else { "createcd" };
    let output = no_window_command(chdman_path)
        .args([
            cmd,
            "-i",
            &source_path.display().to_string(),
            "-o",
            &tmp.display().to_string(),
        ])
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to invoke chdman: {e}")))?;

    if !output.status.success() {
        let _ = fs::remove_file(&tmp);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::ExternalTool(format!(
            "chdman {cmd} failed: {}",
            stderr.trim()
        )));
    }

    if let Err(e) = verify_chd_file(&tmp, chdman_path) {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::ExternalTool(e));
    }

    fs::rename(&tmp, &dest)?;
    let out_size = fs::metadata(&dest)?.len();
    Ok((dest, out_size))
}
