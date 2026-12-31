use crate::error::{AppError, AppResult};
use crate::services::process::no_window_command;
use crate::services::scanner::formats::verify_rvz_file;
use std::fs;
use std::path::{Path, PathBuf};

pub fn convert_to_rvz(source_path: &Path, dolphin_tool_path: &str) -> AppResult<(PathBuf, u64)> {
    if dolphin_tool_path.trim().is_empty() || !Path::new(dolphin_tool_path).exists() {
        return Err(AppError::ExternalTool(
            "DolphinTool is not installed. Install it from Settings → Companion Tools.".to_string(),
        ));
    }
    if !source_path.is_file() {
        return Err(AppError::NotFound(format!(
            "Source image not found: {}",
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

    let dest = parent.join(format!("{stem}.rvz"));
    let tmp = parent.join(format!("{stem}.tmp.rvz"));
    if dest.exists() {
        return Err(AppError::InvalidInput(format!(
            "Target RVZ already exists: {}",
            dest.display()
        )));
    }

    let output = no_window_command(dolphin_tool_path)
        .args([
            "convert",
            "-i",
            &source_path.display().to_string(),
            "-o",
            &tmp.display().to_string(),
            "-f",
            "rvz",
            "-c",
            "zstd",
            "-l",
            "5",
            "-b",
            "131072",
        ])
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to invoke DolphinTool: {e}")))?;

    if !output.status.success() {
        let _ = fs::remove_file(&tmp);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::ExternalTool(format!(
            "DolphinTool convert failed: {}",
            stderr.trim()
        )));
    }

    if let Err(e) = verify_rvz_file(&tmp, dolphin_tool_path) {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::ExternalTool(e));
    }

    fs::rename(&tmp, &dest)?;
    let out_size = fs::metadata(&dest)?.len();
    Ok((dest, out_size))
}
