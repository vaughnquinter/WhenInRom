pub mod chd;
pub mod rvz;
pub mod torrentzip;

use crate::db::DbPool;
use crate::error::{AppError, AppResult};
use crate::portable::resolve_tool_path;
use crate::services::file_ops::split_matched_path;
use crate::services::platform::{available_disk_space, move_to_trash};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub game_ids: Vec<i64>,
    pub target: String, // "chd_cd" | "chd_dvd" | "rvz" | "torrentzip"
    pub trash_sources: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertPreviewItem {
    pub game_id: i64,
    pub game_name: String,
    pub source_path: String,
    pub target_path: String,
    pub source_size: u64,
    pub status: String, // "ready" | "skip"
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertPreview {
    pub target: String,
    pub ready_count: usize,
    pub skip_count: usize,
    pub required_bytes: u64,
    pub available_bytes: u64,
    pub missing_tool: Option<String>,
    pub items: Vec<ConvertPreviewItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResult {
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes_saved: i64,
    pub batch_id: Option<i64>,
    pub errors: Vec<String>,
}

fn find_disc_descriptor(src: &Path) -> Option<PathBuf> {
    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "cue" | "gdi" | "iso" | "gcm" | "wbfs") {
        return Some(src.to_path_buf());
    }
    if ext == "bin" {
        let cue = src.with_extension("cue");
        if cue.is_file() {
            return Some(cue);
        }
        let gdi = src.with_extension("gdi");
        if gdi.is_file() {
            return Some(gdi);
        }
    }
    None
}

pub fn build_convert_preview(
    db_pool: &DbPool,
    req: &ConvertRequest,
    tools_dir: &Path,
) -> AppResult<ConvertPreview> {
    let (settings, roms) = db_pool.read(|db| {
        let s = db.get_settings()?;
        let r = db.get_roms_for_game_ids(&req.game_ids)?;
        Ok((s, r))
    })?;

    let missing_tool = match req.target.as_str() {
        "chd_cd" | "chd_dvd" => {
            let p = resolve_tool_path(&settings.chdman_path, &["chdman.exe", "chdman/chdman.exe"]);
            let managed = tools_dir.join("chdman.exe");
            if (p.is_empty() || !Path::new(&p).exists()) && !managed.exists() {
                Some("chdman".to_string())
            } else {
                None
            }
        }
        "rvz" => {
            let p = resolve_tool_path(
                &settings.dolphin_tool_path,
                &["DolphinTool.exe", "dolphin/DolphinTool.exe"],
            );
            let managed = tools_dir.join("DolphinTool.exe");
            if (p.is_empty() || !Path::new(&p).exists()) && !managed.exists() {
                Some("dolphin_tool".to_string())
            } else {
                None
            }
        }
        "torrentzip" => None,
        other => {
            return Err(AppError::InvalidInput(format!(
                "Unsupported conversion target: {other}"
            )));
        }
    };

    let mut items = Vec::new();
    let mut ready_count = 0usize;
    let mut skip_count = 0usize;
    let mut required_bytes = 0u64;
    let mut available_bytes = 0u64;
    let mut seen_games = std::collections::HashSet::new();

    for rom in roms {
        if !seen_games.insert(rom.game_id) {
            continue;
        }
        let Some(ref matched_raw) = rom.matched_file_path else {
            skip_count += 1;
            items.push(ConvertPreviewItem {
                game_id: rom.game_id,
                game_name: rom.game_name,
                source_path: String::new(),
                target_path: String::new(),
                source_size: 0,
                status: "skip".to_string(),
                reason: Some("No matched file on disk".to_string()),
            });
            continue;
        };

        let (disk_str, _member) = split_matched_path(matched_raw);
        let disk_path = PathBuf::from(disk_str);
        if !disk_path.is_file() {
            skip_count += 1;
            items.push(ConvertPreviewItem {
                game_id: rom.game_id,
                game_name: rom.game_name,
                source_path: disk_str.to_string(),
                target_path: String::new(),
                source_size: 0,
                status: "skip".to_string(),
                reason: Some("Source file missing on disk".to_string()),
            });
            continue;
        }

        if available_bytes == 0 {
            available_bytes = available_disk_space(&disk_path).unwrap_or(0);
        }
        let src_size = std::fs::metadata(&disk_path).map(|m| m.len()).unwrap_or(0);

        let (effective_src, target_ext) = match req.target.as_str() {
            "chd_cd" | "chd_dvd" => match find_disc_descriptor(&disk_path) {
                Some(p) => (p, "chd"),
                None => {
                    skip_count += 1;
                    items.push(ConvertPreviewItem {
                        game_id: rom.game_id,
                        game_name: rom.game_name,
                        source_path: disk_str.to_string(),
                        target_path: String::new(),
                        source_size: src_size,
                        status: "skip".to_string(),
                        reason: Some("Needs .cue, .gdi, or .iso source".to_string()),
                    });
                    continue;
                }
            },
            "rvz" => (disk_path.clone(), "rvz"),
            _ => (disk_path.clone(), "zip"),
        };

        let stem = Path::new(&rom.rom_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("output");
        let target_path = effective_src
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{stem}.{target_ext}"));

        required_bytes = required_bytes.saturating_add(src_size);
        ready_count += 1;
        items.push(ConvertPreviewItem {
            game_id: rom.game_id,
            game_name: rom.game_name,
            source_path: effective_src.display().to_string(),
            target_path: target_path.display().to_string(),
            source_size: src_size,
            status: "ready".to_string(),
            reason: None,
        });
    }

    Ok(ConvertPreview {
        target: req.target.clone(),
        ready_count,
        skip_count,
        required_bytes,
        available_bytes,
        missing_tool,
        items,
    })
}

pub fn apply_convert_games<F>(
    db_pool: &DbPool,
    req: &ConvertRequest,
    tools_dir: &Path,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<ConvertResult>
where
    F: Fn(usize, usize, &str),
{
    let preview = build_convert_preview(db_pool, req, tools_dir)?;
    if let Some(ref tool) = preview.missing_tool {
        return Err(AppError::ExternalTool(format!(
            "Required tool \"{tool}\" is not installed. Install it from Settings → Companion Tools."
        )));
    }
    if preview.available_bytes > 0 && preview.required_bytes > preview.available_bytes {
        return Err(AppError::InvalidInput(
            "Insufficient free disk space for safe staged conversion.".to_string(),
        ));
    }

    let (settings, roms) = db_pool.read(|db| {
        Ok((db.get_settings()?, db.get_roms_for_game_ids(&req.game_ids)?))
    })?;

    let chdman = {
        let p = resolve_tool_path(&settings.chdman_path, &["chdman.exe", "chdman/chdman.exe"]);
        if !p.is_empty() && Path::new(&p).exists() {
            p
        } else {
            tools_dir.join("chdman.exe").display().to_string()
        }
    };
    let dolphin = {
        let p = resolve_tool_path(
            &settings.dolphin_tool_path,
            &["DolphinTool.exe", "dolphin/DolphinTool.exe"],
        );
        if !p.is_empty() && Path::new(&p).exists() {
            p
        } else {
            tools_dir.join("DolphinTool.exe").display().to_string()
        }
    };

    let ready_items: Vec<_> = preview
        .items
        .into_iter()
        .filter(|i| i.status == "ready")
        .collect();
    let total = ready_items.len();
    let mut succeeded = 0usize;
    let skipped = preview.skip_count;
    let mut failed = 0usize;
    let mut bytes_saved = 0i64;
    let mut errors = Vec::new();
    let mut path_updates: Vec<(i64, String)> = Vec::new();
    let mut journal_entries: Vec<(Option<i64>, Option<i64>, String, String)> = Vec::new();

    for (idx, item) in ready_items.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("Conversion cancelled by user.".to_string()));
        }
        on_progress(idx + 1, total, &item.game_name);

        let game_roms: Vec<_> = roms.iter().filter(|r| r.game_id == item.game_id).collect();
        let Some(primary_rom) = game_roms.first() else {
            continue;
        };

        let src_path = PathBuf::from(&item.source_path);
        let conv_res = match req.target.as_str() {
            "chd_cd" => chd::convert_to_chd(&src_path, false, &chdman),
            "chd_dvd" => chd::convert_to_chd(&src_path, true, &chdman),
            "rvz" => rvz::convert_to_rvz(&src_path, &dolphin),
            "torrentzip" => torrentzip::convert_to_torrentzip(
                primary_rom
                    .matched_file_path
                    .as_deref()
                    .unwrap_or(&item.source_path),
                &primary_rom.rom_name,
                primary_rom.crc.as_deref(),
            ),
            _ => continue,
        };

        match conv_res {
            Ok((dest_path, out_size)) => {
                succeeded += 1;
                bytes_saved += (item.source_size as i64) - (out_size as i64);
                let dest_display = if req.target == "torrentzip" {
                    format!("{} :: {}", dest_path.display(), primary_rom.rom_name)
                } else {
                    dest_path.display().to_string()
                };
                for gr in &game_roms {
                    path_updates.push((gr.id, dest_display.clone()));
                }
                journal_entries.push((
                    Some(primary_rom.id),
                    Some(primary_rom.system_id),
                    item.source_path.clone(),
                    dest_path.display().to_string(),
                ));

                if req.trash_sources && dest_path != src_path {
                    let _ = move_to_trash(&src_path);
                    for gr in &game_roms {
                        if let Some(ref mp) = gr.matched_file_path {
                            let p = PathBuf::from(split_matched_path(mp).0);
                            if p != src_path && p != dest_path && p.exists() {
                                let _ = move_to_trash(&p);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{}: {}", item.game_name, e));
            }
        }
    }

    let batch_id = if !path_updates.is_empty() {
        db_pool.write(|db| {
            db.update_matched_rom_paths(&path_updates)?;
            let ts = crate::portable::now_epoch_string();
            let summary = format!("Converted {succeeded} game(s) to {}", req.target);
            let bid = db.create_file_op_batch(&ts, "convert", &summary, "applied")?;
            for (rid, sid, src, dst) in &journal_entries {
                db.insert_file_op_entry(bid, *rid, *sid, "convert", src, dst, "applied", None)?;
            }
            Ok(Some(bid))
        })?
    } else {
        None
    };

    Ok(ConvertResult {
        succeeded,
        skipped,
        failed,
        bytes_saved,
        batch_id,
        errors,
    })
}
