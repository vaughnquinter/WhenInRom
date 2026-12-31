pub mod cso;
pub mod filters;
pub mod formats;
pub mod hashing;
pub mod matcher;
pub mod verify;

use crate::error::{AppError, AppResult};
use crate::models::{AppSettings, RomEntryView, ScanProgress};
use crate::portable::resolve_tool_path;
use filters::{is_candidate_rom_file, is_ignored_dir};
use formats::inspect_file;
use matcher::match_candidates;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;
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
    pub verified_format: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScanUpdateRow {
    pub rom_id: i64,
    pub status: String,
    pub matched_file_path: Option<String>,
    pub matched_file_size: Option<i64>,
    pub matched_crc: Option<String>,
    pub matched_md5: Option<String>,
    pub matched_sha1: Option<String>,
    pub verified_format: Option<String>,
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
}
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

pub struct ScanOutput {
    pub updates: Vec<ScanUpdateRow>,
    pub extras: Vec<ScanExtraRow>,
    pub new_cache_entries: Vec<ScanCacheEntry>,
}

pub struct ScanRequest<'a> {
    pub system_id: i64,
    pub system_name: &'a str,
    pub folder: &'a Path,
    pub dat_roms: &'a [RomEntryView],
    pub settings: &'a AppSettings,
    pub scan_cache: &'a ScanCacheMap,
    pub cancel_flag: &'a AtomicBool,
}

pub fn run_scan<F>(req: &ScanRequest<'_>, on_progress: F) -> AppResult<ScanOutput>
where
    F: Fn(ScanProgress) + Sync,
{
    on_progress(ScanProgress {
        system_id: req.system_id,
        system_name: req.system_name.to_string(),
        phase: "discovering".to_string(),
        current: 0,
        total: 0,
        current_file: req.folder.display().to_string(),
    });

    let dat_extensions: HashSet<String> = req
        .dat_roms
        .iter()
        .filter_map(|r| {
            Path::new(&r.rom_name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
        })
        .collect();

    let dat_sizes: HashSet<i64> = req.dat_roms.iter().filter_map(|r| r.size).collect();
    let mut sizes_needing_sha_md5: HashSet<i64> = HashSet::new();
    let mut any_sizeless_no_crc = false;
    for r in req.dat_roms {
        if r.crc.is_none() {
            if let Some(sz) = r.size {
                sizes_needing_sha_md5.insert(sz);
            } else {
                any_sizeless_no_crc = true;
            }
        }
    }

    let files: Vec<PathBuf> = WalkDir::new(req.folder)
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
    let seven_zip = resolve_tool_path(&req.settings.seven_zip_path, &["7z.exe", "7za.exe"]);

    let per_file_results: Vec<(Vec<ScannedCandidate>, Option<ScanCacheEntry>)> = files
        .par_iter()
        .map(|path| {
            if req.cancel_flag.load(Ordering::Relaxed) {
                return (Vec::new(), None);
            }
            let idx = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if idx.is_multiple_of(10) || idx == total {
                on_progress(ScanProgress {
                    system_id: req.system_id,
                    system_name: req.system_name.to_string(),
                    phase: "hashing".to_string(),
                    current: idx,
                    total,
                    current_file: path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string(),
                });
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
                if let Some((cached_sz, cached_mtime, cached_cands)) =
                    req.scan_cache.get(&path_str)
                {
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

    if req.cancel_flag.load(Ordering::Relaxed) {
        return Err(AppError::Cancelled("Scan cancelled by user.".to_string()));
    }

    let mut candidates: Vec<ScannedCandidate> = Vec::new();
    let mut new_cache_entries: Vec<ScanCacheEntry> = Vec::new();
    for (cands, cache_opt) in per_file_results {
        candidates.extend(cands);
        if let Some(entry) = cache_opt {
            new_cache_entries.push(entry);
        }
    }

    on_progress(ScanProgress {
        system_id: req.system_id,
        system_name: req.system_name.to_string(),
        phase: "matching".to_string(),
        current: total,
        total,
        current_file: "Matching against DAT...".to_string(),
    });

    let mut output = match_candidates(req.dat_roms, &candidates);
    output.new_cache_entries = new_cache_entries;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_scan_verifies_loose_files_headlessly() {
        let tmp = tempfile::tempdir().unwrap();
        let rom_bytes = b"TEST_ROM_PAYLOAD";
        let expected_crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        std::fs::write(tmp.path().join("Test Game.sfc"), rom_bytes).unwrap();
        std::fs::write(tmp.path().join("extra.sfc"), b"UNMATCHED").unwrap();

        let dat_roms = vec![RomEntryView {
            id: 1,
            game_id: 1,
            system_id: 1,
            system_name: "SNES".to_string(),
            game_name: "Test Game (USA)".to_string(),
            rom_name: "Test Game (USA).sfc".to_string(),
            region: "USA".to_string(),
            size: Some(rom_bytes.len() as i64),
            crc: Some(expected_crc),
            md5: None,
            sha1: None,
            serial: None,
            status: "missing".to_string(),
            classification: "retail".to_string(),
            matched_file_path: None,
            matched_file_size: None,
            matched_crc: None,
            matched_md5: None,
            matched_sha1: None,
            verified_format: None,
            match_method: None,
            mismatch_reason: None,
        }];

        let settings = AppSettings {
            seven_zip_path: String::new(),
            chdman_path: String::new(),
            dolphin_tool_path: String::new(),
            ra_username: String::new(),
            ra_api_key: String::new(),
            screenscraper_username: String::new(),
            screenscraper_password: String::new(),
            screenscraper_dev_id: String::new(),
            screenscraper_dev_password: String::new(),
            igdb_client_id: String::new(),
            igdb_client_secret: String::new(),
            main_rom_folder: String::new(),
            library_mode: "managed".to_string(),
            hide_empty_consoles: false,
            one_g1r_enabled: false,
            one_g1r_region_order: "USA,World,Europe,Japan,Other".to_string(),
            one_g1r_filter_imports: false,
            inbox_folder: String::new(),
            inbox_mode: "off".to_string(),
            theme: "dark".to_string(),
            density: "comfortable".to_string(),
            dat_update_frequency: "manual".to_string(),
            auto_fetch_boxart: false,
            auto_check_app_updates: false,
        };
        let cache = HashMap::new();
        let cancel = AtomicBool::new(false);
        let req = ScanRequest {
            system_id: 1,
            system_name: "SNES",
            folder: tmp.path(),
            dat_roms: &dat_roms,
            settings: &settings,
            scan_cache: &cache,
            cancel_flag: &cancel,
        };

        let out = run_scan(&req, |_| {}).unwrap();
        assert_eq!(out.updates.len(), 1);
        assert_eq!(out.updates[0].rom_id, 1);
        assert_eq!(out.updates[0].status, "have");
        assert_eq!(out.updates[0].match_method.as_deref(), Some("exact_crc"));
        assert!(out.updates[0].mismatch_reason.is_none());
        assert_eq!(out.extras.len(), 1);
        assert_eq!(out.extras[0].1, "extra.sfc");
        assert_eq!(out.new_cache_entries.len(), 2);
    }
}
