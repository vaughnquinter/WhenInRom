use crate::db::roms::MatchedRomUpdate;
use crate::db::{DbPool, GlobalIngestRow};
use crate::error::{AppError, AppResult};
use crate::models::{
    IngestOptions, IngestPreview, IngestPreviewItem, IngestProgress, IngestResult,
    IngestResultItem,
};
use crate::portable::resolve_tool_path;
use crate::services::catalog::match_folder_to_catalog;
use crate::services::classify::classify_rom;
use crate::services::file_ops::sidecars::{
    parse_cue_referenced_files, parse_gdi_referenced_files, parse_m3u_referenced_files,
};
use crate::services::file_ops::{move_file_cross_volume, sanitize_filename, unique_dest_path};
use crate::services::one_g1r::{select_1g1r_ids, OneG1RCandidate};
use crate::services::scanner::filters::{is_candidate_rom_file, is_ignored_dir};
use crate::services::scanner::formats::{inspect_file, inspect_zip_bytes};
use crate::services::scanner::matcher::{
    classify_mismatch_reason, extract_nintendo_disc_id, extract_region_hints,
    find_exact_hash_match, find_exact_hash_match_with_method, normalize_title_key,
    strip_rom_extensions,
};
use crate::services::scanner::ScannedCandidate;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use walkdir::WalkDir;

const MAX_NESTED_ZIP_BYTES: u64 = 512 * 1024 * 1024;
static PLAN_COUNTER: AtomicUsize = AtomicUsize::new(1);

pub struct PlannedIngestEntry {
    pub id: usize,
    pub disk_path: PathBuf,
    pub archive_member: Option<String>,
    pub nested_inner_member: Option<String>,
    pub file_name: String,
    pub archive_member_name: Option<String>,
    pub archive_kind: String, // "none" | "single_zip" | "multi_zip" | "nested_zip" | "single_7z" | "other_archive"
    pub is_sidecar: bool,
    pub paired_parent_id: Option<usize>,
    pub rom_id: Option<i64>,
    pub system_id: Option<i64>,
    pub system_name: Option<String>,
    pub game_name: Option<String>,
    pub canonical_rom_name: Option<String>,
    pub target_folder: Option<PathBuf>,
    pub match_status: String, // "have" | "bad_hash" | "unmatched" | "sidecar"
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
    pub file_size: i64,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub already_in_target_folder: bool,
    pub will_create_target_folder: bool,
    pub filtered_by_1g1r: bool,
    pub skip_reason: Option<String>,
}

pub struct CachedIngestPlan {
    pub plan_id: String,
    pub preview: IngestPreview,
    pub entries: Vec<PlannedIngestEntry>,
    pub needs_link_folders: HashMap<i64, String>,
}

pub fn compute_canonical_target_name(
    canonical_rom_name: &str,
    game_name: Option<&str>,
    actual_ext: &str,
) -> String {
    let clean_rom = sanitize_filename(canonical_rom_name);
    let ext_lower = actual_ext.trim_start_matches('.').to_ascii_lowercase();
    if ext_lower.is_empty() {
        return clean_rom;
    }
    let rom_ext = Path::new(&clean_rom)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if rom_ext == ext_lower {
        return clean_rom;
    }
    let is_disc_container = matches!(
        ext_lower.as_str(),
        "chd" | "rvz" | "wia" | "cso" | "zso" | "ciso"
    );
    if is_disc_container {
        if let Some(gn) = game_name {
            let clean_game = sanitize_filename(gn);
            if !clean_game.is_empty() {
                return format!("{clean_game}.{ext_lower}");
            }
        }
    }
    let stem = Path::new(&clean_rom)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&clean_rom);
    format!("{stem}.{ext_lower}")
}

fn copy_file_creating_parents(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Err(e) = fs::copy(src, dst) {
        let _ = fs::remove_file(dst);
        return Err(e);
    }
    Ok(())
}

fn extract_single_7z_member(
    archive_path: &Path,
    target_member: &str,
    dst: &Path,
) -> std::io::Result<bool> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let dest_dir = archive_path.parent().unwrap_or_else(|| Path::new("."));
    let mut extracted = false;
    let mut copy_err: Option<std::io::Error> = None;
    let _ = sevenz_rust2::decompress_file_with_extract_fn(
        archive_path,
        dest_dir,
        |entry, reader, _| {
            if entry.is_directory() {
                return Ok(true);
            }
            if entry.name() == target_member {
                match File::create(dst).and_then(|mut out| std::io::copy(reader, &mut out)) {
                    Ok(_) => extracted = true,
                    Err(e) => {
                        let _ = fs::remove_file(dst);
                        copy_err = Some(e);
                    }
                }
                return Ok(false);
            }
            Ok(true)
        },
    );
    if let Some(e) = copy_err {
        return Err(e);
    }
    Ok(extracted)
}

#[cfg(not(test))]
fn trash_file_safe(path: &Path) -> std::io::Result<()> {
    crate::services::platform::move_to_trash(path)
        .map_err(|e| std::io::Error::other(e.to_string()))
}

#[cfg(test)]
fn trash_file_safe(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn file_ext_lower(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_sidecar_path(p: &Path) -> bool {
    p.extension()
        .and_then(|s| s.to_str())
        .map(|e| {
            matches!(
                e.to_lowercase().as_str(),
                "cue" | "gdi" | "m3u" | "sbi" | "ccd" | "sub" | "mds"
            )
        })
        .unwrap_or(false)
}

fn conflict_exists(target_dir: Option<&Path>, file_name: &str, src_path: &Path) -> bool {
    let Some(dir) = target_dir else {
        return false;
    };
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return false;
    }
    !candidate
        .to_string_lossy()
        .eq_ignore_ascii_case(&src_path.to_string_lossy())
}

fn make_preview_item(
    entry: &PlannedIngestEntry,
    existing_conflict: bool,
    existing_canonical_conflict: bool,
    existing_unzipped_conflict: bool,
    existing_unzipped_canonical_conflict: bool,
) -> IngestPreviewItem {
    let source_path = match (&entry.archive_member, &entry.nested_inner_member) {
        (Some(m), Some(inner)) => format!("{} :: {} :: {}", entry.disk_path.display(), m, inner),
        (Some(m), None) => format!("{} :: {}", entry.disk_path.display(), m),
        _ => entry.disk_path.display().to_string(),
    };
    IngestPreviewItem {
        id: entry.id,
        file_name: entry.file_name.clone(),
        source_path,
        archive_kind: entry.archive_kind.clone(),
        archive_member_name: entry.archive_member_name.clone(),
        is_sidecar: entry.is_sidecar,
        paired_parent_id: entry.paired_parent_id,
        file_size: entry.file_size,
        crc: entry.crc.clone(),
        md5: entry.md5.clone(),
        sha1: entry.sha1.clone(),
        rom_id: entry.rom_id,
        system_id: entry.system_id,
        system_name: entry.system_name.clone(),
        game_name: entry.game_name.clone(),
        canonical_rom_name: entry.canonical_rom_name.clone(),
        target_folder: entry.target_folder.as_ref().map(|p| p.display().to_string()),
        match_status: entry.match_status.clone(),
        match_method: entry.match_method.clone(),
        mismatch_reason: entry.mismatch_reason.clone(),
        already_in_target_folder: entry.already_in_target_folder,
        will_create_target_folder: entry.will_create_target_folder,
        filtered_by_1g1r: entry.filtered_by_1g1r,
        existing_conflict,
        existing_canonical_conflict,
        existing_unzipped_conflict,
        existing_unzipped_canonical_conflict,
        skip_reason: entry.skip_reason.clone(),
    }
}

fn compute_conflicts(
    target_dir: Option<&Path>,
    src_path: &Path,
    default_name: &str,
    archive_member_name: Option<&str>,
    canonical_rom_name: Option<&str>,
    game_name: Option<&str>,
) -> (bool, bool, bool, bool) {
    let existing_conflict = conflict_exists(target_dir, default_name, src_path);
    let existing_canonical_conflict = if let Some(canon) = canonical_rom_name {
        let name = compute_canonical_target_name(canon, game_name, &file_ext_lower(default_name));
        conflict_exists(target_dir, &name, src_path)
    } else {
        false
    };
    let (existing_unzipped_conflict, existing_unzipped_canonical_conflict) =
        if let Some(member) = archive_member_name {
            let uc = conflict_exists(target_dir, member, src_path);
            let ucc = if let Some(canon) = canonical_rom_name {
                let name = compute_canonical_target_name(canon, game_name, &file_ext_lower(member));
                conflict_exists(target_dir, &name, src_path)
            } else {
                false
            };
            (uc, ucc)
        } else {
            (false, false)
        };
    (
        existing_conflict,
        existing_canonical_conflict,
        existing_unzipped_conflict,
        existing_unzipped_canonical_conflict,
    )
}

fn validate_target_folder(
    target_folder: Option<&Path>,
    system_name: &str,
) -> Result<bool, String> {
    let Some(dir) = target_folder else {
        return Err(format!("No ROM folder linked for {system_name}"));
    };
    if dir.is_dir() {
        return Ok(false);
    }
    if dir.exists() {
        return Err("Linked system folder path points to a file, not a directory".to_string());
    }
    let mut found_existing_ancestor = false;
    for ancestor in dir.ancestors().skip(1) {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        if ancestor.exists() {
            found_existing_ancestor = true;
            if !ancestor.is_dir() {
                return Err(
                    "Linked system folder cannot be created because a parent path is a file"
                        .to_string(),
                );
            }
            break;
        }
    }
    if dir.is_absolute() && !found_existing_ancestor {
        return Err("Linked system folder drive is not available on disk".to_string());
    }
    Ok(true)
}

pub fn ingest_dropped_paths<F>(
    db_pool: &DbPool,
    paths: Vec<String>,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<IngestResult>
where
    F: Fn(IngestProgress) + Sync,
{
    ingest_dropped_paths_with_options(db_pool, paths, cancel_flag, false, on_progress)
}

pub fn ingest_dropped_paths_with_options<F>(
    db_pool: &DbPool,
    paths: Vec<String>,
    cancel_flag: &AtomicBool,
    verified_only: bool,
    on_progress: F,
) -> AppResult<IngestResult>
where
    F: Fn(IngestProgress) + Sync,
{
    let plan = build_ingest_plan(db_pool, paths, cancel_flag, &on_progress)?;
    let options = IngestOptions {
        verified_only,
        apply_1g1r_filter: plan.preview.default_apply_1g1r,
        ..IngestOptions::default()
    };
    execute_ingest_plan(db_pool, &plan, &options, None, cancel_flag, on_progress)
}

pub fn build_ingest_plan<F>(
    db_pool: &DbPool,
    paths: Vec<String>,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<CachedIngestPlan>
where
    F: Fn(IngestProgress) + Sync,
{
    on_progress(IngestProgress {
        phase: "discovering".to_string(),
        current: 0,
        total: 0,
        current_file: "Scanning dropped items...".to_string(),
        moved_count: 0,
        skipped_count: 0,
        unmatched_count: 0,
    });

    let (systems, settings, global_rows) = db_pool.read(|db| {
        let systems = db.get_systems()?;
        let settings = db.get_settings()?;
        let global_rows = db.get_global_ingest_index()?;
        Ok((systems, settings, global_rows))
    })?;

    if global_rows.is_empty() {
        return Err(AppError::InvalidInput(
            "No DATs imported yet. Import or preload DATs in Settings first.".to_string(),
        ));
    }

    let mut folder_by_sys_id: HashMap<i64, String> = HashMap::new();
    let mut needs_link_folders: HashMap<i64, String> = HashMap::new();
    let is_managed =
        settings.library_mode == "managed" && !settings.main_rom_folder.trim().is_empty();
    for s in systems {
        if let Some(f) = s.rom_folder.filter(|f| !f.trim().is_empty()) {
            folder_by_sys_id.insert(s.id, f);
        } else if is_managed {
            let target = PathBuf::from(&settings.main_rom_folder)
                .join(sanitize_filename(&s.name))
                .display()
                .to_string();
            folder_by_sys_id.insert(s.id, target.clone());
            needs_link_folders.insert(s.id, target);
        }
    }

    let (index, dat_sizes, sizes_needing_sha_md5, any_sizeless_no_crc, dat_extensions) =
        build_global_matcher_index(global_rows);

    let one_g1r_winners: Option<HashSet<i64>> = if settings.one_g1r_enabled {
        Some(select_1g1r_ids(
            index.rows.iter().map(|r| OneG1RCandidate {
                id: r.rom_id,
                system_id: r.system_id,
                game_name: &r.game_name,
                rom_name: &r.rom_name,
                region: &r.region,
                status: "missing",
            }),
            &settings.one_g1r_region_order,
        ))
    } else {
        None
    };
    let default_apply_1g1r = settings.one_g1r_enabled && settings.one_g1r_filter_imports;

    let mut files: Vec<PathBuf> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut sidecar_files: Vec<PathBuf> = Vec::new();
    let mut seen_sidecars: HashSet<String> = HashSet::new();
    let mut source_dirs: HashSet<PathBuf> = HashSet::new();

    for raw in paths {
        let p = PathBuf::from(&raw);
        if p.is_file() {
            if is_sidecar_path(&p) {
                let key = p.to_string_lossy().to_lowercase();
                if seen_sidecars.insert(key) {
                    sidecar_files.push(p);
                }
            } else if is_candidate_rom_file(&p, &dat_extensions) {
                if let Some(parent) = p.parent() {
                    source_dirs.insert(parent.to_path_buf());
                }
                let key = p.to_string_lossy().to_lowercase();
                if seen_paths.insert(key) {
                    files.push(p);
                }
            }
        } else if p.is_dir() {
            for entry in WalkDir::new(&p)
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
            {
                let fp = entry.into_path();
                if is_sidecar_path(&fp) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_sidecars.insert(key) {
                        sidecar_files.push(fp);
                    }
                } else if is_candidate_rom_file(&fp, &dat_extensions) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_paths.insert(key) {
                        files.push(fp);
                    }
                }
            }
        }
    }

    for dir in source_dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let fp = entry.path();
                if fp.is_file() && is_sidecar_path(&fp) {
                    let key = fp.to_string_lossy().to_lowercase();
                    if seen_sidecars.insert(key) {
                        sidecar_files.push(fp);
                    }
                }
            }
        }
    }

    let total = files.len();
    let counter = AtomicUsize::new(0);
    let seven_zip = resolve_tool_path(&settings.seven_zip_path, &["7z.exe", "7za.exe"]);

    let inspected: Vec<(PathBuf, Vec<ScannedCandidate>)> = files
        .par_iter()
        .map(|path| {
            if cancel_flag.load(Ordering::Relaxed) {
                return (path.clone(), Vec::new());
            }
            let idx = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if idx.is_multiple_of(5) || idx == total {
                on_progress(IngestProgress {
                    phase: "hashing".to_string(),
                    current: idx,
                    total,
                    current_file: path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string(),
                    moved_count: 0,
                    skipped_count: 0,
                    unmatched_count: 0,
                });
            }
            let cands = inspect_file(
                path,
                &seven_zip,
                &dat_sizes,
                &sizes_needing_sha_md5,
                any_sizeless_no_crc,
            );
            (path.clone(), cands)
        })
        .collect();

    if cancel_flag.load(Ordering::Relaxed) {
        return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
    }

    on_progress(IngestProgress {
        phase: "matching".to_string(),
        current: total,
        total,
        current_file: "Matching files against imported DATs...".to_string(),
        moved_count: 0,
        skipped_count: 0,
        unmatched_count: 0,
    });

    let mut entries: Vec<PlannedIngestEntry> = Vec::new();
    let mut preview_items: Vec<IngestPreviewItem> = Vec::new();
    let mut claimed_rom_indices: HashSet<usize> = HashSet::new();
    let mut parent_by_file: HashMap<(String, String), (usize, PathBuf, String)> = HashMap::new();
    let mut parent_by_stem: HashMap<(String, String), (usize, PathBuf, String)> = HashMap::new();
    let mut next_id = 0usize;

    let mut push_entry = |entry: PlannedIngestEntry, conflicts: (bool, bool, bool, bool)| {
        let item = make_preview_item(&entry, conflicts.0, conflicts.1, conflicts.2, conflicts.3);
        entries.push(entry);
        preview_items.push(item);
    };

    for (src_path, cands) in inspected {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
        }

        let file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let disk_size = fs::metadata(&src_path).map(|m| m.len() as i64).unwrap_or(0);
        let ext_lower = file_ext_lower(&file_name);
        let is_zip = ext_lower == "zip";
        let is_7z = ext_lower == "7z";

        if cands.is_empty() {
            let id = next_id;
            next_id += 1;
            push_entry(
                PlannedIngestEntry {
                    id,
                    disk_path: src_path,
                    archive_member: None,
                    nested_inner_member: None,
                    file_name,
                    archive_member_name: None,
                    archive_kind: "none".to_string(),
                    is_sidecar: false,
                    paired_parent_id: None,
                    rom_id: None,
                    system_id: None,
                    system_name: None,
                    game_name: None,
                    canonical_rom_name: None,
                    target_folder: None,
                    match_status: "unmatched".to_string(),
                    match_method: None,
                    mismatch_reason: None,
                    file_size: disk_size,
                    crc: None,
                    md5: None,
                    sha1: None,
                    already_in_target_folder: false,
                    will_create_target_folder: false,
                    filtered_by_1g1r: false,
                    skip_reason: Some("Could not read or hash file".to_string()),
                },
                (false, false, false, false),
            );
            continue;
        }

        let has_nested_zip = is_zip
            && cands.iter().any(|c| {
                c.archive_member
                    .as_deref()
                    .map(|m| m.to_ascii_lowercase().ends_with(".zip"))
                    .unwrap_or(false)
            });

        if (cands.len() > 1 && is_zip) || has_nested_zip {
            let Ok(zip_file) = File::open(&src_path) else {
                let id = next_id;
                next_id += 1;
                push_entry(
                    PlannedIngestEntry {
                        id,
                        disk_path: src_path,
                        archive_member: None,
                        nested_inner_member: None,
                        file_name,
                        archive_member_name: None,
                        archive_kind: "multi_zip".to_string(),
                        is_sidecar: false,
                        paired_parent_id: None,
                        rom_id: None,
                        system_id: None,
                        system_name: None,
                        game_name: None,
                        canonical_rom_name: None,
                        target_folder: None,
                        match_status: "unmatched".to_string(),
                        match_method: None,
                        mismatch_reason: None,
                        file_size: disk_size,
                        crc: None,
                        md5: None,
                        sha1: None,
                        already_in_target_folder: false,
                        will_create_target_folder: false,
                        filtered_by_1g1r: false,
                        skip_reason: Some("Could not open ZIP archive".to_string()),
                    },
                    (false, false, false, false),
                );
                continue;
            };
            let Ok(mut archive) = zip::ZipArchive::new(zip_file) else {
                let id = next_id;
                next_id += 1;
                push_entry(
                    PlannedIngestEntry {
                        id,
                        disk_path: src_path,
                        archive_member: None,
                        nested_inner_member: None,
                        file_name,
                        archive_member_name: None,
                        archive_kind: "multi_zip".to_string(),
                        is_sidecar: false,
                        paired_parent_id: None,
                        rom_id: None,
                        system_id: None,
                        system_name: None,
                        game_name: None,
                        canonical_rom_name: None,
                        target_folder: None,
                        match_status: "unmatched".to_string(),
                        match_method: None,
                        mismatch_reason: None,
                        file_size: disk_size,
                        crc: None,
                        md5: None,
                        sha1: None,
                        already_in_target_folder: false,
                        will_create_target_folder: false,
                        filtered_by_1g1r: false,
                        skip_reason: Some("Invalid ZIP archive".to_string()),
                    },
                    (false, false, false, false),
                );
                continue;
            };

            for cand in &cands {
                let Some(ref member_name) = cand.archive_member else {
                    continue;
                };
                if !is_candidate_rom_file(Path::new(member_name), &dat_extensions) {
                    continue;
                }
                let member_fname = Path::new(member_name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(sanitize_filename)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| sanitize_filename(member_name));

                let is_nested_zip = member_name.to_ascii_lowercase().ends_with(".zip");
                if is_nested_zip {
                    let read_res = (|| -> Result<Vec<u8>, String> {
                        let mut entry = archive
                            .by_name(member_name)
                            .map_err(|e| format!("Could not read nested ZIP: {e}"))?;
                        if entry.size() > MAX_NESTED_ZIP_BYTES {
                            return Err("Nested ZIP exceeds 512 MB in-memory limit".to_string());
                        }
                        let mut buf = Vec::with_capacity(entry.size() as usize);
                        entry
                            .read_to_end(&mut buf)
                            .map_err(|e| format!("Could not read nested ZIP: {e}"))?;
                        Ok(buf)
                    })();

                    let inner_bytes = match read_res {
                        Ok(b) => b,
                        Err(reason) => {
                            let id = next_id;
                            next_id += 1;
                            push_entry(
                                PlannedIngestEntry {
                                    id,
                                    disk_path: src_path.clone(),
                                    archive_member: Some(member_name.clone()),
                                    nested_inner_member: None,
                                    file_name: member_fname,
                                    archive_member_name: None,
                                    archive_kind: "nested_zip".to_string(),
                                    is_sidecar: false,
                                    paired_parent_id: None,
                                    rom_id: None,
                                    system_id: None,
                                    system_name: None,
                                    game_name: None,
                                    canonical_rom_name: None,
                                    target_folder: None,
                                    match_status: "unmatched".to_string(),
                                    match_method: None,
                                    mismatch_reason: None,
                                    file_size: cand.size,
                                    crc: cand.crc.clone(),
                                    md5: cand.md5.clone(),
                                    sha1: cand.sha1.clone(),
                                    already_in_target_folder: false,
                                    will_create_target_folder: false,
                                    filtered_by_1g1r: false,
                                    skip_reason: Some(reason),
                                },
                                (false, false, false, false),
                            );
                            continue;
                        }
                    };

                    let inner_cands = inspect_zip_bytes(&inner_bytes, &member_fname);
                    let mut inner_match = None;
                    for inner_cand in &inner_cands {
                        if let Some((i, st, method)) = find_global_candidate_match(
                            inner_cand,
                            &src_path,
                            &index,
                            &claimed_rom_indices,
                        ) {
                            let reason = (st != "have").then(|| {
                                let dup = is_duplicate_hash_hit(
                                    inner_cand,
                                    &index,
                                    &claimed_rom_indices,
                                );
                                classify_mismatch_reason(inner_cand, index.rows[i].size, dup)
                                    .to_string()
                            });
                            inner_match = Some((i, st, method, reason, inner_cand.clone()));
                            break;
                        }
                    }

                    let id = next_id;
                    next_id += 1;
                    if let Some((idx, match_status, match_method, mismatch_reason, inner_cand)) =
                        inner_match
                    {
                        claimed_rom_indices.insert(idx);
                        let row = &index.rows[idx];
                        let target_folder = folder_by_sys_id.get(&row.system_id).map(PathBuf::from);
                        let (will_create_target_folder, skip_reason) =
                            match validate_target_folder(target_folder.as_deref(), &row.system_name)
                            {
                                Ok(will_create) => (will_create, None),
                                Err(reason) => (false, Some(reason)),
                            };
                        let filtered_by_1g1r = one_g1r_winners
                            .as_ref()
                            .is_some_and(|w| !w.contains(&row.rom_id));
                        let inner_member_name = inner_cand
                            .archive_member
                            .as_deref()
                            .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
                            .map(sanitize_filename)
                            .filter(|s| !s.is_empty());
                        let conflicts = compute_conflicts(
                            target_folder.as_deref(),
                            &src_path,
                            &member_fname,
                            inner_member_name.as_deref(),
                            Some(&row.rom_name),
                            Some(&row.game_name),
                        );
                        push_entry(
                            PlannedIngestEntry {
                                id,
                                disk_path: src_path.clone(),
                                archive_member: Some(member_name.clone()),
                                nested_inner_member: inner_cand.archive_member.clone(),
                                file_name: member_fname,
                                archive_member_name: inner_member_name,
                                archive_kind: "nested_zip".to_string(),
                                is_sidecar: false,
                                paired_parent_id: None,
                                rom_id: Some(row.rom_id),
                                system_id: Some(row.system_id),
                                system_name: Some(row.system_name.clone()),
                                game_name: Some(row.game_name.clone()),
                                canonical_rom_name: Some(row.rom_name.clone()),
                                target_folder,
                                match_status: match_status.to_string(),
                                match_method: Some(match_method.to_string()),
                                mismatch_reason,
                                file_size: inner_cand.size,
                                crc: inner_cand
                                    .crc
                                    .clone()
                                    .or_else(|| inner_cand.headerless_crc.clone()),
                                md5: inner_cand
                                    .md5
                                    .clone()
                                    .or_else(|| inner_cand.headerless_md5.clone()),
                                sha1: inner_cand
                                    .sha1
                                    .clone()
                                    .or_else(|| inner_cand.headerless_sha1.clone()),
                                already_in_target_folder: false,
                                will_create_target_folder,
                                filtered_by_1g1r,
                                skip_reason,
                            },
                            conflicts,
                        );
                    } else {
                        push_entry(
                            PlannedIngestEntry {
                                id,
                                disk_path: src_path.clone(),
                                archive_member: Some(member_name.clone()),
                                nested_inner_member: None,
                                file_name: member_fname,
                                archive_member_name: None,
                                archive_kind: "nested_zip".to_string(),
                                is_sidecar: false,
                                paired_parent_id: None,
                                rom_id: None,
                                system_id: None,
                                system_name: None,
                                game_name: None,
                                canonical_rom_name: None,
                                target_folder: None,
                                match_status: "unmatched".to_string(),
                                match_method: None,
                                mismatch_reason: None,
                                file_size: cand.size,
                                crc: cand.crc.clone(),
                                md5: cand.md5.clone(),
                                sha1: cand.sha1.clone(),
                                already_in_target_folder: false,
                                will_create_target_folder: false,
                                filtered_by_1g1r: false,
                                skip_reason: None,
                            },
                            (false, false, false, false),
                        );
                    }
                } else {
                    let id = next_id;
                    next_id += 1;
                    if let Some((idx, match_status, match_method)) =
                        find_global_candidate_match(cand, &src_path, &index, &claimed_rom_indices)
                    {
                        let mismatch_reason = (match_status != "have").then(|| {
                            let dup = is_duplicate_hash_hit(cand, &index, &claimed_rom_indices);
                            classify_mismatch_reason(cand, index.rows[idx].size, dup).to_string()
                        });
                        claimed_rom_indices.insert(idx);
                        let row = &index.rows[idx];
                        let target_folder = folder_by_sys_id.get(&row.system_id).map(PathBuf::from);
                        let (will_create_target_folder, skip_reason) =
                            match validate_target_folder(target_folder.as_deref(), &row.system_name)
                            {
                                Ok(will_create) => (will_create, None),
                                Err(reason) => (false, Some(reason)),
                            };
                        let filtered_by_1g1r = one_g1r_winners
                            .as_ref()
                            .is_some_and(|w| !w.contains(&row.rom_id));
                        let conflicts = compute_conflicts(
                            target_folder.as_deref(),
                            &src_path,
                            &member_fname,
                            Some(&member_fname),
                            Some(&row.rom_name),
                            Some(&row.game_name),
                        );
                        push_entry(
                            PlannedIngestEntry {
                                id,
                                disk_path: src_path.clone(),
                                archive_member: Some(member_name.clone()),
                                nested_inner_member: None,
                                file_name: member_fname.clone(),
                                archive_member_name: Some(member_fname),
                                archive_kind: "multi_zip".to_string(),
                                is_sidecar: false,
                                paired_parent_id: None,
                                rom_id: Some(row.rom_id),
                                system_id: Some(row.system_id),
                                system_name: Some(row.system_name.clone()),
                                game_name: Some(row.game_name.clone()),
                                canonical_rom_name: Some(row.rom_name.clone()),
                                target_folder,
                                match_status: match_status.to_string(),
                                match_method: Some(match_method.to_string()),
                                mismatch_reason,
                                file_size: cand.size,
                                crc: cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                                md5: cand.md5.clone().or_else(|| cand.headerless_md5.clone()),
                                sha1: cand.sha1.clone().or_else(|| cand.headerless_sha1.clone()),
                                already_in_target_folder: false,
                                will_create_target_folder,
                                filtered_by_1g1r,
                                skip_reason,
                            },
                            conflicts,
                        );
                    } else {
                        push_entry(
                            PlannedIngestEntry {
                                id,
                                disk_path: src_path.clone(),
                                archive_member: Some(member_name.clone()),
                                nested_inner_member: None,
                                file_name: member_fname,
                                archive_member_name: None,
                                archive_kind: "multi_zip".to_string(),
                                is_sidecar: false,
                                paired_parent_id: None,
                                rom_id: None,
                                system_id: None,
                                system_name: None,
                                game_name: None,
                                canonical_rom_name: None,
                                target_folder: None,
                                match_status: "unmatched".to_string(),
                                match_method: None,
                                mismatch_reason: None,
                                file_size: cand.size,
                                crc: cand.crc.clone(),
                                md5: cand.md5.clone(),
                                sha1: cand.sha1.clone(),
                                already_in_target_folder: false,
                                will_create_target_folder: false,
                                filtered_by_1g1r: false,
                                skip_reason: None,
                            },
                            (false, false, false, false),
                        );
                    }
                }
            }
            continue;
        }

        let mut matched: Option<(usize, &'static str, &'static str, &ScannedCandidate)> = None;
        for cand in &cands {
            if let Some((idx, st, method)) =
                find_global_candidate_match(cand, &src_path, &index, &claimed_rom_indices)
            {
                matched = Some((idx, st, method, cand));
                break;
            }
        }

        let id = next_id;
        next_id += 1;

        let Some((idx, match_status, match_method, cand)) = matched else {
            let first = &cands[0];
            let archive_kind = if cands.len() == 1 && is_zip && first.archive_member.is_some() {
                "single_zip"
            } else if cands.len() == 1 && is_7z && first.archive_member.is_some() {
                "single_7z"
            } else if first.archive_member.is_some() {
                "other_archive"
            } else {
                "none"
            };
            push_entry(
                PlannedIngestEntry {
                    id,
                    disk_path: src_path,
                    archive_member: first.archive_member.clone(),
                    nested_inner_member: None,
                    file_name,
                    archive_member_name: None,
                    archive_kind: archive_kind.to_string(),
                    is_sidecar: false,
                    paired_parent_id: None,
                    rom_id: None,
                    system_id: None,
                    system_name: None,
                    game_name: None,
                    canonical_rom_name: None,
                    target_folder: None,
                    match_status: "unmatched".to_string(),
                    match_method: None,
                    mismatch_reason: None,
                    file_size: first.size,
                    crc: first.crc.clone().or_else(|| first.headerless_crc.clone()),
                    md5: first.md5.clone().or_else(|| first.headerless_md5.clone()),
                    sha1: first.sha1.clone().or_else(|| first.headerless_sha1.clone()),
                    already_in_target_folder: false,
                    will_create_target_folder: false,
                    filtered_by_1g1r: false,
                    skip_reason: None,
                },
                (false, false, false, false),
            );
            continue;
        };

        let mismatch_reason = (match_status != "have").then(|| {
            let dup = is_duplicate_hash_hit(cand, &index, &claimed_rom_indices);
            classify_mismatch_reason(cand, index.rows[idx].size, dup).to_string()
        });
        claimed_rom_indices.insert(idx);
        let row = &index.rows[idx];
        let target_folder = folder_by_sys_id.get(&row.system_id).map(PathBuf::from);
        let filtered_by_1g1r = one_g1r_winners
            .as_ref()
            .is_some_and(|w| !w.contains(&row.rom_id));

        let archive_kind = if cands.len() == 1 && is_zip && cand.archive_member.is_some() {
            "single_zip"
        } else if cands.len() == 1 && is_7z && cand.archive_member.is_some() {
            "single_7z"
        } else if cands.len() > 1 || (cand.archive_member.is_some() && !is_zip) {
            "other_archive"
        } else {
            "none"
        };
        let archive_member_name = cand
            .archive_member
            .as_deref()
            .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
            .map(sanitize_filename)
            .filter(|s| !s.is_empty());

        let already_in_target_folder = target_folder
            .as_ref()
            .is_some_and(|d| d.is_dir() && src_path.starts_with(d));

        let (will_create_target_folder, skip_reason) =
            match validate_target_folder(target_folder.as_deref(), &row.system_name) {
                Ok(will_create) => {
                    if archive_kind == "other_archive" {
                        (
                            will_create,
                            Some("Multi-file or non-ZIP archive — sort manually".to_string()),
                        )
                    } else {
                        (will_create, None)
                    }
                }
                Err(reason) => (false, Some(reason)),
            };

        if let (Some(parent), Some(tdir)) = (src_path.parent(), target_folder.as_ref()) {
            if skip_reason.is_none() && !already_in_target_folder {
                let dir_key = parent.to_string_lossy().to_lowercase();
                parent_by_file.insert(
                    (dir_key.clone(), file_name.to_lowercase()),
                    (id, tdir.to_path_buf(), row.system_name.clone()),
                );
                if let Some(stem) = src_path.file_stem().and_then(|s| s.to_str()) {
                    parent_by_stem.insert(
                        (dir_key, stem.to_lowercase()),
                        (id, tdir.to_path_buf(), row.system_name.clone()),
                    );
                }
            }
        }

        let conflicts = if already_in_target_folder {
            (false, false, false, false)
        } else {
            compute_conflicts(
                target_folder.as_deref(),
                &src_path,
                &file_name,
                archive_member_name.as_deref(),
                Some(&row.rom_name),
                Some(&row.game_name),
            )
        };

        push_entry(
            PlannedIngestEntry {
                id,
                disk_path: src_path,
                archive_member: cand.archive_member.clone(),
                nested_inner_member: None,
                file_name,
                archive_member_name,
                archive_kind: archive_kind.to_string(),
                is_sidecar: false,
                paired_parent_id: None,
                rom_id: Some(row.rom_id),
                system_id: Some(row.system_id),
                system_name: Some(row.system_name.clone()),
                game_name: Some(row.game_name.clone()),
                canonical_rom_name: Some(row.rom_name.clone()),
                target_folder,
                match_status: match_status.to_string(),
                match_method: Some(match_method.to_string()),
                mismatch_reason,
                file_size: cand.size,
                crc: cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                md5: cand.md5.clone().or_else(|| cand.headerless_md5.clone()),
                sha1: cand.sha1.clone().or_else(|| cand.headerless_sha1.clone()),
                already_in_target_folder,
                will_create_target_folder,
                filtered_by_1g1r,
                skip_reason,
            },
            conflicts,
        );
    }

    for sc_path in sidecar_files {
        let Some(sc_parent) = sc_path.parent() else {
            continue;
        };
        let sc_dir_key = sc_parent.to_string_lossy().to_lowercase();
        let sc_name = sc_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let sc_ext = file_ext_lower(&sc_name);
        let sc_size = fs::metadata(&sc_path).map(|m| m.len() as i64).unwrap_or(0);

        let dest_opt: Option<(usize, PathBuf, String)> = match sc_ext.as_str() {
            "cue" => parse_cue_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| {
                    parent_by_file
                        .get(&(sc_dir_key.clone(), ref_name))
                        .cloned()
                }),
            "gdi" => parse_gdi_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| {
                    parent_by_file
                        .get(&(sc_dir_key.clone(), ref_name))
                        .cloned()
                }),
            "m3u" => parse_m3u_referenced_files(&sc_path)
                .into_iter()
                .find_map(|ref_name| {
                    parent_by_file
                        .get(&(sc_dir_key.clone(), ref_name.clone()))
                        .cloned()
                        .or_else(|| {
                            let ref_stem = Path::new(&ref_name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_lowercase();
                            parent_by_stem
                                .get(&(sc_dir_key.clone(), ref_stem))
                                .cloned()
                        })
                }),
            _ => sc_path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|stem| {
                    parent_by_stem
                        .get(&(sc_dir_key.clone(), stem.to_lowercase()))
                        .cloned()
                }),
        };

        let Some((parent_id, target_dir, sys_name)) = dest_opt else {
            continue;
        };
        let id = next_id;
        next_id += 1;
        let will_create_target_folder = !target_dir.is_dir();
        let existing_conflict = conflict_exists(Some(&target_dir), &sc_name, &sc_path);
        push_entry(
            PlannedIngestEntry {
                id,
                disk_path: sc_path,
                archive_member: None,
                nested_inner_member: None,
                file_name: sc_name,
                archive_member_name: None,
                archive_kind: "none".to_string(),
                is_sidecar: true,
                paired_parent_id: Some(parent_id),
                rom_id: None,
                system_id: None,
                system_name: Some(sys_name),
                game_name: None,
                canonical_rom_name: None,
                target_folder: Some(target_dir),
                match_status: "sidecar".to_string(),
                match_method: None,
                mismatch_reason: None,
                file_size: sc_size,
                crc: None,
                md5: None,
                sha1: None,
                already_in_target_folder: false,
                will_create_target_folder,
                filtered_by_1g1r: false,
                skip_reason: None,
            },
            (existing_conflict, false, false, false),
        );
    }

    let plan_id = format!(
        "ingest-{}-{}",
        crate::portable::now_epoch_string(),
        PLAN_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let preview = IngestPreview {
        plan_id: plan_id.clone(),
        total_files: total,
        default_apply_1g1r,
        items: preview_items,
    };
    Ok(CachedIngestPlan {
        plan_id,
        preview,
        entries,
        needs_link_folders,
    })
}

pub fn execute_ingest_plan<F>(
    db_pool: &DbPool,
    plan: &CachedIngestPlan,
    options: &IngestOptions,
    selected_ids: Option<&HashSet<usize>>,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<IngestResult>
where
    F: Fn(IngestProgress) + Sync,
{
    let is_copy = options.transfer_mode == "copy";
    let conflict_policy = options.conflict_policy.as_str();
    let total = plan.entries.len();

    let mut items: Vec<IngestResultItem> = Vec::new();
    let mut moved_count = 0usize;
    let mut skipped_count = 0usize;
    let mut unmatched_count = 0usize;
    let mut error_count = 0usize;
    let mut db_updates: Vec<MatchedRomUpdate> = Vec::new();
    let mut journal_entries: Vec<(String, String, String)> = Vec::new();
    let mut linked_systems: HashMap<i64, String> = HashMap::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut processed_parent_ids: HashSet<usize> = HashSet::new();

    let resolve_dest = |dir: &Path,
                        desired_name: &str,
                        src_path: &Path,
                        claimed_set: &mut HashSet<String>|
     -> Result<PathBuf, (String, &'static str)> {
        let candidate = dir.join(desired_name);
        let key = candidate.to_string_lossy().to_lowercase();
        let same_file = candidate
            .to_string_lossy()
            .eq_ignore_ascii_case(&src_path.to_string_lossy());
        if claimed_set.contains(&key) {
            if conflict_policy == "keep_both" {
                return unique_dest_path(dir, desired_name, claimed_set)
                    .map_err(|e| (e.to_string(), "error"));
            }
            return Err((
                "Another file in this batch already claimed the same filename".to_string(),
                "skipped",
            ));
        }
        if candidate.exists() && !same_file {
            match conflict_policy {
                "overwrite" => {
                    if let Err(e) = trash_file_safe(&candidate) {
                        return Err((
                            format!("Could not replace existing file: {e}"),
                            "error",
                        ));
                    }
                    claimed_set.insert(key);
                    Ok(candidate)
                }
                "keep_both" => unique_dest_path(dir, desired_name, claimed_set)
                    .map_err(|e| (e.to_string(), "error")),
                _ => Err((
                    "File already exists in destination folder".to_string(),
                    "skipped",
                )),
            }
        } else {
            claimed_set.insert(key);
            Ok(candidate)
        }
    };

    for (idx, entry) in plan.entries.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            if !db_updates.is_empty() {
                let _ = db_pool.write(|db| db.mark_roms_matched(&db_updates));
            }
            return Err(AppError::Cancelled("Ingest cancelled by user.".to_string()));
        }

        if total > 0 && (total <= 50 || (idx + 1).is_multiple_of(5) || idx + 1 == total) {
            on_progress(IngestProgress {
                phase: if is_copy { "copying" } else { "sorting" }.to_string(),
                current: idx + 1,
                total,
                current_file: entry.file_name.clone(),
                moved_count,
                skipped_count,
                unmatched_count,
            });
        }

        let src_str = match (&entry.archive_member, &entry.nested_inner_member) {
            (Some(m), Some(inner)) => {
                format!("{} :: {} :: {}", entry.disk_path.display(), m, inner)
            }
            (Some(m), None) => format!("{} :: {}", entry.disk_path.display(), m),
            _ => entry.disk_path.display().to_string(),
        };

        if entry.is_sidecar {
            if !options.include_sidecars {
                continue;
            }
            if let Some(pid) = entry.paired_parent_id {
                if !processed_parent_ids.contains(&pid) {
                    continue;
                }
            }
            if let Some(sel) = selected_ids {
                if !sel.contains(&entry.id) {
                    continue;
                }
            }
            let Some(ref target_dir) = entry.target_folder else {
                continue;
            };
            match resolve_dest(target_dir, &entry.file_name, &entry.disk_path, &mut claimed) {
                Ok(target_path) => {
                    let op_res = if is_copy {
                        copy_file_creating_parents(&entry.disk_path, &target_path)
                    } else {
                        move_file_cross_volume(&entry.disk_path, &target_path)
                    };
                    match op_res {
                        Ok(()) => {
                            moved_count += 1;
                            let target_str = target_path.display().to_string();
                            journal_entries.push((
                                if is_copy { "copy" } else { "move" }.to_string(),
                                src_str.clone(),
                                target_str.clone(),
                            ));
                            items.push(IngestResultItem {
                                file_name: entry.file_name.clone(),
                                source_path: src_str,
                                target_path: Some(target_str),
                                system_name: entry.system_name.clone(),
                                game_name: None,
                                status: "moved".to_string(),
                                reason: Some("Disc sidecar paired with ROM".to_string()),
                            });
                        }
                        Err(e) => {
                            error_count += 1;
                            items.push(IngestResultItem {
                                file_name: entry.file_name.clone(),
                                source_path: src_str,
                                target_path: Some(target_path.display().to_string()),
                                system_name: entry.system_name.clone(),
                                game_name: None,
                                status: "error".to_string(),
                                reason: Some(e.to_string()),
                            });
                        }
                    }
                }
                Err((reason, st)) => {
                    if st == "error" {
                        error_count += 1;
                    } else {
                        skipped_count += 1;
                    }
                    items.push(IngestResultItem {
                        file_name: entry.file_name.clone(),
                        source_path: src_str,
                        target_path: None,
                        system_name: entry.system_name.clone(),
                        game_name: None,
                        status: st.to_string(),
                        reason: Some(reason),
                    });
                }
            }
            continue;
        }

        if entry.match_status == "unmatched" {
            unmatched_count += 1;
            items.push(IngestResultItem {
                file_name: entry.file_name.clone(),
                source_path: src_str,
                target_path: None,
                system_name: None,
                game_name: None,
                status: "unmatched".to_string(),
                reason: entry
                    .skip_reason
                    .clone()
                    .or_else(|| Some("No match found in any imported DAT".to_string())),
            });
            continue;
        }

        if let Some(sel) = selected_ids {
            if !sel.contains(&entry.id) {
                skipped_count += 1;
                items.push(IngestResultItem {
                    file_name: entry.file_name.clone(),
                    source_path: src_str,
                    target_path: None,
                    system_name: entry.system_name.clone(),
                    game_name: entry.game_name.clone(),
                    status: "skipped".to_string(),
                    reason: Some("Deselected during review".to_string()),
                });
                continue;
            }
        }

        if let Some(ref reason) = entry.skip_reason {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name: entry.file_name.clone(),
                source_path: src_str,
                target_path: None,
                system_name: entry.system_name.clone(),
                game_name: entry.game_name.clone(),
                status: "skipped".to_string(),
                reason: Some(reason.clone()),
            });
            continue;
        }

        if options.apply_1g1r_filter && entry.filtered_by_1g1r {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name: entry.file_name.clone(),
                source_path: src_str,
                target_path: None,
                system_name: entry.system_name.clone(),
                game_name: entry.game_name.clone(),
                status: "skipped".to_string(),
                reason: Some(
                    "Skipped by 1G1R import filter (not preferred region/revision)".to_string(),
                ),
            });
            continue;
        }

        if options.verified_only && entry.match_status != "have" {
            skipped_count += 1;
            items.push(IngestResultItem {
                file_name: entry.file_name.clone(),
                source_path: src_str,
                target_path: None,
                system_name: entry.system_name.clone(),
                game_name: entry.game_name.clone(),
                status: "skipped".to_string(),
                reason: Some("Skipped (verified hash matches only)".to_string()),
            });
            continue;
        }

        if entry.already_in_target_folder {
            skipped_count += 1;
            if let Some(rom_id) = entry.rom_id {
                db_updates.push(MatchedRomUpdate {
                    rom_id,
                    status: entry.match_status.clone(),
                    matched_file_path: src_str.clone(),
                    matched_file_size: entry.file_size,
                    matched_crc: entry.crc.clone(),
                    matched_md5: entry.md5.clone(),
                    matched_sha1: entry.sha1.clone(),
                    match_method: entry.match_method.clone(),
                    mismatch_reason: entry.mismatch_reason.clone(),
                });
            }
            items.push(IngestResultItem {
                file_name: entry.file_name.clone(),
                source_path: src_str.clone(),
                target_path: Some(src_str),
                system_name: entry.system_name.clone(),
                game_name: entry.game_name.clone(),
                status: "already_placed".to_string(),
                reason: Some(if entry.match_status == "have" {
                    "Already in the correct system folder".to_string()
                } else {
                    "Already in system folder (matched by disc ID / filename)".to_string()
                }),
            });
            continue;
        }

        let Some(ref target_dir) = entry.target_folder else {
            skipped_count += 1;
            continue;
        };

        let will_extract = match entry.archive_kind.as_str() {
            "multi_zip" => true,
            "nested_zip" => options.extract_archives,
            "single_zip" | "single_7z" => options.extract_archives,
            _ => false,
        };
        let keep_nested_as_zip = entry.archive_kind == "nested_zip" && !options.extract_archives;

        let base_target_name = if will_extract {
            entry
                .archive_member_name
                .clone()
                .unwrap_or_else(|| entry.file_name.clone())
        } else {
            entry.file_name.clone()
        };
        let final_target_name = if options.rename_to_canonical {
            if let Some(ref canon) = entry.canonical_rom_name {
                compute_canonical_target_name(
                    canon,
                    entry.game_name.as_deref(),
                    &file_ext_lower(&base_target_name),
                )
            } else {
                base_target_name.clone()
            }
        } else {
            base_target_name.clone()
        };

        let target_path =
            match resolve_dest(target_dir, &final_target_name, &entry.disk_path, &mut claimed) {
                Ok(p) => p,
                Err((reason, st)) => {
                    if st == "error" {
                        error_count += 1;
                    } else {
                        skipped_count += 1;
                    }
                    items.push(IngestResultItem {
                        file_name: entry.file_name.clone(),
                        source_path: src_str,
                        target_path: None,
                        system_name: entry.system_name.clone(),
                        game_name: entry.game_name.clone(),
                        status: st.to_string(),
                        reason: Some(reason),
                    });
                    continue;
                }
            };

        let op_type: &str;
        let op_result: std::io::Result<()> = match entry.archive_kind.as_str() {
            "multi_zip" => {
                op_type = "extract";
                let member = entry.archive_member.as_deref().unwrap_or("");
                (|| -> std::io::Result<()> {
                    let zf = File::open(&entry.disk_path)?;
                    let mut za = zip::ZipArchive::new(zf)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    let mut ze = za
                        .by_name(member)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    if let Some(parent) = target_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut out = File::create(&target_path)?;
                    std::io::copy(&mut ze, &mut out)?;
                    Ok(())
                })()
            }
            "nested_zip" => {
                op_type = "extract";
                let member = entry.archive_member.as_deref().unwrap_or("");
                (|| -> std::io::Result<()> {
                    let zf = File::open(&entry.disk_path)?;
                    let mut za = zip::ZipArchive::new(zf)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    let mut ze = za
                        .by_name(member)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    if let Some(parent) = target_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    if keep_nested_as_zip {
                        let mut out = File::create(&target_path)?;
                        std::io::copy(&mut ze, &mut out)?;
                        Ok(())
                    } else {
                        let inner_member = entry.nested_inner_member.as_deref().unwrap_or("");
                        let mut buf = Vec::with_capacity(ze.size() as usize);
                        ze.read_to_end(&mut buf)?;
                        let mut inner_za = zip::ZipArchive::new(Cursor::new(&buf))
                            .map_err(|e| std::io::Error::other(e.to_string()))?;
                        let mut inner_ze = inner_za
                            .by_name(inner_member)
                            .map_err(|e| std::io::Error::other(e.to_string()))?;
                        let mut out = File::create(&target_path)?;
                        std::io::copy(&mut inner_ze, &mut out)?;
                        Ok(())
                    }
                })()
            }
            "single_zip" if will_extract => {
                op_type = "extract";
                let member = entry.archive_member.as_deref().unwrap_or("");
                let res = (|| -> std::io::Result<()> {
                    let zf = File::open(&entry.disk_path)?;
                    let mut za = zip::ZipArchive::new(zf)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    let mut ze = za
                        .by_name(member)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    if let Some(parent) = target_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut out = File::create(&target_path)?;
                    std::io::copy(&mut ze, &mut out)?;
                    Ok(())
                })();
                if res.is_ok() && !is_copy {
                    let _ = trash_file_safe(&entry.disk_path);
                }
                res
            }
            "single_7z" if will_extract => {
                op_type = "extract";
                let member = entry.archive_member.as_deref().unwrap_or("");
                let res = extract_single_7z_member(&entry.disk_path, member, &target_path).and_then(
                    |ok| {
                        if ok {
                            Ok(())
                        } else {
                            Err(std::io::Error::other(
                                "Could not extract entry from 7z archive",
                            ))
                        }
                    },
                );
                if res.is_ok() && !is_copy {
                    let _ = trash_file_safe(&entry.disk_path);
                }
                res
            }
            _ => {
                op_type = if is_copy { "copy" } else { "move" };
                if is_copy {
                    copy_file_creating_parents(&entry.disk_path, &target_path)
                } else {
                    move_file_cross_volume(&entry.disk_path, &target_path)
                }
            }
        };

        match op_result {
            Ok(()) => {
                moved_count += 1;
                processed_parent_ids.insert(entry.id);
                if let Some(sys_id) = entry.system_id {
                    if let Some(folder_path) = plan.needs_link_folders.get(&sys_id) {
                        linked_systems
                            .entry(sys_id)
                            .or_insert_with(|| folder_path.clone());
                    }
                }
                let target_str = target_path.display().to_string();
                let matched_path = if !will_extract && entry.archive_member.is_some() {
                    if let Some(ref m) = entry.archive_member {
                        format!("{target_str} :: {m}")
                    } else {
                        target_str.clone()
                    }
                } else {
                    target_str.clone()
                };
                if let Some(rom_id) = entry.rom_id {
                    db_updates.push(MatchedRomUpdate {
                        rom_id,
                        status: entry.match_status.clone(),
                        matched_file_path: matched_path,
                        matched_file_size: entry.file_size,
                        matched_crc: entry.crc.clone(),
                        matched_md5: entry.md5.clone(),
                        matched_sha1: entry.sha1.clone(),
                        match_method: entry.match_method.clone(),
                        mismatch_reason: entry.mismatch_reason.clone(),
                    });
                }
                journal_entries.push((op_type.to_string(), src_str.clone(), target_str.clone()));
                let reason = match op_type {
                    "extract" if entry.archive_kind == "multi_zip" => {
                        Some("Extracted from ZIP pack (original ZIP kept)".to_string())
                    }
                    "extract" => Some(if is_copy {
                        "Extracted (original archive kept)".to_string()
                    } else {
                        "Extracted (original archive sent to Recycle Bin)".to_string()
                    }),
                    "copy" => Some(if entry.match_status == "have" {
                        "Copied (original kept)".to_string()
                    } else {
                        "Copied (matched by disc ID / filename)".to_string()
                    }),
                    _ => (entry.match_status != "have")
                        .then(|| "Moved (matched by disc ID / filename)".to_string()),
                };
                items.push(IngestResultItem {
                    file_name: entry.file_name.clone(),
                    source_path: src_str,
                    target_path: Some(target_str),
                    system_name: entry.system_name.clone(),
                    game_name: entry.game_name.clone(),
                    status: "moved".to_string(),
                    reason,
                });
            }
            Err(e) => {
                error_count += 1;
                items.push(IngestResultItem {
                    file_name: entry.file_name.clone(),
                    source_path: src_str,
                    target_path: Some(target_path.display().to_string()),
                    system_name: entry.system_name.clone(),
                    game_name: entry.game_name.clone(),
                    status: "error".to_string(),
                    reason: Some(e.to_string()),
                });
            }
        }
    }

    let batch_id = if !db_updates.is_empty() || !journal_entries.is_empty() || !linked_systems.is_empty() {
        db_pool.write(|db| {
            for (sys_id, folder_path) in &linked_systems {
                db.set_system_folder(*sys_id, folder_path)?;
            }
            if !db_updates.is_empty() {
                db.mark_roms_matched(&db_updates)?;
            }
            if !journal_entries.is_empty() {
                let ts = crate::portable::now_epoch_string();
                let verb = if is_copy { "Copied" } else { "Ingested" };
                let bid = db.create_file_op_batch(
                    &ts,
                    "ingest",
                    &format!("{verb} {} ROM(s)", journal_entries.len()),
                    "applied",
                )?;
                for (op_type, src, dst) in &journal_entries {
                    db.insert_file_op_entry(bid, None, None, op_type, src, dst, "applied", None)?;
                }
                Ok(Some(bid))
            } else {
                Ok(None)
            }
        })?
    } else {
        None
    };

    Ok(IngestResult {
        total_files: plan.preview.total_files,
        moved_count,
        skipped_count,
        unmatched_count,
        error_count,
        batch_id,
        items,
    })
}

struct GlobalMatcherIndex {
    rows: Vec<GlobalIngestRow>,
    by_sha1: HashMap<String, Vec<usize>>,
    by_md5: HashMap<String, Vec<usize>>,
    by_crc: HashMap<String, Vec<usize>>,
    by_game_id: HashMap<String, Vec<usize>>,
    by_rom_name: HashMap<String, Vec<usize>>,
    by_stem: HashMap<String, Vec<usize>>,
    by_title_key: HashMap<String, Vec<usize>>,
}

fn build_global_matcher_index(
    global_rows: Vec<GlobalIngestRow>,
) -> (
    GlobalMatcherIndex,
    HashSet<i64>,
    HashSet<i64>,
    bool,
    HashSet<String>,
) {
    let mut by_sha1: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_md5: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_crc: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_game_id: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_rom_name: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_title_key: HashMap<String, Vec<usize>> = HashMap::new();
    let mut dat_sizes: HashSet<i64> = HashSet::new();
    let mut sizes_needing_sha_md5: HashSet<i64> = HashSet::new();
    let mut dat_extensions: HashSet<String> = HashSet::new();
    let mut any_sizeless_no_crc = false;
    let mut rows: Vec<GlobalIngestRow> = Vec::with_capacity(global_rows.len());

    for (idx, row) in global_rows.into_iter().enumerate() {
        if let Some(ext) = Path::new(&row.rom_name)
            .extension()
            .and_then(|s| s.to_str())
        {
            dat_extensions.insert(ext.to_lowercase());
        }
        if let Some(sz) = row.size {
            dat_sizes.insert(sz);
        }
        if row.crc.is_none() {
            if let Some(sz) = row.size {
                sizes_needing_sha_md5.insert(sz);
            } else {
                any_sizeless_no_crc = true;
            }
        }
        if let Some(ref s) = row.sha1 {
            by_sha1.entry(s.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref m) = row.md5 {
            by_md5.entry(m.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref c) = row.crc {
            by_crc.entry(c.to_lowercase()).or_default().push(idx);
        }
        if let Some(gid) = row.serial.as_deref().and_then(extract_nintendo_disc_id) {
            by_game_id.entry(gid).or_default().push(idx);
        }
        by_rom_name
            .entry(row.rom_name.to_lowercase())
            .or_default()
            .push(idx);

        let rom_stem = strip_rom_extensions(&row.rom_name).to_lowercase();
        if !rom_stem.is_empty() {
            by_stem.entry(rom_stem).or_default().push(idx);
        }
        let game_lower = row.game_name.to_lowercase();
        if !game_lower.is_empty() {
            by_stem.entry(game_lower).or_default().push(idx);
        }

        let title_key = normalize_title_key(&row.game_name);
        if title_key.len() >= 3 {
            by_title_key.entry(title_key).or_default().push(idx);
        }
        rows.push(row);
    }

    (
        GlobalMatcherIndex {
            rows,
            by_sha1,
            by_md5,
            by_crc,
            by_game_id,
            by_rom_name,
            by_stem,
            by_title_key,
        },
        dat_sizes,
        sizes_needing_sha_md5,
        any_sizeless_no_crc,
        dat_extensions,
    )
}

fn extension_family(ext: &str) -> Option<&'static str> {
    match ext {
        "chd" | "rvz" | "wbfs" | "cso" | "ciso" | "pbp" | "iso" | "cue" | "gdi" | "img"
        | "gcm" | "gcz" | "mdf" | "mds" => Some("disc"),
        "sfc" | "smc" | "swc" | "fig" | "bs" => Some("snes"),
        "n64" | "z64" | "v64" => Some("n64"),
        "md" | "gen" | "smd" => Some("megadrive"),
        "nes" | "unf" | "unif" => Some("nes"),
        "fds" => Some("fds"),
        "gb" => Some("gb"),
        "gbc" => Some("gbc"),
        "gba" => Some("gba"),
        "nds" | "dsi" => Some("nds"),
        "3ds" | "cia" | "cci" => Some("3ds"),
        "vb" => Some("vb"),
        "sms" => Some("sms"),
        "gg" => Some("gg"),
        "32x" => Some("32x"),
        "sg" => Some("sg1000"),
        "pce" => Some("pce"),
        "ngp" => Some("ngp"),
        "ngc" => Some("ngpc"),
        "ws" => Some("ws"),
        "wsc" => Some("wsc"),
        "a26" => Some("a2600"),
        "a52" => Some("a5200"),
        "a78" => Some("a7800"),
        "lnx" => Some("lynx"),
        "j64" | "jag" => Some("jaguar"),
        "col" => Some("coleco"),
        "vec" => Some("vectrex"),
        _ => None,
    }
}

fn is_compatible_extension(cand_ext: &str, dat_rom_name: &str) -> bool {
    if cand_ext.is_empty() {
        return true;
    }
    let dat_ext = Path::new(dat_rom_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    if dat_ext.is_empty() || cand_ext == dat_ext {
        return true;
    }
    // `.bin` appears in both disc Redump DATs and Genesis/Atari No-Intro DATs.
    if dat_ext == "bin" {
        return matches!(
            extension_family(cand_ext),
            Some("disc" | "megadrive" | "a2600" | "a5200" | "a7800")
        );
    }
    if cand_ext == "bin" {
        return matches!(
            extension_family(&dat_ext),
            Some("disc" | "megadrive" | "a2600" | "a5200" | "a7800")
        );
    }
    match (extension_family(cand_ext), extension_family(&dat_ext)) {
        (Some(cf), Some(df)) => cf == df,
        _ => false,
    }
}

fn disambiguate_pool(
    mut pool: Vec<usize>,
    cand_ext: &str,
    parent_system_hint: Option<&str>,
    rows: &[GlobalIngestRow],
) -> Vec<usize> {
    if pool.is_empty() {
        return pool;
    }
    if let Some(hint) = parent_system_hint {
        let hinted: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&i| rows[i].system_name.eq_ignore_ascii_case(hint))
            .collect();
        if !hinted.is_empty() {
            pool = hinted;
        }
    }
    let ext_filtered: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&i| is_compatible_extension(cand_ext, &rows[i].rom_name))
        .collect();
    if !ext_filtered.is_empty() {
        pool = ext_filtered;
    }
    pool
}

fn pool_has_single_system(pool: &[usize], rows: &[GlobalIngestRow]) -> bool {
    let Some(&first) = pool.first() else {
        return false;
    };
    let sys_id = rows[first].system_id;
    pool.iter().all(|&i| rows[i].system_id == sys_id)
}

fn match_global_by_disc_header(
    cand: &ScannedCandidate,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let gid = cand.disc_game_id.as_deref()?;
    let list = index.by_game_id.get(&gid.to_lowercase())?;
    let mut pool: Vec<usize> = list
        .iter()
        .copied()
        .filter(|i| !claimed_rom_indices.contains(i))
        .collect();
    if pool.is_empty() {
        return None;
    }

    if let Some(dnum) = cand.disc_num {
        let disc_filtered: Vec<usize> = if dnum > 0 {
            let tag = format!("(disc {}", dnum + 1);
            pool.iter()
                .copied()
                .filter(|&i| index.rows[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| {
                    let g = index.rows[i].game_name.to_lowercase();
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
                .filter(|&i| index.rows[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| !index.rows[i].game_name.to_lowercase().contains("(rev "))
                .collect()
        };
        if !rev_filtered.is_empty() {
            pool = rev_filtered;
        }
    }

    pool.first().copied()
}

fn match_global_title_bucket(
    title_raw: &str,
    hints: &[&'static str],
    cand_ext: &str,
    parent_system_hint: Option<&str>,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let title_key = normalize_title_key(title_raw);
    if title_key.len() < 3 {
        return None;
    }
    let bucket = index.by_title_key.get(&title_key)?;
    let unclaimed: Vec<usize> = bucket
        .iter()
        .copied()
        .filter(|i| !claimed_rom_indices.contains(i))
        .collect();
    let pool = disambiguate_pool(unclaimed, cand_ext, parent_system_hint, &index.rows);
    if !pool_has_single_system(&pool, &index.rows) {
        return None;
    }

    let retail_pool: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&i| index.rows[i].classification == "retail")
        .collect();
    let final_pool = if !retail_pool.is_empty() {
        retail_pool
    } else {
        pool
    };

    if !hints.is_empty() {
        final_pool.into_iter().find(|&idx| {
            let reg_lower = index.rows[idx].region.to_lowercase();
            hints
                .iter()
                .any(|h| reg_lower.contains(&h.to_lowercase()))
        })
    } else {
        final_pool
            .iter()
            .copied()
            .find(|&idx| {
                let reg_lower = index.rows[idx].region.to_lowercase();
                reg_lower.contains("usa") || reg_lower.contains("world")
            })
            .or_else(|| final_pool.first().copied())
    }
}

fn is_duplicate_hash_hit(
    cand: &ScannedCandidate,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> bool {
    find_exact_hash_match(
        cand,
        &index.by_sha1,
        &index.by_md5,
        &index.by_crc,
        |i, crc_sz| {
            if !claimed_rom_indices.contains(&i) {
                return false;
            }
            match crc_sz {
                None => true,
                Some(sz_opt) => {
                    index.rows[i].size.is_none()
                        || sz_opt.is_none()
                        || index.rows[i].size == sz_opt
                }
            }
        },
    )
    .is_some()
}

fn find_global_candidate_match(
    cand: &ScannedCandidate,
    src_path: &Path,
    index: &GlobalMatcherIndex,
    claimed_rom_indices: &HashSet<usize>,
) -> Option<(usize, &'static str, &'static str)> {
    if let Some((idx, method)) = find_exact_hash_match_with_method(
        cand,
        &index.by_sha1,
        &index.by_md5,
        &index.by_crc,
        |i, crc_sz| {
            if claimed_rom_indices.contains(&i) {
                return false;
            }
            match crc_sz {
                None => true,
                Some(sz_opt) => {
                    index.rows[i].size.is_none()
                        || sz_opt.is_none()
                        || index.rows[i].size == sz_opt
                }
            }
        },
    ) {
        return Some((idx, "have", method));
    }

    if let Some(idx) = match_global_by_disc_header(cand, index, claimed_rom_indices) {
        return Some((idx, "bad_hash", "disc_header"));
    }

    let lookup_name = cand
        .archive_member
        .as_deref()
        .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
        .unwrap_or(&cand.file_name);
    let lookup_lower = lookup_name.to_lowercase();
    let cand_ext = Path::new(lookup_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let parent_system_hint = src_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .and_then(match_folder_to_catalog)
        .map(|cat| cat.system_name);

    if let Some(list) = index.by_rom_name.get(&lookup_lower) {
        let unclaimed: Vec<usize> = list
            .iter()
            .copied()
            .filter(|i| !claimed_rom_indices.contains(i))
            .collect();
        let pool = disambiguate_pool(unclaimed, &cand_ext, parent_system_hint, &index.rows);
        if pool_has_single_system(&pool, &index.rows) {
            if let Some(&idx) = pool.first() {
                return Some((idx, "bad_hash", "rom_name"));
            }
        }
    }

    let stem = strip_rom_extensions(lookup_name);
    let stem_lower = stem.to_lowercase();
    if let Some(list) = index.by_stem.get(&stem_lower) {
        let unclaimed: Vec<usize> = list
            .iter()
            .copied()
            .filter(|i| !claimed_rom_indices.contains(i))
            .collect();
        let pool = disambiguate_pool(unclaimed, &cand_ext, parent_system_hint, &index.rows);
        if pool_has_single_system(&pool, &index.rows) {
            if let Some(&idx) = pool.first() {
                return Some((idx, "bad_hash", "stem"));
            }
        }
    }

    let cand_class = classify_rom(stem, lookup_name);
    if !matches!(
        cand_class.as_str(),
        "bios" | "homebrew" | "prototype" | "hack"
    ) {
        let hints = extract_region_hints(lookup_name);
        if let Some(idx) = match_global_title_bucket(
            stem,
            &hints,
            &cand_ext,
            parent_system_hint,
            index,
            claimed_rom_indices,
        )
        .or_else(|| {
            cand.disc_title.as_deref().and_then(|dt| {
                match_global_title_bucket(
                    dt,
                    &hints,
                    &cand_ext,
                    parent_system_hint,
                    index,
                    claimed_rom_indices,
                )
            })
        }) {
            return Some((idx, "bad_hash", "title_fuzzy"));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::models::{ParsedDat, ParsedGame, ParsedRomEntry};

    fn single_game(name: &str, rom_name: &str, region: &str, size: i64, crc: &str) -> ParsedGame {
        ParsedGame {
            name: name.to_string(),
            description: name.to_string(),
            clone_of: None,
            rom_of: None,
            category: String::new(),
            region: region.to_string(),
            languages: String::new(),
            revision_score: 0,
            disc_number: None,
            roms: vec![ParsedRomEntry {
                game_name: name.to_string(),
                rom_name: rom_name.to_string(),
                region: region.to_string(),
                size: Some(size),
                crc: Some(crc.to_string()),
                md5: None,
                sha1: None,
                serial: None,
            }],
        }
    }

    #[test]
    fn ingests_matching_rom_into_linked_system_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"CHRONO_TRIGGER_TEST";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped_rom = drop_dir.join("ct.sfc");
        fs::write(&dropped_rom, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Chrono Trigger (USA)",
                        "Chrono Trigger (USA).sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_pool,
            vec![dropped_rom.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert_eq!(res.error_count, 0);
        assert!(sys_dir.join("ct.sfc").exists());
        assert!(!dropped_rom.exists());
    }

    #[test]
    fn ingests_fallback_title_match_and_marks_bad_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let psx_dir = tmp.path().join("psx");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&psx_dir).unwrap();

        let dropped_chd = drop_dir.join("Ridge Racer (USA).chd");
        let mut chd_bytes = b"MComprHD\0\0\0\0\0\0\0\x05".to_vec();
        chd_bytes.resize(128, 0xAA);
        fs::write(&dropped_chd, &chd_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/psx.dat",
                &ParsedDat {
                    name: "Sony - PlayStation".to_string(),
                    description: "PSX".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Ridge Racer (USA)",
                        "Ridge Racer (USA) (Track 1).bin",
                        "USA",
                        999_999,
                        "deadbeef",
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &psx_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_pool,
            vec![dropped_chd.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert_eq!(res.unmatched_count, 0);
        assert!(psx_dir.join("Ridge Racer (USA).chd").exists());

        let roms = db_pool.read(|db| db.get_system_roms_raw(sys_id)).unwrap();
        assert_eq!(roms[0].status, "bad_hash");
        assert_eq!(roms[0].match_method.as_deref(), Some("stem"));
        assert_eq!(roms[0].mismatch_reason.as_deref(), Some("chd_container"));
    }

    #[test]
    fn disambiguates_cross_system_fallback_by_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let snes_dir = tmp.path().join("snes");
        let md_dir = tmp.path().join("md");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&snes_dir).unwrap();
        fs::create_dir_all(&md_dir).unwrap();

        let dropped_sfc = drop_dir.join("Mortal Kombat (USA).sfc");
        fs::write(&dropped_sfc, b"MODIFIED_SNES_ROM").unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let snes_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - Super Nintendo Entertainment System".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Mortal Kombat (USA)",
                        "Mortal Kombat (USA).sfc",
                        "USA",
                        12345,
                        "11111111",
                    )],
                },
            )
            .unwrap();
        let md_id = db
            .insert_system(
                "dats/md.dat",
                &ParsedDat {
                    name: "Sega - Mega Drive - Genesis".to_string(),
                    description: "Genesis".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Mortal Kombat (USA)",
                        "Mortal Kombat (USA).md",
                        "USA",
                        23456,
                        "22222222",
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(snes_id, &snes_dir.display().to_string())
            .unwrap();
        db.set_system_folder(md_id, &md_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let res = ingest_dropped_paths(
            &db_pool,
            vec![dropped_sfc.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(res.moved_count, 1);
        assert!(snes_dir.join("Mortal Kombat (USA).sfc").exists());
        assert!(!md_dir.join("Mortal Kombat (USA).sfc").exists());
    }

    #[test]
    fn skips_non_preferred_region_when_1g1r_import_filter_enabled() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let snes_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&snes_dir).unwrap();

        let usa_bytes = b"CHRONO_TRIGGER_USA";
        let eur_bytes = b"CHRONO_TRIGGER_EUR";
        let usa_crc = format!("{:08x}", crc32fast::hash(usa_bytes));
        let eur_crc = format!("{:08x}", crc32fast::hash(eur_bytes));

        let usa_file = drop_dir.join("Chrono Trigger (USA).sfc");
        let eur_file = drop_dir.join("Chrono Trigger (Europe).sfc");
        fs::write(&usa_file, usa_bytes).unwrap();
        fs::write(&eur_file, eur_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.one_g1r_enabled = true;
        settings.one_g1r_filter_imports = true;
        settings.one_g1r_region_order = "USA,World,Europe,Japan,Other".to_string();
        db.save_settings(&settings).unwrap();

        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - Super Nintendo Entertainment System".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![
                        single_game(
                            "Chrono Trigger (USA)",
                            "Chrono Trigger (USA).sfc",
                            "USA",
                            usa_bytes.len() as i64,
                            &usa_crc,
                        ),
                        single_game(
                            "Chrono Trigger (Europe)",
                            "Chrono Trigger (Europe).sfc",
                            "Europe",
                            eur_bytes.len() as i64,
                            &eur_crc,
                        ),
                    ],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &snes_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);

        let eur_res = ingest_dropped_paths(
            &db_pool,
            vec![eur_file.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(eur_res.moved_count, 0);
        assert_eq!(eur_res.skipped_count, 1);
        assert!(eur_file.exists());
        assert!(!snes_dir.join("Chrono Trigger (Europe).sfc").exists());

        let usa_res = ingest_dropped_paths(
            &db_pool,
            vec![usa_file.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(usa_res.moved_count, 1);
        assert!(snes_dir.join("Chrono Trigger (USA).sfc").exists());
    }

    #[test]
    fn preview_does_not_move_or_modify_files() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"PREVIEW_ONLY_ROM";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped = drop_dir.join("ct.sfc");
        fs::write(&dropped, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Chrono Trigger (USA)",
                        "Chrono Trigger (USA).sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(plan.preview.items.len(), 1);
        assert_eq!(plan.preview.items[0].match_status, "have");
        assert_eq!(
            plan.preview.items[0].canonical_rom_name.as_deref(),
            Some("Chrono Trigger (USA).sfc")
        );
        assert!(dropped.exists());
        assert!(!sys_dir.join("ct.sfc").exists());
        assert!(!sys_dir.join("Chrono Trigger (USA).sfc").exists());
    }

    #[test]
    fn apply_plan_supports_copy_mode_and_leaves_source_intact() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"COPY_MODE_ROM";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped = drop_dir.join("ct.sfc");
        fs::write(&dropped, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Chrono Trigger (USA)",
                        "Chrono Trigger (USA).sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        let opts = IngestOptions {
            transfer_mode: "copy".to_string(),
            rename_to_canonical: true,
            ..IngestOptions::default()
        };
        let res = execute_ingest_plan(&db_pool, &plan, &opts, None, &cancel, |_| {}).unwrap();
        assert_eq!(res.moved_count, 1);
        assert!(dropped.exists());
        assert!(sys_dir.join("Chrono Trigger (USA).sfc").exists());
    }

    #[test]
    fn apply_plan_unzips_single_zip_and_renames_to_canonical_dat_name() {
        use std::io::Write;
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"ZIPPED_SNES_ROM";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let zip_path = drop_dir.join("short.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("inner.sfc", zip::write::SimpleFileOptions::default())
                .unwrap();
            zw.write_all(rom_bytes).unwrap();
            zw.finish().unwrap();
        }

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Super Metroid (USA)",
                        "Super Metroid (USA).sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![zip_path.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(plan.preview.items[0].archive_kind, "single_zip");

        let opts = IngestOptions {
            transfer_mode: "move".to_string(),
            extract_archives: true,
            rename_to_canonical: true,
            ..IngestOptions::default()
        };
        let res = execute_ingest_plan(&db_pool, &plan, &opts, None, &cancel, |_| {}).unwrap();
        assert_eq!(res.moved_count, 1);
        assert!(sys_dir.join("Super Metroid (USA).sfc").exists());
        assert!(!zip_path.exists());
    }

    #[test]
    fn apply_plan_respects_conflict_policies_keep_both_and_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let rom_bytes = b"NEW_ROM_BYTES";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let src = drop_dir.join("game.sfc");
        let existing = sys_dir.join("game.sfc");
        fs::write(&src, rom_bytes).unwrap();
        fs::write(&existing, b"OLD").unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Game (USA)",
                        "game.sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan =
            build_ingest_plan(&db_pool, vec![src.display().to_string()], &cancel, |_| {}).unwrap();
        assert!(plan.preview.items[0].existing_conflict);

        let keep_both = IngestOptions {
            transfer_mode: "copy".to_string(),
            conflict_policy: "keep_both".to_string(),
            ..IngestOptions::default()
        };
        let res1 = execute_ingest_plan(&db_pool, &plan, &keep_both, None, &cancel, |_| {}).unwrap();
        assert_eq!(res1.moved_count, 1);
        assert!(sys_dir.join("game (1).sfc").exists());

        let overwrite = IngestOptions {
            transfer_mode: "move".to_string(),
            conflict_policy: "overwrite".to_string(),
            ..IngestOptions::default()
        };
        let res2 = execute_ingest_plan(&db_pool, &plan, &overwrite, None, &cancel, |_| {}).unwrap();
        assert_eq!(res2.moved_count, 1);
        assert_eq!(fs::read(&existing).unwrap(), rom_bytes);
    }

    #[test]
    fn apply_plan_respects_verified_only_and_selected_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("snes");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        let good_bytes = b"EXACT_MATCH_ROM";
        let good_crc = format!("{:08x}", crc32fast::hash(good_bytes));
        let good_file = drop_dir.join("Good (USA).sfc");
        let bad_file = drop_dir.join("Bad (USA).sfc");
        fs::write(&good_file, good_bytes).unwrap();
        fs::write(&bad_file, b"DIFFERENT_BYTES").unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![
                        single_game(
                            "Good (USA)",
                            "Good (USA).sfc",
                            "USA",
                            good_bytes.len() as i64,
                            &good_crc,
                        ),
                        single_game("Bad (USA)", "Bad (USA).sfc", "USA", 100, "deadbeef"),
                    ],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![
                good_file.display().to_string(),
                bad_file.display().to_string(),
            ],
            &cancel,
            |_| {},
        )
        .unwrap();

        let empty_sel: HashSet<usize> = HashSet::new();
        let opts = IngestOptions {
            verified_only: true,
            ..IngestOptions::default()
        };
        let res_none =
            execute_ingest_plan(&db_pool, &plan, &opts, Some(&empty_sel), &cancel, |_| {}).unwrap();
        assert_eq!(res_none.moved_count, 0);
        assert!(good_file.exists());
        assert!(bad_file.exists());

        let res_verified =
            execute_ingest_plan(&db_pool, &plan, &opts, None, &cancel, |_| {}).unwrap();
        assert_eq!(res_verified.moved_count, 1);
        assert!(sys_dir.join("Good (USA).sfc").exists());
        assert!(bad_file.exists());
    }

    #[test]
    fn ingests_and_auto_creates_missing_linked_system_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let sys_dir = tmp.path().join("ROMs").join("Sega - Mega Drive - Genesis");
        fs::create_dir_all(&drop_dir).unwrap();
        assert!(!sys_dir.exists());

        let rom_bytes = b"REAL_MONSTERS_TEST";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped = drop_dir.join("Aaahh!!! Real Monsters (USA).gen");
        fs::write(&dropped, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/genesis.dat",
                &ParsedDat {
                    name: "Sega - Mega Drive - Genesis".to_string(),
                    description: "Genesis".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Aaahh!!! Real Monsters (USA)",
                        "Aaahh!!! Real Monsters (USA).gen",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_id, &sys_dir.display().to_string())
            .unwrap();

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(plan.preview.items.len(), 1);
        assert_eq!(plan.preview.items[0].skip_reason, None);
        assert!(plan.preview.items[0].will_create_target_folder);
        assert!(!sys_dir.exists());

        let copy_opts = IngestOptions {
            transfer_mode: "copy".to_string(),
            ..IngestOptions::default()
        };
        let res = execute_ingest_plan(&db_pool, &plan, &copy_opts, None, &cancel, |_| {}).unwrap();
        assert_eq!(res.moved_count, 1);
        assert_eq!(res.skipped_count, 0);
        assert_eq!(res.error_count, 0);
        assert!(sys_dir.is_dir());
        assert!(sys_dir.join("Aaahh!!! Real Monsters (USA).gen").exists());
        assert!(dropped.exists());
    }

    #[test]
    fn skips_when_linked_system_folder_points_to_file_or_file_ancestor() {
        let tmp = tempfile::tempdir().unwrap();
        let drop_dir = tmp.path().join("drop");
        let blocker_file = tmp.path().join("not_a_dir");
        fs::create_dir_all(&drop_dir).unwrap();
        fs::write(&blocker_file, b"blocking file").unwrap();

        let rom_bytes = b"BLOCKED_FOLDER_TEST";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped = drop_dir.join("game.sfc");
        fs::write(&dropped, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Game (USA)",
                        "game.sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();

        db.set_system_folder(sys_id, &blocker_file.display().to_string())
            .unwrap();
        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan_file = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(plan_file.preview.items[0].skip_reason.is_some());
        assert!(!plan_file.preview.items[0].will_create_target_folder);

        let nested_under_file = blocker_file.join("SNES");
        db_pool
            .write(|db| db.set_system_folder(sys_id, &nested_under_file.display().to_string()))
            .unwrap();
        let plan_ancestor = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(plan_ancestor.preview.items[0].skip_reason.is_some());
        assert!(!plan_ancestor.preview.items[0].will_create_target_folder);
    }

    #[test]
    fn managed_mode_auto_links_and_creates_unlinked_system_folder_on_ingest() {
        let tmp = tempfile::tempdir().unwrap();
        let vault_root = tmp.path().join("ROMs");
        let drop_dir = tmp.path().join("drop");
        fs::create_dir_all(&vault_root).unwrap();
        fs::create_dir_all(&drop_dir).unwrap();

        let rom_bytes = b"AUTO_LINK_TEST_ROM";
        let crc = format!("{:08x}", crc32fast::hash(rom_bytes));
        let dropped = drop_dir.join("game.sfc");
        fs::write(&dropped, rom_bytes).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.library_mode = "managed".to_string();
        settings.main_rom_folder = vault_root.display().to_string();
        db.save_settings(&settings).unwrap();

        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - Super Nintendo Entertainment System".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![single_game(
                        "Game (USA)",
                        "game.sfc",
                        "USA",
                        rom_bytes.len() as i64,
                        &crc,
                    )],
                },
            )
            .unwrap();
        assert!(db.get_system(sys_id).unwrap().rom_folder.is_none());

        let db_pool = DbPool::from_database(db);
        let cancel = AtomicBool::new(false);
        let plan = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();

        assert_eq!(plan.preview.items.len(), 1);
        assert_eq!(plan.preview.items[0].skip_reason, None);
        assert!(plan.preview.items[0].will_create_target_folder);
        assert!(plan.needs_link_folders.contains_key(&sys_id));

        let expected_sys_dir = vault_root.join("Nintendo - Super Nintendo Entertainment System");
        assert!(!expected_sys_dir.exists());

        let res = execute_ingest_plan(
            &db_pool,
            &plan,
            &IngestOptions {
                transfer_mode: "copy".to_string(),
                ..IngestOptions::default()
            },
            None,
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(res.moved_count, 1);
        assert!(expected_sys_dir.is_dir());
        assert!(expected_sys_dir.join("game.sfc").exists());
        assert_eq!(
            db_pool.read(|d| d.get_system(sys_id)).unwrap().rom_folder.as_deref(),
            Some(expected_sys_dir.to_string_lossy().as_ref())
        );

        // External mode must NOT auto-link unlinked systems
        db_pool
            .write(|d| {
                let mut s = d.get_settings()?;
                s.library_mode = "external".to_string();
                d.save_settings(&s)?;
                d.conn
                    .execute("UPDATE systems SET rom_folder = NULL WHERE id = ?1", [sys_id])?;
                Ok(())
            })
            .unwrap();

        let ext_plan = build_ingest_plan(
            &db_pool,
            vec![dropped.display().to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(ext_plan.needs_link_folders.is_empty());
        assert!(ext_plan.preview.items[0]
            .skip_reason
            .as_deref()
            .is_some_and(|r| r.contains("No ROM folder linked")));
    }
}