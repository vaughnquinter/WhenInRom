use crate::db::roms::VerifiedRomUpdate;
use crate::error::{AppError, AppResult};
use crate::models::RomEntryView;
use crate::services::file_ops::split_matched_path;
use crate::services::scanner::cso::inspect_psp_cso_or_zso;
use crate::services::scanner::formats::{inspect_chd, verify_chd_file, verify_rvz_file};
use crate::services::scanner::hashing::{hash_loose_file_full, hash_reader_full, FullHashResult};
use crate::services::scanner::matcher::classify_mismatch_reason_parts;
use std::fs::File;
use std::path::Path;

pub struct SingleRomVerifyOutcome {
    pub status: &'static str, // "verified" | "mismatch" | "container_ok"
    pub message: String,
    pub disk_path: String,
    pub db_update: Option<VerifiedRomUpdate>,
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn matches_rom_hashes(hash: &FullHashResult, rom: &RomEntryView) -> Option<&'static str> {
    if let Some(ref exp_sha1) = rom.sha1 {
        if eq_ci(&hash.sha1, exp_sha1) {
            return Some("exact_sha1");
        }
        if hash
            .headerless_sha1
            .as_deref()
            .is_some_and(|s| eq_ci(s, exp_sha1))
        {
            return Some("exact_headerless");
        }
    }

    if let Some(ref exp_md5) = rom.md5 {
        if eq_ci(&hash.md5, exp_md5) {
            return Some("exact_md5");
        }
        if hash
            .headerless_md5
            .as_deref()
            .is_some_and(|m| eq_ci(m, exp_md5))
        {
            return Some("exact_headerless");
        }
    }

    if let Some(ref exp_crc) = rom.crc {
        let size_ok = rom.size.is_none() || rom.size == Some(hash.size);
        if size_ok && eq_ci(&hash.crc, exp_crc) {
            return Some("exact_crc");
        }
        let hl_size_ok = rom.size.is_none() || rom.size == hash.headerless_size;
        if hl_size_ok
            && hash
                .headerless_crc
                .as_deref()
                .is_some_and(|c| eq_ci(c, exp_crc))
        {
            return Some("exact_headerless");
        }
    }

    None
}

fn build_hash_outcome(
    rom: &RomEntryView,
    disk_path: String,
    file_name: &str,
    hash: FullHashResult,
) -> SingleRomVerifyOutcome {
    if let Some(method) = matches_rom_hashes(&hash, rom) {
        let matched_crc = if method == "exact_headerless" {
            hash.headerless_crc.clone().unwrap_or(hash.crc)
        } else {
            hash.crc
        };
        let matched_md5 = if method == "exact_headerless" {
            hash.headerless_md5.clone().unwrap_or(hash.md5)
        } else {
            hash.md5
        };
        let matched_sha1 = if method == "exact_headerless" {
            hash.headerless_sha1.clone().unwrap_or(hash.sha1)
        } else {
            hash.sha1
        };
        let msg = format!(
            "Verified {} — hash matches the DAT (CRC32 {}).",
            file_name,
            matched_crc.to_ascii_uppercase()
        );
        SingleRomVerifyOutcome {
            status: "verified",
            message: msg,
            disk_path,
            db_update: Some(VerifiedRomUpdate {
                rom_id: rom.id,
                status: "have".to_string(),
                matched_file_size: hash.size,
                matched_crc: Some(matched_crc),
                matched_md5: Some(matched_md5),
                matched_sha1: Some(matched_sha1),
                match_method: Some(method.to_string()),
                mismatch_reason: None,
            }),
        }
    } else {
        let reason = classify_mismatch_reason_parts(
            rom.verified_format.as_deref(),
            file_name,
            hash.size,
            true,
            rom.size,
            false,
        );
        let exp_crc_text = rom
            .crc
            .as_deref()
            .map(|c| format!(", expected {}", c.to_ascii_uppercase()))
            .unwrap_or_default();
        let msg = format!(
            "Re-hashed {} — still mismatched (CRC32 {}{}).",
            file_name,
            hash.crc.to_ascii_uppercase(),
            exp_crc_text
        );
        SingleRomVerifyOutcome {
            status: "mismatch",
            message: msg,
            disk_path,
            db_update: Some(VerifiedRomUpdate {
                rom_id: rom.id,
                status: "bad_hash".to_string(),
                matched_file_size: hash.size,
                matched_crc: Some(hash.crc),
                matched_md5: Some(hash.md5),
                matched_sha1: Some(hash.sha1),
                match_method: None,
                mismatch_reason: Some(reason.to_string()),
            }),
        }
    }
}

pub fn verify_rom_on_disk(
    rom: &RomEntryView,
    chdman_path: &str,
    dolphin_tool_path: &str,
) -> AppResult<SingleRomVerifyOutcome> {
    let raw = rom
        .matched_file_path
        .as_deref()
        .ok_or_else(|| AppError::NotFound("No matched file path for this ROM.".to_string()))?;
    let (disk_str, member_opt) = split_matched_path(raw);
    let p = Path::new(disk_str);
    if !p.is_file() {
        return Err(AppError::NotFound(format!(
            "File missing on disk: {disk_str}"
        )));
    }
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let display_name = member_opt
        .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
        .or_else(|| p.file_name().and_then(|s| s.to_str()))
        .unwrap_or(disk_str);

    match ext.as_str() {
        "chd" => {
            let msg = verify_chd_file(p, chdman_path).map_err(AppError::ExternalTool)?;
            let chd_sha1 = inspect_chd(p).and_then(|c| c.sha1);
            if let (Some(ref got), Some(ref exp)) = (&chd_sha1, &rom.sha1) {
                if eq_ci(got, exp) {
                    return Ok(SingleRomVerifyOutcome {
                        status: "verified",
                        message: "CHD verified via chdman — SHA1 matches the DAT.".to_string(),
                        disk_path: disk_str.to_string(),
                        db_update: Some(VerifiedRomUpdate {
                            rom_id: rom.id,
                            status: "have".to_string(),
                            matched_file_size: rom.matched_file_size.unwrap_or(0),
                            matched_crc: rom.matched_crc.clone(),
                            matched_md5: rom.matched_md5.clone(),
                            matched_sha1: Some(got.clone()),
                            match_method: Some("exact_sha1".to_string()),
                            mismatch_reason: None,
                        }),
                    });
                }
            }
            let db_update = if rom.matched_sha1.is_none() && chd_sha1.is_some() {
                Some(VerifiedRomUpdate {
                    rom_id: rom.id,
                    status: rom.status.clone(),
                    matched_file_size: rom.matched_file_size.unwrap_or(0),
                    matched_crc: rom.matched_crc.clone(),
                    matched_md5: rom.matched_md5.clone(),
                    matched_sha1: chd_sha1,
                    match_method: None,
                    mismatch_reason: rom.mismatch_reason.clone(),
                })
            } else {
                None
            };
            Ok(SingleRomVerifyOutcome {
                status: "container_ok",
                message: format!("{msg} (container integrity OK)."),
                disk_path: disk_str.to_string(),
                db_update,
            })
        }
        "rvz" | "wia" => {
            let msg = verify_rvz_file(p, dolphin_tool_path).map_err(AppError::ExternalTool)?;
            Ok(SingleRomVerifyOutcome {
                status: "container_ok",
                message: format!("{msg} (container integrity OK)."),
                disk_path: disk_str.to_string(),
                db_update: None,
            })
        }
        "cso" | "zso" => {
            let cand = inspect_psp_cso_or_zso(p).ok_or_else(|| {
                AppError::Internal(format!("Could not decompress {display_name} for verification."))
            })?;
            let hash = FullHashResult {
                size: cand.headerless_size.unwrap_or(cand.size),
                crc: cand.headerless_crc.unwrap_or_default(),
                md5: cand.headerless_md5.unwrap_or_default(),
                sha1: cand.headerless_sha1.unwrap_or_default(),
                headerless_size: None,
                headerless_crc: None,
                headerless_md5: None,
                headerless_sha1: None,
            };
            Ok(build_hash_outcome(rom, disk_str.to_string(), display_name, hash))
        }
        "zip" => {
            let file = File::open(p)?;
            let mut archive = zip::ZipArchive::new(file)
                .map_err(|e| AppError::Internal(format!("Failed to open ZIP archive: {e}")))?;
            let target_idx = if let Some(member) = member_opt {
                (0..archive.len()).find(|&i| {
                    archive
                        .by_index_raw(i)
                        .ok()
                        .is_some_and(|e| e.name() == member)
                })
            } else {
                (0..archive.len()).find(|&i| {
                    archive
                        .by_index_raw(i)
                        .ok()
                        .is_some_and(|e| !e.is_dir())
                })
            };
            let idx = target_idx.ok_or_else(|| {
                AppError::NotFound(format!("Archive entry not found inside {disk_str}"))
            })?;
            let mut entry = archive
                .by_index(idx)
                .map_err(|e| AppError::Internal(format!("Failed to read ZIP entry: {e}")))?;
            let entry_name = entry.name().to_string();
            let entry_ext = Path::new(&entry_name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let entry_size = entry.size() as i64;
            let hash = hash_reader_full(&mut entry, &entry_ext, Some(entry_size))?;
            Ok(build_hash_outcome(rom, disk_str.to_string(), display_name, hash))
        }
        "7z" => {
            let mut hashed: Option<FullHashResult> = None;
            let dest_dir = p.parent().unwrap_or_else(|| Path::new("."));
            let target_member = member_opt.map(|m| m.to_string());
            let _ = sevenz_rust2::decompress_file_with_extract_fn(
                p,
                dest_dir,
                |entry, reader, _| {
                    if entry.is_directory() {
                        return Ok(true);
                    }
                    let name = entry.name();
                    let is_target = match target_member.as_deref() {
                        Some(m) => name == m,
                        None => true,
                    };
                    if is_target {
                        let entry_ext = Path::new(name)
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let entry_size = entry.size() as i64;
                        if let Ok(h) = hash_reader_full(reader, &entry_ext, Some(entry_size)) {
                            hashed = Some(h);
                        }
                        return Ok(false);
                    }
                    Ok(true)
                },
            );
            let hash = hashed.ok_or_else(|| {
                AppError::Internal(format!("Could not read or hash {display_name} inside 7z archive."))
            })?;
            Ok(build_hash_outcome(rom, disk_str.to_string(), display_name, hash))
        }
        _ => {
            let hash = hash_loose_file_full(p)?;
            Ok(build_hash_outcome(rom, disk_str.to_string(), display_name, hash))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_rom(
        id: i64,
        rom_name: &str,
        size: i64,
        crc: &str,
        matched_path: &str,
        status: &str,
    ) -> RomEntryView {
        RomEntryView {
            id,
            game_id: 1,
            system_id: 1,
            system_name: "SNES".to_string(),
            game_name: "Test Game (USA)".to_string(),
            rom_name: rom_name.to_string(),
            region: "USA".to_string(),
            size: Some(size),
            crc: Some(crc.to_string()),
            md5: None,
            sha1: None,
            serial: None,
            status: status.to_string(),
            classification: "retail".to_string(),
            matched_file_path: Some(matched_path.to_string()),
            matched_file_size: None,
            matched_crc: None,
            matched_md5: None,
            matched_sha1: None,
            verified_format: Some("loose".to_string()),
            match_method: Some("rom_name".to_string()),
            mismatch_reason: Some("unhashed_format".to_string()),
        }
    }

    #[test]
    fn verify_loose_rom_promotes_exact_match_to_have() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = b"VERIFY_MATCH_PAYLOAD";
        let crc = format!("{:08x}", crc32fast::hash(payload));
        let path = tmp.path().join("Game.sfc");
        std::fs::write(&path, payload).unwrap();

        let rom = make_rom(
            1,
            "Game.sfc",
            payload.len() as i64,
            &crc,
            &path.display().to_string(),
            "bad_hash",
        );
        let outcome = verify_rom_on_disk(&rom, "", "").unwrap();
        assert_eq!(outcome.status, "verified");
        let upd = outcome.db_update.unwrap();
        assert_eq!(upd.status, "have");
        assert_eq!(upd.match_method.as_deref(), Some("exact_crc"));
        assert!(upd.mismatch_reason.is_none());
        assert!(upd.matched_sha1.is_some());
    }

    #[test]
    fn verify_zip_headered_snes_promotes_via_headerless_match() {
        let tmp = tempfile::tempdir().unwrap();
        let inner_payload = vec![0x42u8; 2048];
        let headerless_crc = format!("{:08x}", crc32fast::hash(&inner_payload));
        let mut headered = vec![0u8; 512];
        headered.extend_from_slice(&inner_payload);

        let zip_path = tmp.path().join("Game.zip");
        let f = File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("Game.sfc", opts).unwrap();
        zw.write_all(&headered).unwrap();
        zw.finish().unwrap();

        let matched = format!("{} :: Game.sfc", zip_path.display());
        let rom = make_rom(
            2,
            "Game.sfc",
            inner_payload.len() as i64,
            &headerless_crc,
            &matched,
            "bad_hash",
        );
        let outcome = verify_rom_on_disk(&rom, "", "").unwrap();
        assert_eq!(outcome.status, "verified");
        let upd = outcome.db_update.unwrap();
        assert_eq!(upd.status, "have");
        assert_eq!(upd.match_method.as_deref(), Some("exact_headerless"));
        assert!(upd.mismatch_reason.is_none());
    }

    #[test]
    fn verify_mismatched_loose_rom_reports_exact_hashes_and_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = b"BAD_PAYLOAD_DATA";
        let actual_crc = format!("{:08x}", crc32fast::hash(payload));
        let path = tmp.path().join("Game.sfc");
        std::fs::write(&path, payload).unwrap();

        let rom = make_rom(
            3,
            "Game.sfc",
            payload.len() as i64,
            "00000000",
            &path.display().to_string(),
            "bad_hash",
        );
        let outcome = verify_rom_on_disk(&rom, "", "").unwrap();
        assert_eq!(outcome.status, "mismatch");
        let upd = outcome.db_update.unwrap();
        assert_eq!(upd.status, "bad_hash");
        assert_eq!(upd.matched_crc.as_deref(), Some(actual_crc.as_str()));
        assert!(upd.matched_md5.is_some());
        assert!(upd.matched_sha1.is_some());
        assert_eq!(upd.mismatch_reason.as_deref(), Some("content_mismatch"));
    }
}
