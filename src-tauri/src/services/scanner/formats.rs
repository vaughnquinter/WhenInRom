use crate::services::process::no_window_command;
use crate::services::scanner::hashing::{detect_rom_header_skip, inspect_loose_file, read_up_to};
use crate::services::scanner::ScannedCandidate;
use crc32fast::Hasher as Crc32Hasher;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::Path;

type DiscHeaderInfo = (Option<String>, Option<u8>, Option<u8>, Option<String>);

pub fn inspect_file(
    path: &Path,
    seven_zip_path: &str,
    dat_sizes: &HashSet<i64>,
    sizes_needing_sha_md5: &HashSet<i64>,
    any_sizeless_no_crc: bool,
) -> Vec<ScannedCandidate> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "zip" => inspect_zip(path),
        "7z" | "rar" => inspect_7z(path, seven_zip_path),
        "chd" => inspect_chd(path).into_iter().collect(),
        "rvz" | "wia" => inspect_rvz_wia(path).into_iter().collect(),
        "cso" | "zso" => crate::services::scanner::cso::inspect_psp_cso_or_zso(path)
            .into_iter()
            .collect(),
        "ciso" => crate::services::scanner::cso::inspect_psp_cso_or_zso(path)
            .or_else(|| inspect_ciso(path))
            .into_iter()
            .collect(),
        "iso" => {
            if let Some(nkit) = inspect_nkit_iso(path) {
                vec![nkit]
            } else {
                inspect_loose_file(
                    path,
                    &ext,
                    dat_sizes,
                    sizes_needing_sha_md5,
                    any_sizeless_no_crc,
                )
                .into_iter()
                .collect()
            }
        }
        _ => inspect_loose_file(
            path,
            &ext,
            dat_sizes,
            sizes_needing_sha_md5,
            any_sizeless_no_crc,
        )
        .into_iter()
        .collect(),
    }
}

fn inspect_zip(path: &Path) -> Vec<ScannedCandidate> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return vec![],
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return vec![],
    };

    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let file_path = path.display().to_string();
    inspect_zip_archive(&mut archive, &file_path, &file_name)
}

pub fn inspect_zip_bytes(bytes: &[u8], file_name: &str) -> Vec<ScannedCandidate> {
    let mut archive = match zip::ZipArchive::new(Cursor::new(bytes)) {
        Ok(a) => a,
        Err(_) => return vec![],
    };
    inspect_zip_archive(&mut archive, file_name, file_name)
}

fn inspect_zip_archive<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    file_path: &str,
    file_name: &str,
) -> Vec<ScannedCandidate> {
    let file_path = file_path.to_string();
    let file_name = file_name.to_string();

    let mut out = Vec::new();
    for i in 0..archive.len() {
        let entry_meta = {
            let Ok(entry) = archive.by_index_raw(i) else {
                continue;
            };
            if entry.is_dir() {
                None
            } else {
                Some((
                    entry.name().to_string(),
                    format!("{:08x}", entry.crc32()),
                    entry.size() as i64,
                ))
            }
        };

        let Some((member, crc, size)) = entry_meta else {
            continue;
        };

        let member_ext = Path::new(&member)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let (hl_size, hl_crc) = if matches!(
            member_ext.as_str(),
            "nes" | "fds" | "lnx" | "a78" | "smc" | "sfc" | "swc" | "fig"
        ) && size > 0
            && size <= 16_777_216
        {
            compute_zip_member_headerless_crc(archive, i, &member_ext, size)
        } else {
            (None, None)
        };

        out.push(ScannedCandidate {
            file_path: file_path.clone(),
            file_name: file_name.clone(),
            archive_member: Some(member),
            size,
            crc: Some(crc),
            md5: None,
            sha1: None,
            headerless_size: hl_size,
            headerless_crc: hl_crc,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("zip".to_string()),
        });
    }
    out
}

fn compute_zip_member_headerless_crc<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    index: usize,
    member_ext: &str,
    size: i64,
) -> (Option<i64>, Option<String>) {
    let Ok(mut entry) = archive.by_index(index) else {
        return (None, None);
    };
    let mut head = [0u8; 512];
    let head_read = read_up_to(&mut entry, &mut head);
    let skip = detect_rom_header_skip(member_ext, size, &head[..head_read]);
    if skip == 0 || size <= skip as i64 {
        return (None, None);
    }

    let mut crc_hl = Crc32Hasher::new();
    if head_read > skip {
        crc_hl.update(&head[skip..head_read]);
    }
    let mut buf = [0u8; 64 * 1024];
    loop {
        match entry.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => crc_hl.update(&buf[..n]),
            Err(_) => return (None, None),
        }
    }
    (
        Some(size - skip as i64),
        Some(format!("{:08x}", crc_hl.finalize())),
    )
}

fn inspect_7z(path: &Path, seven_zip_path: &str) -> Vec<ScannedCandidate> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Pure-Rust .7z header inspection — zero external binaries required!
    if ext == "7z" {
        if let Some(entries) = inspect_7z_native(path) {
            if !entries.is_empty() {
                return entries;
            }
        }
    }

    // Fallback to external 7z.exe for .rar or encrypted/unsupported .7z archives
    inspect_7z_external(path, seven_zip_path)
}

fn inspect_7z_native(path: &Path) -> Option<Vec<ScannedCandidate>> {
    let archive = sevenz_rust2::Archive::open(path).ok()?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let file_path = path.display().to_string();

    let mut out = Vec::new();
    for entry in &archive.files {
        if entry.is_directory() {
            continue;
        }
        let crc = if entry.has_crc {
            Some(format!("{:08x}", entry.crc))
        } else {
            None
        };
        out.push(ScannedCandidate {
            file_path: file_path.clone(),
            file_name: file_name.clone(),
            archive_member: Some(entry.name().to_string()),
            size: entry.size() as i64,
            crc,
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("7z".to_string()),
        });
    }
    Some(out)
}

fn inspect_7z_external(path: &Path, seven_zip_path: &str) -> Vec<ScannedCandidate> {
    if seven_zip_path.trim().is_empty() || !Path::new(seven_zip_path).exists() {
        return vec![];
    }
    let output = match no_window_command(seven_zip_path)
        .args(["l", "-slt", &path.display().to_string()])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return vec![],
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let file_path = path.display().to_string();

    let mut out = Vec::new();
    let mut cur_path: Option<String> = None;
    let mut cur_size: Option<i64> = None;
    let mut cur_crc: Option<String> = None;
    let mut cur_is_folder = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            if let (Some(member), Some(size), false) =
                (cur_path.take(), cur_size.take(), cur_is_folder)
            {
                out.push(ScannedCandidate {
                    file_path: file_path.clone(),
                    file_name: file_name.clone(),
                    archive_member: Some(member),
                    size,
                    crc: cur_crc.take().map(|c| c.to_lowercase()),
                    md5: None,
                    sha1: None,
                    headerless_size: None,
                    headerless_crc: None,
                    headerless_md5: None,
                    headerless_sha1: None,
                    disc_game_id: None,
                    disc_num: None,
                    disc_rev: None,
                    disc_title: None,
                    verified_format: Some("7z".to_string()),
                });
            }
            cur_path = None;
            cur_size = None;
            cur_crc = None;
            cur_is_folder = false;
            continue;
        }
        if let Some(v) = line.strip_prefix("Path = ") {
            cur_path = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("Size = ") {
            cur_size = v.parse::<i64>().ok();
        } else if let Some(v) = line.strip_prefix("CRC = ") {
            if !v.is_empty() {
                cur_crc = Some(format!("{:0>8}", v.to_lowercase()));
            }
        } else if let Some(v) = line.strip_prefix("Folder = ") {
            cur_is_folder = v == "+";
        }
    }

    if let (Some(member), Some(size), false) = (cur_path, cur_size, cur_is_folder) {
        out.push(ScannedCandidate {
            file_path,
            file_name,
            archive_member: Some(member),
            size,
            crc: cur_crc.map(|c| c.to_lowercase()),
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("7z".to_string()),
        });
    }

    out
}

pub(crate) fn inspect_chd(path: &Path) -> Option<ScannedCandidate> {
    let mut file = File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let mut magic = [0u8; 16];
    file.read_exact(&mut magic).ok()?;
    if &magic[0..8] != b"MComprHD" {
        return None;
    }

    let version = u32::from_be_bytes([magic[12], magic[13], magic[14], magic[15]]);
    let sha1_offset: Option<u64> = match version {
        4 => Some(48),
        5 => Some(84),
        _ => None,
    };

    let sha1 = if let Some(off) = sha1_offset {
        if file.seek(SeekFrom::Start(off)).is_ok() {
            let mut sha_bytes = [0u8; 20];
            if file.read_exact(&mut sha_bytes).is_ok() {
                Some(hex::encode(sha_bytes))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: None,
        md5: None,
        sha1,
        headerless_size: None,
        headerless_crc: None,
        headerless_md5: None,
        headerless_sha1: None,
        disc_game_id: None,
        disc_num: None,
        disc_rev: None,
        disc_title: None,
        verified_format: Some("chd".to_string()),
    })
}

fn parse_gc_wii_disc_header(h: &[u8]) -> Option<DiscHeaderInfo> {
    if h.len() < 0x60 {
        return None;
    }
    let is_gc = h[0x1C..0x20] == [0xC2, 0x33, 0x9F, 0x3D];
    let is_wii = h[0x18..0x1C] == [0x5D, 0x1C, 0x9E, 0xA3];
    if !is_gc && !is_wii {
        return None;
    }

    let game_id = if h[0..4].iter().all(|b| b.is_ascii_alphanumeric()) {
        Some(String::from_utf8_lossy(&h[0..4]).to_ascii_uppercase())
    } else {
        None
    };
    let disc_num = Some(h[6]);
    let disc_rev = Some(h[7]);
    let raw_title = h[0x20..0x60].split(|&b| b == 0).next().unwrap_or(&[]);
    let title_str = String::from_utf8_lossy(raw_title).trim().to_string();
    let disc_title = if title_str.is_empty() {
        None
    } else {
        Some(title_str)
    };
    Some((game_id, disc_num, disc_rev, disc_title))
}

fn inspect_nkit_iso(path: &Path) -> Option<ScannedCandidate> {
    let mut file = File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let mut head = [0u8; 0x220];
    let head_read = read_up_to(&mut file, &mut head);
    if head_read < 0x20C || &head[0x200..0x204] != b"NKIT" {
        return None;
    }

    let (disc_game_id, disc_num, disc_rev, disc_title) = parse_gc_wii_disc_header(&head[..0x60])?;

    let crc_u32 = u32::from_be_bytes([head[0x208], head[0x209], head[0x20A], head[0x20B]]);
    let headerless_crc = if crc_u32 != 0 {
        Some(format!("{:08x}", crc_u32))
    } else {
        None
    };

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: None,
        md5: None,
        sha1: None,
        headerless_size: None,
        headerless_crc,
        headerless_md5: None,
        headerless_sha1: None,
        disc_game_id,
        disc_num,
        disc_rev,
        disc_title,
        verified_format: Some("loose".to_string()),
    })
}

fn inspect_ciso(path: &Path) -> Option<ScannedCandidate> {
    let mut file = File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let mut h0 = [0u8; 16];
    let h0_read = read_up_to(&mut file, &mut h0);
    if h0_read < 9 || &h0[0..4] != b"CISO" {
        return None;
    }

    let (disc_game_id, disc_num, disc_rev, disc_title) = if h0[8] == 1 {
        if file.seek(SeekFrom::Start(0x8000)).is_ok() {
            let mut h1 = [0u8; 0x60];
            let h1_read = read_up_to(&mut file, &mut h1);
            parse_gc_wii_disc_header(&h1[..h1_read]).unwrap_or((None, None, None, None))
        } else {
            (None, None, None, None)
        }
    } else {
        (None, None, None, None)
    };

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: None,
        md5: None,
        sha1: None,
        headerless_size: None,
        headerless_crc: None,
        headerless_md5: None,
        headerless_sha1: None,
        disc_game_id,
        disc_num,
        disc_rev,
        disc_title,
        verified_format: Some("cso".to_string()),
    })
}

/// Native pure-Rust RVZ / WIA header parser (GameCube / Wii disc ID, disc num, rev, title).
pub fn inspect_rvz_wia(path: &Path) -> Option<ScannedCandidate> {
    let mut file = File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let mut buf = [0u8; 0x100];
    let n = read_up_to(&mut file, &mut buf);
    if n < 0xB8 || (&buf[0..4] != b"RVZ\x01" && &buf[0..4] != b"WIA\x01") {
        return None;
    }

    // WIA/RVZ stores the embedded GameCube/Wii disc header starting at offset 0x58
    let (disc_game_id, disc_num, disc_rev, disc_title) =
        parse_gc_wii_disc_header(&buf[0x58..0xB8]).unwrap_or((None, None, None, None));

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: None,
        md5: None,
        sha1: None,
        headerless_size: None,
        headerless_crc: None,
        headerless_md5: None,
        headerless_sha1: None,
        disc_game_id,
        disc_num,
        disc_rev,
        disc_title,
        verified_format: Some("rvz".to_string()),
    })
}

pub fn verify_chd_file(path: &Path, chdman_path: &str) -> Result<String, String> {
    if chdman_path.trim().is_empty() || !Path::new(chdman_path).exists() {
        return Err("chdman is not configured or installed.".to_string());
    }
    let output = no_window_command(chdman_path)
        .args(["verify", "-i", &path.display().to_string()])
        .output()
        .map_err(|e| format!("Failed to run chdman verify: {e}"))?;
    if output.status.success() {
        Ok("CHD verified successfully.".to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!("CHD verification failed: {} {}", stdout.trim(), stderr.trim()).trim().to_string())
    }
}

pub fn verify_rvz_file(path: &Path, dolphin_tool_path: &str) -> Result<String, String> {
    if dolphin_tool_path.trim().is_empty() || !Path::new(dolphin_tool_path).exists() {
        return Err("DolphinTool is not configured or installed.".to_string());
    }
    let output = no_window_command(dolphin_tool_path)
        .args(["verify", "-i", &path.display().to_string()])
        .output()
        .map_err(|e| format!("Failed to run DolphinTool verify: {e}"))?;
    if output.status.success() {
        Ok("RVZ/WIA verified successfully.".to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!("RVZ verification failed: {} {}", stdout.trim(), stderr.trim()).trim().to_string())
    }
}

#[cfg(test)]
mod rvz_tests {
    use super::*;

    #[test]
    fn parses_synthetic_rvz_header_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Metroid Prime (USA).rvz");
        let mut buf = vec![0u8; 0x100];
        buf[0..4].copy_from_slice(b"RVZ\x01");
        buf[0x58..0x5C].copy_from_slice(b"GM8E");
        buf[0x58 + 6] = 0; // Disc 1
        buf[0x58 + 7] = 2; // Rev 2
        buf[0x58 + 0x1C..0x58 + 0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]); // GC magic
        buf[0x58 + 0x20..0x58 + 0x2D].copy_from_slice(b"Metroid Prime");
        std::fs::write(&path, &buf).unwrap();

        let cand = inspect_rvz_wia(&path).unwrap();
        assert_eq!(cand.disc_game_id.as_deref(), Some("GM8E"));
        assert_eq!(cand.disc_num, Some(0));
        assert_eq!(cand.disc_rev, Some(2));
        assert_eq!(cand.disc_title.as_deref(), Some("Metroid Prime"));
        assert_eq!(cand.verified_format.as_deref(), Some("rvz"));
    }
}
