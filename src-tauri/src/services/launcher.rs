use crate::error::{AppError, AppResult};
use crate::services::platform;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorPresetView {
    pub id: String,
    pub name: String,
    pub args_template: String,
    pub needs_core: bool,
    pub extract_archives: bool,
    pub catalog_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorProfileView {
    pub id: i64,
    pub system_id: i64,
    pub name: String,
    pub exe_path: String,
    pub core_path: Option<String>,
    pub args_template: String,
    pub extract_archives: bool,
    pub is_default: bool,
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorProfileInput {
    pub id: Option<i64>,
    pub system_id: i64,
    pub name: String,
    pub exe_path: String,
    pub core_path: Option<String>,
    pub args_template: String,
    #[serde(default)]
    pub extract_archives: bool,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedEmulatorView {
    pub preset_id: String,
    pub name: String,
    pub exe_path: String,
    pub args_template: String,
    pub needs_core: bool,
    pub extract_archives: bool,
    pub catalog_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySessionView {
    pub id: i64,
    pub game_id: i64,
    pub launch_kind: String,
    pub launcher_name: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub game_id: i64,
    pub session_id: Option<i64>,
    pub launcher_name: String,
    pub launch_kind: String,
    pub tracking_play_time: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySessionEndedPayload {
    pub game_id: i64,
    pub session_id: i64,
    pub launcher_name: String,
    pub duration_secs: i64,
    pub total_play_time_secs: i64,
    pub play_count: i64,
}

struct PresetDef {
    id: &'static str,
    name: &'static str,
    args_template: &'static str,
    needs_core: bool,
    extract_archives: bool,
    catalog_ids: &'static [&'static str],
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    win_exes: &'static [&'static str],
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    unix_exes: &'static [&'static str],
}

const PRESETS: &[PresetDef] = &[
    PresetDef {
        id: "retroarch",
        name: "RetroArch",
        args_template: "-L \"{core}\" \"{rom}\"",
        needs_core: true,
        extract_archives: false,
        catalog_ids: &[
            "nes", "fds", "snes", "n64", "gb", "gbc", "gba", "nds", "virtualboy", "psx",
            "genesis", "mastersystem", "gamegear", "segacd", "sega32x", "saturn", "dreamcast",
            "pce", "pcecd", "atari2600", "atari5200", "atari7800", "lynx", "ngp", "ngpc",
        ],
        win_exes: &["retroarch.exe"],
        unix_exes: &["retroarch"],
    },
    PresetDef {
        id: "dolphin",
        name: "Dolphin",
        args_template: "-b -e \"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["gc", "wii"],
        win_exes: &["Dolphin.exe"],
        unix_exes: &["dolphin-emu", "Dolphin"],
    },
    PresetDef {
        id: "pcsx2",
        name: "PCSX2",
        args_template: "-batch -- \"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["ps2"],
        win_exes: &["pcsx2-qt.exe", "pcsx2.exe"],
        unix_exes: &["pcsx2-qt", "pcsx2"],
    },
    PresetDef {
        id: "duckstation",
        name: "DuckStation",
        args_template: "-batch -- \"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["psx"],
        win_exes: &["duckstation-qt-x64-ReleaseLTCG.exe", "duckstation-qt.exe"],
        unix_exes: &["duckstation-qt", "duckstation"],
    },
    PresetDef {
        id: "ares",
        name: "ares",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: false,
        catalog_ids: &[
            "nes", "fds", "snes", "n64", "gb", "gbc", "gba", "genesis", "mastersystem",
            "gamegear", "segacd", "sega32x", "psx", "pce",
        ],
        win_exes: &["ares.exe"],
        unix_exes: &["ares"],
    },
    PresetDef {
        id: "mesen",
        name: "Mesen",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: false,
        catalog_ids: &["nes", "fds", "snes", "gb", "gbc", "gba", "pce"],
        win_exes: &["Mesen.exe"],
        unix_exes: &["mesen", "Mesen"],
    },
    PresetDef {
        id: "mgba",
        name: "mGBA",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: false,
        catalog_ids: &["gb", "gbc", "gba"],
        win_exes: &["mGBA.exe"],
        unix_exes: &["mgba-qt", "mgba"],
    },
    PresetDef {
        id: "melonds",
        name: "melonDS",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: false,
        catalog_ids: &["nds"],
        win_exes: &["melonDS.exe"],
        unix_exes: &["melonDS", "melonds"],
    },
    PresetDef {
        id: "ppsspp",
        name: "PPSSPP",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["psp"],
        win_exes: &["PPSSPPWindows64.exe", "PPSSPPWindows.exe"],
        unix_exes: &["PPSSPPSDL", "ppsspp"],
    },
    PresetDef {
        id: "flycast",
        name: "Flycast",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["dreamcast"],
        win_exes: &["flycast.exe"],
        unix_exes: &["flycast"],
    },
    PresetDef {
        id: "rpcs3",
        name: "RPCS3",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["ps3"],
        win_exes: &["rpcs3.exe"],
        unix_exes: &["rpcs3"],
    },
    PresetDef {
        id: "azahar",
        name: "Azahar / Citra",
        args_template: "\"{rom}\"",
        needs_core: false,
        extract_archives: true,
        catalog_ids: &["3ds"],
        win_exes: &["azahar.exe", "citra-qt.exe"],
        unix_exes: &["azahar", "citra-qt"],
    },
];

pub fn get_emulator_presets() -> Vec<EmulatorPresetView> {
    PRESETS
        .iter()
        .map(|p| EmulatorPresetView {
            id: p.id.to_string(),
            name: p.name.to_string(),
            args_template: p.args_template.to_string(),
            needs_core: p.needs_core,
            extract_archives: p.extract_archives,
            catalog_ids: p.catalog_ids.iter().map(|s| (*s).to_string()).collect(),
        })
        .collect()
}

pub fn autodetect_emulators() -> Vec<DetectedEmulatorView> {
    let mut found = Vec::new();
    for preset in PRESETS {
        if let Some(path) = find_emulator_binary(preset) {
            found.push(DetectedEmulatorView {
                preset_id: preset.id.to_string(),
                name: preset.name.to_string(),
                exe_path: path.display().to_string(),
                args_template: preset.args_template.to_string(),
                needs_core: preset.needs_core,
                extract_archives: preset.extract_archives,
                catalog_ids: preset.catalog_ids.iter().map(|s| (*s).to_string()).collect(),
            });
        }
    }
    found
}

fn find_emulator_binary(preset: &PresetDef) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let exes = preset.win_exes;
    #[cfg(not(target_os = "windows"))]
    let exes = preset.unix_exes;

    if let Some(p) = platform::find_in_path(exes) {
        return Some(p);
    }

    #[cfg(target_os = "windows")]
    {
        let mut bases: Vec<PathBuf> = Vec::new();
        for key in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA", "APPDATA"] {
            if let Ok(val) = std::env::var(key) {
                bases.push(PathBuf::from(val));
            }
        }
        bases.push(PathBuf::from(r"C:\"));
        bases.push(PathBuf::from(r"C:\Emulators"));

        let folders: &[&str] = match preset.id {
            "retroarch" => &["RetroArch-Win64", "RetroArch"],
            "dolphin" => &["Dolphin-x64", "Dolphin"],
            "pcsx2" => &["PCSX2", "PCSX2-qt"],
            "duckstation" => &["DuckStation"],
            "ares" => &["ares"],
            "mesen" => &["Mesen"],
            "mgba" => &["mGBA"],
            "melonds" => &["melonDS"],
            "ppsspp" => &["PPSSPP"],
            "flycast" => &["Flycast"],
            "rpcs3" => &["RPCS3"],
            "azahar" => &["Azahar", "Citra"],
            _ => &[],
        };
        for base in bases {
            for folder in folders {
                for exe in exes {
                    let cand = base.join(folder).join(exe);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let app_names: &[&str] = match preset.id {
            "retroarch" => &["RetroArch.app/Contents/MacOS/RetroArch"],
            "dolphin" => &["Dolphin.app/Contents/MacOS/Dolphin"],
            "pcsx2" => &["PCSX2.app/Contents/MacOS/PCSX2"],
            "duckstation" => &["DuckStation.app/Contents/MacOS/DuckStation"],
            "ares" => &["ares.app/Contents/MacOS/ares"],
            "mgba" => &["mGBA.app/Contents/MacOS/mGBA"],
            "melonds" => &["melonDS.app/Contents/MacOS/melonDS"],
            "ppsspp" => &["PPSSPP.app/Contents/MacOS/PPSSPPSDL"],
            "flycast" => &["Flycast.app/Contents/MacOS/Flycast"],
            "rpcs3" => &["RPCS3.app/Contents/MacOS/rpcs3"],
            _ => &[],
        };
        for rel in app_names {
            let cand = PathBuf::from("/Applications").join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    None
}

fn tokenize_args(template: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in template.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

pub fn build_launch_args(
    template: &str,
    rom_path: &Path,
    core_path: Option<&Path>,
) -> Vec<String> {
    let rom_str = rom_path.display().to_string();
    let rom_dir = rom_path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let rom_stem = rom_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let core_str = core_path.map(|p| p.display().to_string());

    let raw_tokens = tokenize_args(template);
    let mut out = Vec::with_capacity(raw_tokens.len() + 1);
    let mut has_rom_placeholder = false;
    let mut skip_next = false;

    for i in 0..raw_tokens.len() {
        if skip_next {
            skip_next = false;
            continue;
        }
        let tok = &raw_tokens[i];
        if tok == "-L"
            && core_str.is_none()
            && raw_tokens
                .get(i + 1)
                .is_some_and(|next| next.contains("{core}"))
        {
            skip_next = true;
            continue;
        }
        if tok.contains("{core}") && core_str.is_none() {
            continue;
        }
        if tok.contains("{rom}") {
            has_rom_placeholder = true;
        }
        let substituted = tok
            .replace("{rom}", &rom_str)
            .replace("{core}", core_str.as_deref().unwrap_or(""))
            .replace("{rom_dir}", &rom_dir)
            .replace("{rom_stem}", &rom_stem);
        if !substituted.is_empty() {
            out.push(substituted);
        }
    }

    if !has_rom_placeholder && !rom_str.is_empty() {
        out.push(rom_str);
    }
    out
}

pub fn split_archive_member_path(matched_file_path: &str) -> (PathBuf, Option<String>) {
    if let Some((disk, member)) = matched_file_path.split_once(" :: ") {
        let member_trim = member.trim();
        (
            PathBuf::from(disk.trim()),
            if member_trim.is_empty() {
                None
            } else {
                Some(member_trim.to_string())
            },
        )
    } else {
        (PathBuf::from(matched_file_path.trim()), None)
    }
}

pub fn resolve_rom_launch_path(
    matched_file_path: &str,
    extract_archives: bool,
    launch_cache_dir: &Path,
    game_id: i64,
) -> AppResult<PathBuf> {
    let (disk_path, member_opt) = split_archive_member_path(matched_file_path);
    if !disk_path.exists() {
        return Err(AppError::NotFound(format!(
            "ROM file does not exist: {}",
            disk_path.display()
        )));
    }
    let ext = disk_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !extract_archives || !matches!(ext.as_str(), "zip" | "7z") {
        return Ok(disk_path);
    }

    let game_cache = launch_cache_dir.join(format!("game_{game_id}"));
    fs::create_dir_all(&game_cache)?;
    let archive_mtime = disk_path.metadata().and_then(|m| m.modified()).ok();

    if ext == "zip" {
        let file = fs::File::open(&disk_path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let target_idx = if let Some(ref wanted) = member_opt {
            (0..archive.len()).find(|&i| {
                archive
                    .by_index(i)
                    .ok()
                    .is_some_and(|e| e.name().eq_ignore_ascii_case(wanted))
            })
        } else {
            (0..archive.len()).find(|&i| archive.by_index(i).ok().is_some_and(|e| !e.is_dir()))
        };
        let Some(idx) = target_idx else {
            return Err(AppError::NotFound(format!(
                "No extractable ROM found inside {}",
                disk_path.display()
            )));
        };
        let mut entry = archive.by_index(idx)?;
        let file_name = Path::new(entry.name())
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("rom.bin")
            .to_string();
        let out_path = game_cache.join(file_name);

        let up_to_date = out_path.is_file()
            && match (archive_mtime, out_path.metadata().and_then(|m| m.modified()).ok()) {
                (Some(a), Some(b)) => b >= a,
                _ => false,
            };
        if !up_to_date {
            let mut out_file = fs::File::create(&out_path)?;
            io::copy(&mut entry, &mut out_file)?;
        }
        return Ok(out_path);
    }

    // 7z extraction
    sevenz_rust2::decompress_file(&disk_path, &game_cache)
        .map_err(|e| AppError::ExternalTool(format!("Failed to extract 7z archive: {e}")))?;
    if let Some(ref wanted) = member_opt {
        let wanted_name = Path::new(wanted)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(wanted);
        let direct = game_cache.join(wanted_name);
        if direct.is_file() {
            return Ok(direct);
        }
    }
    walkdir::WalkDir::new(&game_cache)
        .into_iter()
        .filter_map(|e| e.ok())
        .find(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "No extractable ROM found inside {}",
                disk_path.display()
            ))
        })
}

/// Spawns a GUI emulator or native port process without hiding its window.
pub fn spawn_tracked_process(exe_path: &Path, args: &[String]) -> AppResult<Child> {
    if !exe_path.exists() {
        return Err(AppError::NotFound(format!(
            "Executable does not exist: {}",
            exe_path.display()
        )));
    }
    let mut cmd = Command::new(exe_path);
    cmd.args(args);
    if let Some(parent) = exe_path.parent() {
        if parent.is_dir() {
            cmd.current_dir(parent);
        }
    }
    cmd.spawn()
        .map_err(|e| AppError::ExternalTool(format!("Failed to launch {}: {e}", exe_path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn builds_launch_args_with_quotes_and_core_fallback() {
        let rom = Path::new(r"C:\My ROMs\Super Mario.sfc");
        let core = Path::new(r"C:\RetroArch\cores\snes9x_libretro.dll");

        let args = build_launch_args("-L \"{core}\" \"{rom}\"", rom, Some(core));
        assert_eq!(
            args,
            vec![
                "-L",
                r"C:\RetroArch\cores\snes9x_libretro.dll",
                r"C:\My ROMs\Super Mario.sfc"
            ]
        );

        let no_core = build_launch_args("-L \"{core}\" \"{rom}\"", rom, None);
        assert_eq!(no_core, vec![r"C:\My ROMs\Super Mario.sfc"]);

        let appended = build_launch_args("-batch", rom, None);
        assert_eq!(appended, vec!["-batch", r"C:\My ROMs\Super Mario.sfc"]);
    }

    #[test]
    fn resolves_loose_and_zip_member_launch_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let zip_path = tmp.path().join("game.zip");
        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("Game (USA).sfc", opts).unwrap();
            zip.write_all(b"ROMDATA123").unwrap();
            zip.finish().unwrap();
        }
        let spec = format!("{} :: Game (USA).sfc", zip_path.display());

        let direct = resolve_rom_launch_path(&spec, false, &cache, 42).unwrap();
        assert_eq!(direct, zip_path);

        let extracted = resolve_rom_launch_path(&spec, true, &cache, 42).unwrap();
        assert!(extracted.is_file());
        assert_eq!(
            extracted.file_name().and_then(|s| s.to_str()),
            Some("Game (USA).sfc")
        );
        assert_eq!(fs::read(&extracted).unwrap(), b"ROMDATA123");
    }
}
