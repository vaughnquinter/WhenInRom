use crate::models::{AppSettings, RomEntryView, ScanProgress};
use anyhow::Result;
use crc32fast::Hasher as Crc32Hasher;
use md5::{Digest as Md5Digest, Md5};
use rayon::prelude::*;
use sha1::Sha1;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ScannedCandidate {
    pub file_path: String,
    pub file_name: String,
    pub archive_member: Option<String>,
    pub size: i64,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub headerless_size: Option<i64>,
    pub headerless_crc: Option<String>,
    pub headerless_md5: Option<String>,
    pub headerless_sha1: Option<String>,
    pub disc_game_id: Option<String>,
    pub disc_num: Option<u8>,
    pub disc_rev: Option<u8>,
    pub disc_title: Option<String>,
}

pub type ScanUpdateRow = (i64, String, Option<String>, Option<i64>, Option<String>);
pub type ScanExtraRow = (
    String,
    String,
    Option<String>,
    i64,
    Option<String>,
    Option<String>,
    String,
);
pub type ScanCacheEntry = (String, i64, i64, Vec<ScannedCandidate>);
pub type ScanCacheMap = HashMap<String, (i64, i64, Vec<ScannedCandidate>)>;
type DiscHeaderInfo = (Option<String>, Option<u8>, Option<u8>, Option<String>);

pub struct ScanOutput {
    pub updates: Vec<ScanUpdateRow>,
    pub extras: Vec<ScanExtraRow>,
    pub new_cache_entries: Vec<ScanCacheEntry>,
}

#[allow(clippy::too_many_arguments)] // TODO(Phase 2): Replace with ScanRequest struct
pub fn run_scan(
    app: &AppHandle,
    system_id: i64,
    system_name: &str,
    folder: &Path,
    dat_roms: &[RomEntryView],
    settings: &AppSettings,
    scan_cache: &ScanCacheMap,
    cancel_flag: &AtomicBool,
) -> Result<ScanOutput> {
    let _ = app.emit(
        "scan-progress",
        ScanProgress {
            system_id,
            system_name: system_name.to_string(),
            phase: "discovering".to_string(),
            current: 0,
            total: 0,
            current_file: folder.display().to_string(),
        },
    );

    let dat_extensions: HashSet<String> = dat_roms
        .iter()
        .filter_map(|r| {
            Path::new(&r.rom_name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
        })
        .collect();

    let dat_sizes: HashSet<i64> = dat_roms.iter().filter_map(|r| r.size).collect();
    let mut sizes_needing_sha_md5: HashSet<i64> = HashSet::new();
    let mut any_sizeless_no_crc = false;
    for r in dat_roms {
        if r.crc.is_none() {
            if let Some(sz) = r.size {
                sizes_needing_sha_md5.insert(sz);
            } else {
                any_sizeless_no_crc = true;
            }
        }
    }

    let files: Vec<PathBuf> = WalkDir::new(folder)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                return !is_ignored_dir(&name);
            }
            true
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| is_candidate_rom_file(p, &dat_extensions))
        .collect();

    let total = files.len();
    let counter = AtomicUsize::new(0);
    let seven_zip = crate::resolve_tool_path(&settings.seven_zip_path, &["7z.exe", "7za.exe"]);

    let per_file_results: Vec<(Vec<ScannedCandidate>, Option<ScanCacheEntry>)> = files
        .par_iter()
        .map(|path| {
            if cancel_flag.load(Ordering::Relaxed) {
                return (Vec::new(), None);
            }
            let idx = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if idx.is_multiple_of(10) || idx == total {
                let _ = app.emit(
                    "scan-progress",
                    ScanProgress {
                        system_id,
                        system_name: system_name.to_string(),
                        phase: "hashing".to_string(),
                        current: idx,
                        total,
                        current_file: path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                );
            }

            let path_str = path.display().to_string();
            let meta_pair = std::fs::metadata(path).ok().map(|m| {
                let sz = m.len() as i64;
                let mtime = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                (sz, mtime)
            });

            if let Some((disk_sz, disk_mtime)) = meta_pair {
                if let Some((cached_sz, cached_mtime, cached_cands)) = scan_cache.get(&path_str) {
                    let cache_usable = *cached_sz == disk_sz
                        && *cached_mtime == disk_mtime
                        && !cached_cands.is_empty()
                        && (cached_cands.iter().any(|c| {
                            c.crc.is_some()
                                || c.sha1.is_some()
                                || c.headerless_crc.is_some()
                        }) || !dat_sizes.contains(&disk_sz));

                    if cache_usable {
                        return (cached_cands.clone(), None);
                    }
                }
            }

            let cands = inspect_file(
                path,
                &seven_zip,
                &dat_sizes,
                &sizes_needing_sha_md5,
                any_sizeless_no_crc,
            );
            let cache_entry = meta_pair
                .filter(|_| !cands.is_empty())
                .map(|(disk_sz, disk_mtime)| (path_str, disk_sz, disk_mtime, cands.clone()));
            (cands, cache_entry)
        })
        .collect();

    if cancel_flag.load(Ordering::Relaxed) {
        return Err(anyhow::anyhow!("Scan cancelled by user."));
    }

    let mut candidates: Vec<ScannedCandidate> = Vec::new();
    let mut new_cache_entries: Vec<(String, i64, i64, Vec<ScannedCandidate>)> = Vec::new();
    for (cands, cache_opt) in per_file_results {
        candidates.extend(cands);
        if let Some(entry) = cache_opt {
            new_cache_entries.push(entry);
        }
    }

    let _ = app.emit(
        "scan-progress",
        ScanProgress {
            system_id,
            system_name: system_name.to_string(),
            phase: "matching".to_string(),
            current: total,
            total,
            current_file: "Matching against DAT...".to_string(),
        },
    );

    let mut output = match_candidates(dat_roms, &candidates);
    output.new_cache_entries = new_cache_entries;
    Ok(output)
}

pub(crate) fn is_ignored_dir(name: &str) -> bool {
    if name.starts_with('.') || name.starts_with('$') {
        return true;
    }
    matches!(
        name,
        "media"
            | "_duplicates"
            | "_quarantine"
            | "images"
            | "downloaded_images"
            | "downloaded_videos"
            | "videos"
            | "manuals"
            | "boxart"
            | "snaps"
            | "screenshots"
            | "marquees"
            | "bezels"
            | "overlays"
            | "saves"
            | "save"
            | "states"
            | "savestates"
            | "cheats"
            | "textures"
            | "bios"
            | "patches"
            | "__macosx"
            | "system volume information"
    )
}

pub(crate) fn is_candidate_rom_file(path: &Path, dat_extensions: &HashSet<String>) -> bool {
    let ext = match path.extension().and_then(|s| s.to_str()) {
        Some(e) => e.to_lowercase(),
        None => return false,
    };

    // Always skip known non-game media, metadata, save, and system files
    if matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "ico"
            | "svg"
            | "mp4"
            | "mkv"
            | "avi"
            | "mov"
            | "webm"
            | "mp3"
            | "ogg"
            | "flac"
            | "pdf"
            | "txt"
            | "xml"
            | "json"
            | "nfo"
            | "md"
            | "html"
            | "htm"
            | "srm"
            | "sav"
            | "state"
            | "oops"
            | "cht"
            | "cfg"
            | "ini"
            | "log"
            | "db"
            | "sqlite"
            | "exe"
            | "dll"
            | "bat"
            | "ps1"
            | "sh"
            | "dat"
            | "ips"
            | "bps"
            | "ups"
            | "xdelta"
            | "cue"
            | "m3u"
            | "sbi"
            | "gsx"
            | "pal"
            | "ss0"
            | "ss1"
            | "ss2"
            | "ss3"
            | "ss4"
            | "ss5"
            | "ss6"
            | "ss7"
            | "ss8"
            | "ss9"
            | "me"
            | "deb"
            | "brm"
            | "mcr"
            | "eep"
            | "fla"
            | "sra"
    ) {
        return false;
    }

    if dat_extensions.contains(&ext) {
        return true;
    }

    matches!(
        ext.as_str(),
        "zip"
            | "7z"
            | "rar"
            | "chd"
            | "iso"
            | "bin"
            | "gdi"
            | "cdi"
            | "pbp"
            | "cso"
            | "rvz"
            | "gcz"
            | "wbfs"
            | "wia"
            | "wad"
            | "xiso"
            | "mdf"
            | "mds"
            | "img"
            | "nes"
            | "unf"
            | "unif"
            | "fds"
            | "sfc"
            | "smc"
            | "swc"
            | "fig"
            | "bs"
            | "st"
            | "gb"
            | "gbc"
            | "gba"
            | "agb"
            | "nds"
            | "dsi"
            | "3ds"
            | "cia"
            | "cci"
            | "n64"
            | "z64"
            | "v64"
            | "ndd"
            | "sms"
            | "gg"
            | "sg"
            | "md"
            | "gen"
            | "smd"
            | "32x"
            | "pce"
            | "sgx"
            | "ngp"
            | "ngc"
            | "ws"
            | "wsc"
            | "a26"
            | "a52"
            | "a78"
            | "lnx"
            | "j64"
            | "jag"
            | "col"
            | "cv"
            | "vec"
            | "vb"
            | "int"
            | "o2"
            | "d64"
            | "t64"
            | "prg"
            | "crt"
            | "adf"
            | "ipf"
            | "nsp"
            | "xci"
            | "vpk"
            | "pkg"
            | "ciso"
            | "tgc"
            | "nkit"
            | "dol"
            | "gcm"
            | "rom"
            | "dsk"
            | "tap"
            | "tzx"
    )
}

pub(crate) fn inspect_file(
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
        "ciso" => inspect_ciso(path).into_iter().collect(),
        "iso" => {
            if let Some(nkit) = inspect_nkit_iso(path) {
                vec![nkit]
            } else {
                inspect_loose_file(path, &ext, dat_sizes, sizes_needing_sha_md5, any_sizeless_no_crc)
                    .into_iter()
                    .collect()
            }
        }
        _ => inspect_loose_file(path, &ext, dat_sizes, sizes_needing_sha_md5, any_sizeless_no_crc)
            .into_iter()
            .collect(),
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum N64SwapMode {
    None,
    Swap16,
    Swap32,
}

impl N64SwapMode {
    fn detect(head: &[u8]) -> Self {
        if head.len() < 4 {
            return Self::None;
        }
        match &head[0..4] {
            [0x37, 0x80, 0x40, 0x12] => Self::Swap16,
            [0x40, 0x12, 0x37, 0x80] => Self::Swap32,
            _ => Self::None,
        }
    }
}

struct SwappedHasher {
    mode: N64SwapMode,
    carry: [u8; 4],
    carry_len: usize,
    crc: Crc32Hasher,
    md5: Md5,
    sha1: Sha1,
}

impl SwappedHasher {
    fn new(mode: N64SwapMode) -> Self {
        Self {
            mode,
            carry: [0u8; 4],
            carry_len: 0,
            crc: Crc32Hasher::new(),
            md5: Md5::new(),
            sha1: Sha1::new(),
        }
    }

    fn emit_chunk(&mut self, bytes: &[u8]) {
        self.crc.update(bytes);
        self.md5.update(bytes);
        self.sha1.update(bytes);
    }

    fn update(&mut self, input: &[u8]) {
        let word_size = match self.mode {
            N64SwapMode::None => return,
            N64SwapMode::Swap16 => 2,
            N64SwapMode::Swap32 => 4,
        };

        let mut offset = 0;
        if self.carry_len > 0 {
            while self.carry_len < word_size && offset < input.len() {
                self.carry[self.carry_len] = input[offset];
                self.carry_len += 1;
                offset += 1;
            }
            if self.carry_len == word_size {
                let mut swapped = [0u8; 4];
                if word_size == 2 {
                    swapped[0] = self.carry[1];
                    swapped[1] = self.carry[0];
                    self.emit_chunk(&swapped[0..2]);
                } else {
                    swapped[0] = self.carry[3];
                    swapped[1] = self.carry[2];
                    swapped[2] = self.carry[1];
                    swapped[3] = self.carry[0];
                    self.emit_chunk(&swapped[0..4]);
                }
                self.carry_len = 0;
            }
        }

        let rem = &input[offset..];
        let full_len = (rem.len() / word_size) * word_size;
        if full_len > 0 {
            let mut out = vec![0u8; full_len];
            if word_size == 2 {
                for (dst, src) in out
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(rem[..full_len].as_chunks::<2>().0.iter())
                {
                    dst[0] = src[1];
                    dst[1] = src[0];
                }
            } else {
                for (dst, src) in out
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(rem[..full_len].as_chunks::<4>().0.iter())
                {
                    dst[0] = src[3];
                    dst[1] = src[2];
                    dst[2] = src[1];
                    dst[3] = src[0];
                }
            }
            self.emit_chunk(&out);
        }

        let tail = &rem[full_len..];
        if !tail.is_empty() {
            self.carry[..tail.len()].copy_from_slice(tail);
            self.carry_len = tail.len();
        }
    }

    fn finalize(mut self) -> (String, String, String) {
        if self.carry_len > 0 {
            let len = self.carry_len;
            let tail = self.carry;
            self.emit_chunk(&tail[..len]);
        }
        (
            format!("{:08x}", self.crc.finalize()),
            hex::encode(self.md5.finalize()),
            hex::encode(self.sha1.finalize()),
        )
    }
}

fn inspect_loose_file(
    path: &Path,
    ext: &str,
    dat_sizes: &HashSet<i64>,
    sizes_needing_sha_md5: &HashSet<i64>,
    any_sizeless_no_crc: bool,
) -> Option<ScannedCandidate> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let file_size = meta.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    // Fast-path: for large loose files (> 32 MB), if the DAT specifies sizes and
    // this file's size isn't in the DAT, skip multi-GB hashing.
    if file_size > 33_554_432 && !dat_sizes.is_empty() && !dat_sizes.contains(&file_size) {
        return Some(ScannedCandidate {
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
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
        });
    }

    // For large files (> 16 MB), use hardware-accelerated CRC32 only unless the DAT
    // has entries of this size without a CRC32.
    let compute_md5_sha1 = file_size <= 16_777_216
        || any_sizeless_no_crc
        || sizes_needing_sha_md5.contains(&file_size);

    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut header_buf = [0u8; 512];
    let head_read = read_up_to(&mut reader, &mut header_buf);

    let header_skip = detect_rom_header_skip(ext, file_size, &header_buf[..head_read]);
    let swap_mode = if header_skip == 0 {
        N64SwapMode::detect(&header_buf[..head_read])
    } else {
        N64SwapMode::None
    };

    let mut crc_full = Crc32Hasher::new();
    let mut md5_full = compute_md5_sha1.then(Md5::new);
    let mut sha1_full = compute_md5_sha1.then(Sha1::new);

    crc_full.update(&header_buf[..head_read]);
    if let Some(ref mut m) = md5_full {
        m.update(&header_buf[..head_read]);
    }
    if let Some(ref mut s) = sha1_full {
        s.update(&header_buf[..head_read]);
    }

    let mut crc_hl = Crc32Hasher::new();
    let mut md5_hl = compute_md5_sha1.then(Md5::new);
    let mut sha1_hl = compute_md5_sha1.then(Sha1::new);
    let mut swapped_hasher = (swap_mode != N64SwapMode::None).then(|| SwappedHasher::new(swap_mode));

    if header_skip > 0 && head_read > header_skip {
        let slice = &header_buf[header_skip..head_read];
        crc_hl.update(slice);
        if let Some(ref mut m) = md5_hl {
            m.update(slice);
        }
        if let Some(ref mut s) = sha1_hl {
            s.update(slice);
        }
    }
    if let Some(ref mut sh) = swapped_hasher {
        sh.update(&header_buf[..head_read]);
    }

    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => return None,
        };
        let chunk = &buf[..n];
        crc_full.update(chunk);
        if let Some(ref mut m) = md5_full {
            m.update(chunk);
        }
        if let Some(ref mut s) = sha1_full {
            s.update(chunk);
        }

        if header_skip > 0 {
            crc_hl.update(chunk);
            if let Some(ref mut m) = md5_hl {
                m.update(chunk);
            }
            if let Some(ref mut s) = sha1_hl {
                s.update(chunk);
            }
        }
        if let Some(ref mut sh) = swapped_hasher {
            sh.update(chunk);
        }
    }

    let crc = format!("{:08x}", crc_full.finalize());
    let md5 = md5_full.map(|m| hex::encode(m.finalize()));
    let sha1 = sha1_full.map(|s| hex::encode(s.finalize()));

    let (hl_size, hl_crc, hl_md5, hl_sha1) = if header_skip > 0 && file_size > header_skip as i64 {
        (
            Some(file_size - header_skip as i64),
            Some(format!("{:08x}", crc_hl.finalize())),
            md5_hl.map(|m| hex::encode(m.finalize())),
            sha1_hl.map(|s| hex::encode(s.finalize())),
        )
    } else if let Some(sh) = swapped_hasher {
        let (scrc, smd5, ssha1) = sh.finalize();
        (Some(file_size), Some(scrc), Some(smd5), Some(ssha1))
    } else {
        (None, None, None, None)
    };

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: Some(crc),
        md5,
        sha1,
        headerless_size: hl_size,
        headerless_crc: hl_crc,
        headerless_md5: hl_md5,
        headerless_sha1: hl_sha1,
        disc_game_id: None,
        disc_num: None,
        disc_rev: None,
        disc_title: None,
    })
}

fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> usize {
    let mut total = 0;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(_) => break,
        }
    }
    total
}

fn detect_rom_header_skip(ext: &str, file_size: i64, head: &[u8]) -> usize {
    if ext == "nes" && head.len() >= 4 && &head[0..4] == b"NES\x1a" {
        return 16;
    }
    if ext == "fds" && head.len() >= 4 && &head[0..4] == b"FDS\x1a" {
        return 16;
    }
    if ext == "lnx" && head.len() >= 4 && &head[0..4] == b"LYNX" {
        return 64;
    }
    if ext == "a78" && head.len() >= 10 && &head[1..10] == b"ATARI7800" {
        return 128;
    }
    if (ext == "smc" || ext == "sfc" || ext == "swc" || ext == "fig") && file_size % 1024 == 512 {
        return 512;
    }
    0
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

pub(crate) fn inspect_zip_bytes(bytes: &[u8], file_name: &str) -> Vec<ScannedCandidate> {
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
    if seven_zip_path.trim().is_empty() || !Path::new(seven_zip_path).exists() {
        return vec![];
    }
    let output = match Command::new(seven_zip_path)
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
            if let (Some(member), Some(size), false) = (cur_path.take(), cur_size.take(), cur_is_folder) {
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
        });
    }

    out
}

fn inspect_chd(path: &Path) -> Option<ScannedCandidate> {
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

    let (disc_game_id, disc_num, disc_rev, disc_title) =
        parse_gc_wii_disc_header(&head[..0x60])?;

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
    })
}

fn strip_rom_extensions(name: &str) -> &str {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    if stem.len() > 5 {
        let idx = stem.len() - 5;
        if stem.is_char_boundary(idx) && stem[idx..].eq_ignore_ascii_case(".nkit") {
            return &stem[..idx];
        }
    }
    stem
}

fn transliterate_latin_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        'ý' | 'ÿ' | 'Ý' => 'y',
        other => other,
    }
}

pub(crate) fn normalize_title_key(raw: &str) -> String {
    let mut base = raw;
    if let Some(idx) = base.find(" # ") {
        base = &base[..idx];
    }
    if let Some(idx) = base.find(['(', '[']) {
        base = &base[..idx];
    }

    let ascii_lower: String = base
        .trim()
        .chars()
        .map(transliterate_latin_char)
        .flat_map(|c| c.to_lowercase())
        .collect();

    let mut s = ascii_lower;
    for art in [", the", ", an", ", a"] {
        let mid_dash = format!("{} - ", art);
        if s.contains(&mid_dash) {
            s = s.replace(&mid_dash, " - ");
        }
        let mid_colon = format!("{}: ", art);
        if s.contains(&mid_colon) {
            s = s.replace(&mid_colon, ": ");
        }
        if s.ends_with(art) {
            let new_len = s.len() - art.len();
            s.truncate(new_len);
        }
    }

    let trimmed = s.trim_start();
    let without_leading = trimmed
        .strip_prefix("the ")
        .or_else(|| trimmed.strip_prefix("an "))
        .or_else(|| trimmed.strip_prefix("a "))
        .unwrap_or(trimmed);

    without_leading
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn push_unique_hint(hints: &mut Vec<&'static str>, val: &'static str) {
    if !hints.contains(&val) {
        hints.push(val);
    }
}

fn extract_region_hints(name: &str) -> Vec<&'static str> {
    let mut hints = Vec::new();
    let mut rest = name;
    while let Some(open_idx) = rest.find('(') {
        let after_open = &rest[open_idx + 1..];
        let Some(close_idx) = after_open.find(')') else {
            break;
        };
        let group = after_open[..close_idx].trim();
        rest = &after_open[close_idx + 1..];

        for raw_tok in group.split(',') {
            let tok = raw_tok.trim();
            if tok.is_empty() {
                continue;
            }
            match tok.to_ascii_lowercase().as_str() {
                "usa" | "u" | "4" => push_unique_hint(&mut hints, "USA"),
                "europe" | "e" | "uk" => push_unique_hint(&mut hints, "Europe"),
                "japan" | "j" => push_unique_hint(&mut hints, "Japan"),
                "world" | "w" => push_unique_hint(&mut hints, "World"),
                "ue" | "eu" => {
                    push_unique_hint(&mut hints, "USA");
                    push_unique_hint(&mut hints, "Europe");
                }
                "ju" | "uj" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "USA");
                }
                "je" | "ej" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "Europe");
                }
                "jue" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "USA");
                    push_unique_hint(&mut hints, "Europe");
                }
                "canada" => push_unique_hint(&mut hints, "Canada"),
                "australia" | "a" => push_unique_hint(&mut hints, "Australia"),
                "brazil" | "b" => push_unique_hint(&mut hints, "Brazil"),
                "france" | "f" => push_unique_hint(&mut hints, "France"),
                "germany" | "g" => push_unique_hint(&mut hints, "Germany"),
                "spain" | "s" => push_unique_hint(&mut hints, "Spain"),
                "italy" | "i" => push_unique_hint(&mut hints, "Italy"),
                "korea" | "k" => push_unique_hint(&mut hints, "Korea"),
                "asia" => push_unique_hint(&mut hints, "Asia"),
                "china" => push_unique_hint(&mut hints, "China"),
                "taiwan" => push_unique_hint(&mut hints, "Taiwan"),
                _ => {}
            }
        }
    }
    hints
}

fn extract_nintendo_disc_id(serial: &str) -> Option<String> {
    let trimmed = serial.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() >= 3
        && parts[0].eq_ignore_ascii_case("DL")
        && parts[1].eq_ignore_ascii_case("DOL")
        && parts[2].len() == 4
    {
        return Some(parts[2].to_ascii_lowercase());
    }
    if parts.len() >= 2
        && (parts[0].eq_ignore_ascii_case("RVL") || parts[0].eq_ignore_ascii_case("DOL"))
        && parts[1].len() == 4
    {
        return Some(parts[1].to_ascii_lowercase());
    }
    if (trimmed.len() == 4 || trimmed.len() == 6)
        && trimmed.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Some(trimmed[..4].to_ascii_lowercase());
    }
    None
}

fn match_by_disc_header(
    cand: &ScannedCandidate,
    dat_roms: &[RomEntryView],
    by_game_id: &HashMap<String, Vec<usize>>,
    matched_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let gid = cand.disc_game_id.as_deref()?;
    let list = by_game_id.get(&gid.to_lowercase())?;
    let mut pool: Vec<usize> = list
        .iter()
        .copied()
        .filter(|i| !matched_rom_indices.contains(i))
        .collect();
    if pool.is_empty() {
        return None;
    }

    if let Some(dnum) = cand.disc_num {
        let disc_filtered: Vec<usize> = if dnum > 0 {
            let tag = format!("(disc {}", dnum + 1);
            pool.iter()
                .copied()
                .filter(|&i| dat_roms[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| {
                    let g = dat_roms[i].game_name.to_lowercase();
                    !g.contains("(disc ") || g.contains("(disc 1)")
                })
                .collect()
        };
        if !disc_filtered.is_empty() {
            pool = disc_filtered;
        }
    }

    if let Some(rev) = cand.disc_rev {
        let rev_filtered: Vec<usize> = if rev > 0 {
            let tag = format!("(rev {})", rev);
            pool.iter()
                .copied()
                .filter(|&i| dat_roms[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| !dat_roms[i].game_name.to_lowercase().contains("(rev "))
                .collect()
        };
        if !rev_filtered.is_empty() {
            pool = rev_filtered;
        }
    }

    pool.first().copied()
}

fn match_title_bucket(
    title_raw: &str,
    hints: &[&'static str],
    dat_roms: &[RomEntryView],
    by_title_key: &HashMap<String, Vec<usize>>,
    matched_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let title_key = normalize_title_key(title_raw);
    if title_key.len() < 3 {
        return None;
    }
    let bucket = by_title_key.get(&title_key)?;
    let unclaimed: Vec<usize> = bucket
        .iter()
        .copied()
        .filter(|i| !matched_rom_indices.contains(i))
        .collect();
    if unclaimed.is_empty() {
        return None;
    }
    let retail_pool: Vec<usize> = unclaimed
        .iter()
        .copied()
        .filter(|&i| dat_roms[i].classification == "retail")
        .collect();
    let pool = if !retail_pool.is_empty() {
        retail_pool
    } else {
        unclaimed
    };

    if !hints.is_empty() {
        pool.into_iter().find(|&idx| {
            let reg_lower = dat_roms[idx].region.to_lowercase();
            hints
                .iter()
                .any(|h| reg_lower.contains(&h.to_lowercase()))
        })
    } else {
        pool.iter()
            .copied()
            .find(|&idx| {
                let reg_lower = dat_roms[idx].region.to_lowercase();
                reg_lower.contains("usa") || reg_lower.contains("world")
            })
            .or_else(|| pool.first().copied())
    }
}

pub(crate) fn find_exact_hash_match<F>(
    cand: &ScannedCandidate,
    by_sha1: &HashMap<String, Vec<usize>>,
    by_md5: &HashMap<String, Vec<usize>>,
    by_crc: &HashMap<String, Vec<usize>>,
    mut accept: F,
) -> Option<usize>
where
    F: FnMut(usize, Option<Option<i64>>) -> bool,
{
    for sha in [&cand.sha1, &cand.headerless_sha1].into_iter().flatten() {
        if let Some(list) = by_sha1.get(sha) {
            if let Some(&idx) = list.iter().find(|&&i| accept(i, None)) {
                return Some(idx);
            }
        }
    }

    for md5 in [&cand.md5, &cand.headerless_md5].into_iter().flatten() {
        if let Some(list) = by_md5.get(md5) {
            if let Some(&idx) = list.iter().find(|&&i| accept(i, None)) {
                return Some(idx);
            }
        }
    }

    for (crc_opt, sz_opt) in [
        (&cand.crc, Some(cand.size)),
        (&cand.headerless_crc, cand.headerless_size),
    ] {
        if let Some(crc) = crc_opt {
            if let Some(list) = by_crc.get(crc) {
                if let Some(&idx) = list.iter().find(|&&i| accept(i, Some(sz_opt))) {
                    return Some(idx);
                }
            }
        }
    }

    None
}

fn match_candidates(dat_roms: &[RomEntryView], candidates: &[ScannedCandidate]) -> ScanOutput {
    let mut by_sha1: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_md5: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_crc: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_game_id: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_rom_name: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_title_key: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, rom) in dat_roms.iter().enumerate() {
        if let Some(ref s) = rom.sha1 {
            by_sha1.entry(s.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref m) = rom.md5 {
            by_md5.entry(m.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref c) = rom.crc {
            by_crc.entry(c.to_lowercase()).or_default().push(idx);
        }
        if let Some(gid) = rom.serial.as_deref().and_then(extract_nintendo_disc_id) {
            by_game_id.entry(gid).or_default().push(idx);
        }
        by_rom_name
            .entry(rom.rom_name.to_lowercase())
            .or_default()
            .push(idx);

        let rom_stem = strip_rom_extensions(&rom.rom_name).to_lowercase();
        if !rom_stem.is_empty() {
            by_stem.entry(rom_stem).or_default().push(idx);
        }
        let game_lower = rom.game_name.to_lowercase();
        if !game_lower.is_empty() {
            by_stem.entry(game_lower).or_default().push(idx);
        }

        let title_key = normalize_title_key(&rom.game_name);
        if title_key.len() >= 3 {
            by_title_key.entry(title_key).or_default().push(idx);
        }
    }

    let mut matched_rom_indices: HashSet<usize> = HashSet::new();
    let mut updates: Vec<ScanUpdateRow> = Vec::new();
    let mut extras: Vec<ScanExtraRow> = Vec::new();
    let mut unmatched_candidates: Vec<usize> = Vec::new();

    // Pass 1: Exact Hash Match across all candidates
    for (cand_idx, cand) in candidates.iter().enumerate() {
        let matched_idx = find_exact_hash_match(cand, &by_sha1, &by_md5, &by_crc, |i, crc_sz| {
            if matched_rom_indices.contains(&i) {
                return false;
            }
            match crc_sz {
                None => true,
                Some(sz_opt) => {
                    dat_roms[i].size.is_none()
                        || sz_opt.is_none()
                        || dat_roms[i].size == sz_opt
                }
            }
        });

        if let Some(idx) = matched_idx {
            matched_rom_indices.insert(idx);
            let rom = &dat_roms[idx];
            let display_path = match &cand.archive_member {
                Some(m) => format!("{} :: {}", cand.file_path, m),
                None => cand.file_path.clone(),
            };
            updates.push((
                rom.id,
                "have".to_string(),
                Some(display_path),
                Some(cand.size),
                cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
            ));
        } else {
            unmatched_candidates.push(cand_idx);
        }
    }

    // Pass 2: Disc Header Game ID / Filename / Normalized Title Fallback -> "bad_hash"
    for cand_idx in unmatched_candidates {
        let cand = &candidates[cand_idx];
        let lookup_name = cand
            .archive_member
            .as_deref()
            .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
            .unwrap_or(&cand.file_name);
        let lookup_lower = lookup_name.to_lowercase();
        let stem = strip_rom_extensions(lookup_name);
        let stem_lower = stem.to_lowercase();

        // 2S: Disc Header Game ID match (e.g. CISO GameCube/Wii discs)
        let mut matched_idx = match_by_disc_header(cand, dat_roms, &by_game_id, &matched_rom_indices);

        // 2A: Exact filename or stem match
        if matched_idx.is_none() {
            if let Some(list) = by_rom_name.get(&lookup_lower) {
                if let Some(&idx) = list.iter().find(|i| !matched_rom_indices.contains(i)) {
                    matched_idx = Some(idx);
                }
            }
        }
        if matched_idx.is_none() {
            if let Some(list) = by_stem.get(&stem_lower) {
                if let Some(&idx) = list.iter().find(|i| !matched_rom_indices.contains(i)) {
                    matched_idx = Some(idx);
                }
            }
        }

        // 2B: Normalized title + region match (skipping non-retail tags)
        if matched_idx.is_none() {
            let cand_class = crate::classify::classify_rom(stem, lookup_name);
            if !matches!(
                cand_class.as_str(),
                "bios" | "homebrew" | "prototype" | "hack"
            ) {
                let hints = extract_region_hints(lookup_name);
                matched_idx = match_title_bucket(
                    stem,
                    &hints,
                    dat_roms,
                    &by_title_key,
                    &matched_rom_indices,
                )
                .or_else(|| {
                    cand.disc_title.as_deref().and_then(|dt| {
                        match_title_bucket(
                            dt,
                            &hints,
                            dat_roms,
                            &by_title_key,
                            &matched_rom_indices,
                        )
                    })
                });
            }
        }

        if let Some(idx) = matched_idx {
            matched_rom_indices.insert(idx);
            let rom = &dat_roms[idx];
            let display_path = match &cand.archive_member {
                Some(m) => format!("{} :: {}", cand.file_path, m),
                None => cand.file_path.clone(),
            };
            updates.push((
                rom.id,
                "bad_hash".to_string(),
                Some(display_path),
                Some(cand.size),
                cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
            ));
        } else {
            extras.push((
                cand.file_path.clone(),
                cand.file_name.clone(),
                cand.archive_member.clone(),
                cand.size,
                cand.crc.clone(),
                cand.sha1.clone(),
                "Not found in DAT".to_string(),
            ));
        }
    }

    ScanOutput {
        updates,
        extras,
        new_cache_entries: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rom_headers() {
        assert_eq!(detect_rom_header_skip("nes", 40976, b"NES\x1a\x02\x01\x00\x00"), 16);
        assert_eq!(detect_rom_header_skip("fds", 65516, b"FDS\x1a\x01"), 16);
        assert_eq!(detect_rom_header_skip("lnx", 131136, b"LYNX\x00\x01"), 64);
        assert_eq!(detect_rom_header_skip("a78", 32896, b"\x01ATARI7800  "), 128);
        assert_eq!(detect_rom_header_skip("sfc", 1048576 + 512, b"\x00\x00\x00\x00"), 512);
        assert_eq!(detect_rom_header_skip("sfc", 1048576, b"\x00\x00\x00\x00"), 0);
    }

    #[test]
    fn normalizes_title_keys_consistently() {
        assert_eq!(
            normalize_title_key("Legend of Zelda, The - Ocarina of Time (USA)"),
            normalize_title_key("The Legend of Zelda - Ocarina of Time (Europe)")
        );
        assert_eq!(
            normalize_title_key("Pokémon Red Version (USA)"),
            "pokemonredversion"
        );
    }

    #[test]
    fn match_candidates_handles_exact_and_bad_hash() {
        let dat_roms = vec![
            RomEntryView {
                id: 10,
                system_id: 1,
                system_name: "SNES".to_string(),
                game_name: "Chrono Trigger (USA)".to_string(),
                rom_name: "Chrono Trigger (USA).sfc".to_string(),
                region: "USA".to_string(),
                size: Some(4194304),
                crc: Some("2d206bf7".to_string()),
                md5: None,
                sha1: None,
                serial: None,
                status: "missing".to_string(),
                classification: "retail".to_string(),
                matched_file_path: None,
                matched_file_size: None,
                matched_crc: None,
            },
            RomEntryView {
                id: 11,
                system_id: 1,
                system_name: "SNES".to_string(),
                game_name: "EarthBound (USA)".to_string(),
                rom_name: "EarthBound (USA).sfc".to_string(),
                region: "USA".to_string(),
                size: Some(3145728),
                crc: Some("dc9bb451".to_string()),
                md5: None,
                sha1: None,
                serial: None,
                status: "missing".to_string(),
                classification: "retail".to_string(),
                matched_file_path: None,
                matched_file_size: None,
                matched_crc: None,
            },
        ];

        let cands = vec![
            ScannedCandidate {
                file_path: "ct.sfc".to_string(),
                file_name: "ct.sfc".to_string(),
                archive_member: None,
                size: 4194304,
                crc: Some("2d206bf7".to_string()),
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
            },
            ScannedCandidate {
                file_path: "EarthBound (USA).sfc".to_string(),
                file_name: "EarthBound (USA).sfc".to_string(),
                archive_member: None,
                size: 3145728,
                crc: Some("deadbeef".to_string()),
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
            },
        ];

        let out = match_candidates(&dat_roms, &cands);
        assert_eq!(out.updates.len(), 2);
        assert_eq!(out.updates[0].0, 10);
        assert_eq!(out.updates[0].1, "have");
        assert_eq!(out.updates[1].0, 11);
        assert_eq!(out.updates[1].1, "bad_hash");
        assert!(out.extras.is_empty());
    }
}
