pub mod extras_ops;
pub mod ingest;
pub mod journal;
pub mod organize;
pub mod rename;
pub mod sidecars;
pub mod trash_ops;

use crate::error::{AppError, AppResult};
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub fn split_matched_path(raw: &str) -> (&str, Option<&str>) {
    match raw.split_once(" :: ") {
        Some((p, m)) => (p.trim(), Some(m.trim())),
        None => (raw.trim(), None),
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    base.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn is_case_only_rename(src: &Path, dst: &Path) -> bool {
    let s = src.to_string_lossy();
    let d = dst.to_string_lossy();
    s != d && s.eq_ignore_ascii_case(&d)
}

pub fn is_single_member_zip(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return false;
    };
    let mut file_count = 0usize;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index_raw(i) {
            if !entry.is_dir() {
                file_count += 1;
                if file_count > 1 {
                    return false;
                }
            }
        }
    }
    file_count == 1
}

pub fn move_file_cross_volume(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            if let Err(e) = fs::copy(src, dst) {
                let _ = fs::remove_file(dst);
                return Err(e);
            }
            if let Err(e) = fs::remove_file(src) {
                let _ = fs::remove_file(dst);
                return Err(e);
            }
            Ok(())
        }
    }
}

pub fn unique_dest_path(
    dir: &Path,
    file_name: &str,
    claimed: &mut HashSet<String>,
) -> AppResult<PathBuf> {
    let candidate = dir.join(file_name);
    let key = candidate.to_string_lossy().to_lowercase();
    if !candidate.exists() && !claimed.contains(&key) {
        claimed.insert(key);
        return Ok(candidate);
    }

    let path_obj = Path::new(file_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path_obj.extension().and_then(|s| s.to_str());

    for n in 1..=999 {
        let numbered = match ext {
            Some(e) if !e.is_empty() => format!("{} ({}).{}", stem, n, e),
            _ => format!("{} ({})", stem, n),
        };
        let p = dir.join(&numbered);
        let k = p.to_string_lossy().to_lowercase();
        if !p.exists() && !claimed.contains(&k) {
            claimed.insert(k);
            return Ok(p);
        }
    }

    Err(AppError::InvalidInput(format!(
        "Could not allocate unique destination filename for {} in {}",
        file_name,
        dir.display()
    )))
}
