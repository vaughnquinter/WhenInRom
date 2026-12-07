use crate::error::{AppError, AppResult};
use crate::models::RomEntryView;
use crate::services::file_ops::sidecars::{parse_cue_referenced_files, parse_gdi_referenced_files};
use crate::services::file_ops::{sanitize_filename, split_matched_path, unique_dest_path};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Copies verified (`status == "have"`) ROM files (plus `.cue`/`.gdi` sidecars)
/// into `target_dir` without modifying or deleting the originals.
/// Returns `(rom_id, new_matched_file_path)` pairs for updating the database.
pub fn copy_verified_roms_for_system<F>(
    roms: &[RomEntryView],
    target_dir: &Path,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<Vec<(i64, String)>>
where
    F: Fn(usize, usize, &str),
{
    let verified: Vec<&RomEntryView> = roms
        .iter()
        .filter(|r| r.status == "have" && r.matched_file_path.is_some())
        .collect();

    if verified.is_empty() {
        return Ok(Vec::new());
    }

    fs::create_dir_all(target_dir)?;

    let mut copied_sources: HashMap<String, PathBuf> = HashMap::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut updates: Vec<(i64, String)> = Vec::with_capacity(verified.len());
    let total = verified.len();

    for (idx, rom) in verified.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("Copy cancelled by user.".to_string()));
        }

        let Some(raw_matched) = rom.matched_file_path.as_deref() else {
            continue;
        };
        let (src_file_str, archive_member) = split_matched_path(raw_matched);
        let src_path = PathBuf::from(src_file_str);
        if !src_path.is_file() {
            continue;
        }

        let file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .map(sanitize_filename)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("rom_{}", rom.id));

        on_progress(idx + 1, total, &file_name);

        let src_key = src_file_str.to_lowercase();
        let dest_path = if let Some(existing_dest) = copied_sources.get(&src_key) {
            existing_dest.clone()
        } else {
            let candidate_in_target = target_dir.join(&file_name);
            let src_len = fs::metadata(&src_path)?.len();
            let chosen = if candidate_in_target.is_file()
                && fs::metadata(&candidate_in_target)
                    .map(|m| m.len() == src_len)
                    .unwrap_or(false)
            {
                claimed.insert(candidate_in_target.to_string_lossy().to_lowercase());
                candidate_in_target
            } else {
                let unique = unique_dest_path(target_dir, &file_name, &mut claimed)?;
                if let Err(e) = fs::copy(&src_path, &unique) {
                    let _ = fs::remove_file(&unique);
                    return Err(AppError::Io(e));
                }
                unique
            };

            copy_disc_sidecars(
                &src_path,
                target_dir,
                &mut copied_sources,
                &mut claimed,
                cancel_flag,
            )?;
            copied_sources.insert(src_key, chosen.clone());
            chosen
        };

        let new_matched = match archive_member {
            Some(member) if !member.is_empty() => format!("{} :: {}", dest_path.display(), member),
            _ => dest_path.display().to_string(),
        };
        updates.push((rom.id, new_matched));
    }

    Ok(updates)
}

fn copy_disc_sidecars(
    src_path: &Path,
    target_dir: &Path,
    copied_sources: &mut HashMap<String, PathBuf>,
    claimed: &mut HashSet<String>,
    cancel_flag: &AtomicBool,
) -> AppResult<()> {
    let ext = src_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let referenced = match ext.as_str() {
        "cue" => parse_cue_referenced_files(src_path),
        "gdi" => parse_gdi_referenced_files(src_path),
        _ => return Ok(()),
    };

    let Some(src_parent) = src_path.parent() else {
        return Ok(());
    };

    for ref_name in referenced {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("Copy cancelled by user.".to_string()));
        }
        let Ok(entries) = fs::read_dir(src_parent) else {
            break;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if fname.to_lowercase() != ref_name {
                continue;
            }
            let key = p.to_string_lossy().to_lowercase();
            if copied_sources.contains_key(&key) {
                break;
            }
            let clean_name = sanitize_filename(fname);
            let candidate = target_dir.join(&clean_name);
            let src_len = fs::metadata(&p)?.len();
            let chosen = if candidate.is_file()
                && fs::metadata(&candidate)
                    .map(|m| m.len() == src_len)
                    .unwrap_or(false)
            {
                claimed.insert(candidate.to_string_lossy().to_lowercase());
                candidate
            } else {
                let unique = unique_dest_path(target_dir, &clean_name, claimed)?;
                if let Err(e) = fs::copy(&p, &unique) {
                    let _ = fs::remove_file(&unique);
                    return Err(AppError::Io(e));
                }
                unique
            };
            copied_sources.insert(key, chosen);
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn make_rom(id: i64, matched_file_path: Option<&str>, status: &str) -> RomEntryView {
        RomEntryView {
            id,
            system_id: 1,
            system_name: "Nintendo - SNES".to_string(),
            game_name: format!("Game {}", id),
            rom_name: format!("Game {}.sfc", id),
            region: "USA".to_string(),
            size: Some(4),
            crc: Some("12345678".to_string()),
            md5: None,
            sha1: None,
            serial: None,
            status: status.to_string(),
            classification: "retail".to_string(),
            matched_file_path: matched_file_path.map(str::to_string),
            matched_file_size: Some(4),
            matched_crc: Some("12345678".to_string()),
        }
    }

    #[test]
    fn copies_verified_roms_and_preserves_archive_member_paths() {
        let src_dir = tempfile::tempdir().unwrap();
        let dst_dir = tempfile::tempdir().unwrap();

        let loose_src = src_dir.path().join("Chrono Trigger (USA).sfc");
        let zip_src = src_dir.path().join("Combo.zip");
        fs::write(&loose_src, b"snes-rom-data").unwrap();
        fs::write(&zip_src, b"zip-archive-bytes").unwrap();

        let roms = vec![
            make_rom(1, Some(&loose_src.display().to_string()), "have"),
            make_rom(2, Some(&format!("{} :: GameA.sfc", zip_src.display())), "have"),
            make_rom(3, Some(&format!("{} :: GameB.sfc", zip_src.display())), "have"),
            make_rom(4, None, "missing"),
        ];

        let cancel = AtomicBool::new(false);
        let updates = copy_verified_roms_for_system(&roms, dst_dir.path(), &cancel, |_, _, _| {})
            .unwrap();

        assert_eq!(updates.len(), 3);
        assert!(loose_src.exists());
        assert!(zip_src.exists());

        let dst_loose = dst_dir.path().join("Chrono Trigger (USA).sfc");
        let dst_zip = dst_dir.path().join("Combo.zip");
        assert!(dst_loose.exists());
        assert!(dst_zip.exists());
        // Multi-member archive was copied only once without creating "Combo (1).zip"
        assert!(!dst_dir.path().join("Combo (1).zip").exists());

        assert_eq!(updates[0], (1, dst_loose.display().to_string()));
        assert_eq!(updates[1], (2, format!("{} :: GameA.sfc", dst_zip.display())));
        assert_eq!(updates[2], (3, format!("{} :: GameB.sfc", dst_zip.display())));
    }
}
