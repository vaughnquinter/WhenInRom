use crate::error::{AppError, AppResult};
use crate::services::file_ops::split_matched_path;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

fn is_junk_entry(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("__macosx/")
        || lower.ends_with(".ds_store")
        || lower.ends_with("thumbs.db")
        || lower.ends_with("desktop.ini")
}

/// Pure-Rust deterministic TorrentZip-style repacker:
/// - Canonical inner filename
/// - Fixed DOS timestamp (1996-12-24 23:32:00)
/// - Deflate level 9
/// - Strips OS junk entries (`__MACOSX`, `Thumbs.db`, `.DS_Store`)
/// - Writes to `.tmp.zip`, verifies CRC32, and atomically replaces destination.
pub fn convert_to_torrentzip(
    matched_path_raw: &str,
    canonical_rom_name: &str,
    expected_crc: Option<&str>,
) -> AppResult<(PathBuf, u64)> {
    let (disk_str, member_opt) = split_matched_path(matched_path_raw);
    let src_path = PathBuf::from(disk_str);
    if !src_path.is_file() {
        return Err(AppError::NotFound(format!(
            "Source file not found: {}",
            src_path.display()
        )));
    }
    let parent = src_path
        .parent()
        .ok_or_else(|| AppError::InvalidInput("Source path has no parent directory.".to_string()))?;

    let stem = Path::new(canonical_rom_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("rom");
    let dest_zip = parent.join(format!("{stem}.zip"));
    let tmp_zip = parent.join(format!("{stem}.tmp.zip"));

    let mut payload = Vec::new();
    let mut inner_name = canonical_rom_name.to_string();
    let ext = src_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "zip" {
        let f = File::open(&src_path)?;
        let mut archive = ZipArchive::new(f)?;
        let chosen_member = if let Some(m) = member_opt {
            m.to_string()
        } else {
            let mut found = None;
            for i in 0..archive.len() {
                if let Ok(entry) = archive.by_index_raw(i) {
                    if !entry.is_dir() && !is_junk_entry(entry.name()) {
                        found = Some(entry.name().to_string());
                        break;
                    }
                }
            }
            found.ok_or_else(|| AppError::InvalidInput("ZIP archive has no valid ROM entry.".to_string()))?
        };
        let mut entry = archive.by_name(&chosen_member)?;
        entry.read_to_end(&mut payload)?;
        if inner_name.trim().is_empty() {
            inner_name = chosen_member;
        }
    } else {
        let mut f = File::open(&src_path)?;
        f.read_to_end(&mut payload)?;
        if inner_name.trim().is_empty() {
            inner_name = src_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("rom.bin")
                .to_string();
        }
    }

    let computed_crc = format!("{:08x}", crc32fast::hash(&payload));
    if let Some(exp) = expected_crc.filter(|s| !s.trim().is_empty()) {
        if !computed_crc.eq_ignore_ascii_case(exp.trim()) {
            return Err(AppError::InvalidInput(format!(
                "CRC32 mismatch before TorrentZip repack: expected {exp}, got {computed_crc}"
            )));
        }
    }

    let tzip_dt = DateTime::from_date_and_time(1996, 12, 24, 23, 32, 0)
        .map_err(|_| AppError::Internal("Invalid TorrentZip timestamp".to_string()))?;
    let opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(9))
        .last_modified_time(tzip_dt);

    {
        let out_file = File::create(&tmp_zip)?;
        let mut zw = ZipWriter::new(out_file);
        zw.start_file(&inner_name, opts)?;
        zw.write_all(&payload)?;
        zw.finish()?;
    }

    // Post-conversion hash verification
    let verify_crc = {
        let vf = File::open(&tmp_zip)?;
        let mut va = ZipArchive::new(vf)?;
        let entry = va.by_index_raw(0)?;
        format!("{:08x}", entry.crc32())
    };
    if !verify_crc.eq_ignore_ascii_case(&computed_crc) {
        let _ = fs::remove_file(&tmp_zip);
        return Err(AppError::Internal(format!(
            "TorrentZip verification failed: expected {computed_crc}, got {verify_crc}"
        )));
    }

    let out_size = fs::metadata(&tmp_zip)?.len();
    if dest_zip.exists() && dest_zip != src_path {
        let _ = fs::remove_file(&tmp_zip);
        return Err(AppError::InvalidInput(format!(
            "Target archive already exists: {}",
            dest_zip.display()
        )));
    }
    if dest_zip.exists() {
        let _ = fs::remove_file(&dest_zip);
    }
    fs::rename(&tmp_zip, &dest_zip)?;

    let _unused: HashSet<()> = HashSet::new();
    Ok((dest_zip, out_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repacks_loose_rom_into_deterministic_torrentzip() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("my_game.sfc");
        let payload = b"SUPER_METROID_PAYLOAD_TEST_DATA";
        fs::write(&src, payload).unwrap();
        let expected_crc = format!("{:08x}", crc32fast::hash(payload));

        let (dest, size) =
            convert_to_torrentzip(&src.display().to_string(), "Super Metroid (USA).sfc", Some(&expected_crc))
                .unwrap();
        assert!(dest.exists());
        assert!(size > 0);
        assert_eq!(dest.file_name().unwrap(), "Super Metroid (USA).zip");

        let mut va = ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        let e = va.by_index_raw(0).unwrap();
        assert_eq!(e.name(), "Super Metroid (USA).sfc");
        assert_eq!(format!("{:08x}", e.crc32()), expected_crc);
    }
}
