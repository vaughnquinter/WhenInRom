use crate::error::{AppError, AppResult};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::CatalogEntry;
use crate::services::process::no_window_command;
use std::path::{Path, PathBuf};

pub fn ensure_dat_downloaded(
    dats_dir: &Path,
    entry: &CatalogEntry,
    force_refresh: bool,
) -> AppResult<PathBuf> {
    std::fs::create_dir_all(dats_dir)?;
    let dest = dats_dir.join(entry.file_name);
    if !force_refresh && dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(dest);
    }

    let tmp_dest = dats_dir.join(format!("{}.part", entry.file_name));
    let output = no_window_command("curl.exe")
        .args([
            "-fsSL",
            "--connect-timeout",
            "15",
            "--max-time",
            "120",
            entry.dat_url,
            "-o",
            &tmp_dest.display().to_string(),
        ])
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to invoke curl.exe: {}", e)))?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_dest);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::ExternalTool(format!(
            "Failed to download {}: {}",
            entry.file_name,
            stderr.trim()
        )));
    }

    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp_dest, &dest)?;
    Ok(dest)
}

/// Copies a manually imported local DAT/XML file into `dats_dir` and returns
/// the portable `"dats/<filename>"` path reference for SQLite storage.
pub fn store_local_dat_copy(dats_dir: &Path, src_path: &Path) -> AppResult<String> {
    std::fs::create_dir_all(dats_dir)?;
    if src_path.starts_with(dats_dir) {
        return Ok(format_stored_dat_path(dats_dir, src_path));
    }
    let Some(file_name) = src_path.file_name() else {
        return Ok(src_path.display().to_string());
    };
    let dest = dats_dir.join(file_name);
    if src_path != dest {
        std::fs::copy(src_path, &dest)?;
    }
    Ok(format_stored_dat_path(dats_dir, &dest))
}
