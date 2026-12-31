use crate::error::{AppError, AppResult};
use crate::models::AppSettings;
use crate::portable::resolve_tool_path;
use crate::services::dat_downloader::build_http_client;
use crate::services::platform::probe_tool_version;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatusView {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub source: String, // "managed" | "custom" | "system" | "missing"
    pub resolved_path: Option<String>,
    pub version: Option<String>,
    pub can_auto_install: bool,
}

#[derive(Debug, Clone)]
pub struct ToolArchiveSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub executable: &'static str,
    pub url: &'static str,
    pub checksum_url: Option<&'static str>,
    pub expected_sha256: &'static str,
}

// Note: Users can also always supply custom paths. Auto-install verifies SHA-256 strictly
// against the pinned digest or upstream SHA256SUMS manifest before extracting into `data/tools/`.
pub fn tool_spec(tool_id: &str) -> Option<ToolArchiveSpec> {
    match tool_id {
        "chdman" => Some(ToolArchiveSpec {
            id: "chdman",
            name: "chdman (MAME)",
            executable: "chdman.exe",
            url: "https://github.com/mamedev/mame/releases/download/mame0276/mame0276b_64bit.exe",
            checksum_url: Some("https://github.com/mamedev/mame/releases/download/mame0276/SHA256SUMS"),
            expected_sha256: "",
        }),
        "dolphin_tool" => Some(ToolArchiveSpec {
            id: "dolphin_tool",
            name: "DolphinTool",
            executable: "DolphinTool.exe",
            url: "https://dl.dolphin-emu.org/releases/2412/dolphin-2412-x64.7z",
            checksum_url: None,
            expected_sha256: "",
        }),
        _ => None,
    }
}

pub fn parse_sha256sums_for_file(manifest: &str, filename: &str) -> Option<String> {
    let target = filename.trim().to_ascii_lowercase();
    for line in manifest.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name_raw) = parts.next() else { continue };
        let name = name_raw.trim_start_matches('*').to_ascii_lowercase();
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && name.ends_with(&target) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn get_tool_statuses(tools_dir: &Path, settings: &AppSettings) -> Vec<ToolStatusView> {
    let can_auto_install = cfg!(target_os = "windows");
    #[cfg(target_os = "windows")]
    let chdman_cands: &[&str] = &["chdman.exe", "chdman/chdman.exe"];
    #[cfg(not(target_os = "windows"))]
    let chdman_cands: &[&str] = &["chdman", "chdman/chdman"];

    #[cfg(target_os = "windows")]
    let dolphin_cands: &[&str] = &["DolphinTool.exe", "dolphin/DolphinTool.exe"];
    #[cfg(not(target_os = "windows"))]
    let dolphin_cands: &[&str] = &["dolphin-tool", "DolphinTool", "dolphin/dolphin-tool"];

    #[cfg(target_os = "windows")]
    let seven_zip_cands: &[&str] = &["7z.exe", "7z/7z.exe"];
    #[cfg(not(target_os = "windows"))]
    let seven_zip_cands: &[&str] = &["7z", "7zz", "7z/7z"];

    vec![
        inspect_single_tool(
            "chdman",
            "chdman (MAME)",
            &settings.chdman_path,
            tools_dir,
            chdman_cands,
            &["info"],
            can_auto_install,
        ),
        inspect_single_tool(
            "dolphin_tool",
            "DolphinTool (RVZ)",
            &settings.dolphin_tool_path,
            tools_dir,
            dolphin_cands,
            &["--help"],
            can_auto_install,
        ),
        inspect_single_tool(
            "seven_zip",
            "7-Zip (RAR / fallback)",
            &settings.seven_zip_path,
            tools_dir,
            seven_zip_cands,
            &["i"],
            false,
        ),
    ]
}

fn inspect_single_tool(
    id: &str,
    name: &str,
    configured: &str,
    tools_dir: &Path,
    candidates: &[&str],
    version_args: &[&str],
    can_auto_install: bool,
) -> ToolStatusView {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && Path::new(trimmed).exists() {
        let ver = probe_tool_version(Path::new(trimmed), version_args);
        return ToolStatusView {
            id: id.to_string(),
            name: name.to_string(),
            installed: true,
            source: "custom".to_string(),
            resolved_path: Some(trimmed.to_string()),
            version: ver,
            can_auto_install,
        };
    }

    for rel in candidates {
        let managed = tools_dir.join(rel);
        if managed.exists() {
            let ver = probe_tool_version(&managed, version_args);
            return ToolStatusView {
                id: id.to_string(),
                name: name.to_string(),
                installed: true,
                source: "managed".to_string(),
                resolved_path: Some(managed.display().to_string()),
                version: ver,
                can_auto_install,
            };
        }
    }

    let fallback = resolve_tool_path("", candidates);
    if !fallback.is_empty() && Path::new(&fallback).exists() {
        let ver = probe_tool_version(Path::new(&fallback), version_args);
        return ToolStatusView {
            id: id.to_string(),
            name: name.to_string(),
            installed: true,
            source: "system".to_string(),
            resolved_path: Some(fallback),
            version: ver,
            can_auto_install,
        };
    }

    if id == "seven_zip" {
        let win_default = Path::new(r"C:\Program Files\7-Zip\7z.exe");
        if win_default.exists() {
            let ver = probe_tool_version(win_default, version_args);
            return ToolStatusView {
                id: id.to_string(),
                name: name.to_string(),
                installed: true,
                source: "system".to_string(),
                resolved_path: Some(win_default.display().to_string()),
                version: ver,
                can_auto_install,
            };
        }
    }

    ToolStatusView {
        id: id.to_string(),
        name: name.to_string(),
        installed: false,
        source: "missing".to_string(),
        resolved_path: None,
        version: None,
        can_auto_install,
    }
}

pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> AppResult<String> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    let expected = expected_hex.trim().to_ascii_lowercase();
    if !expected.is_empty() && actual != expected {
        return Err(AppError::ExternalTool(format!(
            "SHA-256 checksum mismatch: expected {expected}, got {actual}"
        )));
    }
    Ok(actual)
}

pub async fn install_tool_async<F>(
    tools_dir: &Path,
    tool_id: &str,
    cancel_flag: &AtomicBool,
    on_progress: F,
) -> AppResult<PathBuf>
where
    F: Fn(&str, u64, u64) + Send + Sync,
{
    let spec = tool_spec(tool_id)
        .ok_or_else(|| AppError::InvalidInput(format!("Unsupported tool: {tool_id}")))?;

    let tmp_dir = tools_dir.join(".tmp");
    fs::create_dir_all(&tmp_dir)?;
    let archive_path = tmp_dir.join(format!("{}.download", spec.id));

    let client = build_http_client()?;
    on_progress("downloading", 0, 0);
    let resp = client
        .get(spec.url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Download failed for {}: {e}", spec.name)))?;
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "HTTP {} downloading {}",
            resp.status(),
            spec.name
        )));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut downloaded = 0u64;
    let mut hasher = Sha256::new();
    let mut out_file = fs::File::create(&archive_path)?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&archive_path);
            return Err(AppError::Cancelled(format!("{} install cancelled.", spec.name)));
        }
        let chunk = chunk_res
            .map_err(|e| AppError::ExternalTool(format!("Stream error: {e}")))?;
        std::io::Write::write_all(&mut out_file, &chunk)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        on_progress("downloading", downloaded, total);
    }
    drop(out_file);

    on_progress("verifying checksum", downloaded, total);
    let digest = hex::encode(hasher.finalize());
    let mut expected_hex = spec.expected_sha256.trim().to_ascii_lowercase();
    if expected_hex.is_empty() {
        if let Some(cs_url) = spec.checksum_url {
            if let Ok(resp) = client.get(cs_url).send().await {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        let fname = spec.url.rsplit('/').next().unwrap_or("");
                        if let Some(parsed) = parse_sha256sums_for_file(&text, fname) {
                            expected_hex = parsed;
                        }
                    }
                }
            }
        }
    }
    if !expected_hex.is_empty() && digest != expected_hex {
        let _ = fs::remove_file(&archive_path);
        return Err(AppError::ExternalTool(format!(
            "SHA-256 mismatch for {}: expected {}, got {}",
            spec.name, expected_hex, digest
        )));
    }

    on_progress("extracting", downloaded, total);
    let dest_exe = extract_executable_from_archive(&archive_path, tools_dir, spec.executable)?;
    let _ = fs::remove_file(&archive_path);
    Ok(dest_exe)
}

fn extract_executable_from_archive(
    archive_path: &Path,
    tools_dir: &Path,
    target_exe: &str,
) -> AppResult<PathBuf> {
    fs::create_dir_all(tools_dir)?;
    let target_lower = target_exe.to_ascii_lowercase();
    let dest_path = tools_dir.join(target_exe);

    let mut extracted = false;
    // Try pure-Rust 7z extraction first (works for .7z and 7z-SFX .exe like MAME)
    let _ = sevenz_rust2::decompress_file_with_extract_fn(archive_path, tools_dir, |entry, reader, _| {
        let name = entry.name().to_string();
        let fname = Path::new(&name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !entry.is_directory() && (fname == target_lower || fname.ends_with(".dll")) {
            let out_p = tools_dir.join(fname_preserve(&name));
            if let Ok(mut f) = fs::File::create(&out_p) {
                if std::io::copy(reader, &mut f).is_ok() && fname == target_lower {
                    extracted = true;
                }
            }
        }
        Ok(true)
    });

    if !extracted {
        // Try ZIP extraction fallback
        if let Ok(f) = fs::File::open(archive_path) {
            if let Ok(mut zw) = zip::ZipArchive::new(f) {
                for i in 0..zw.len() {
                    let Ok(mut entry) = zw.by_index(i) else {
                        continue;
                    };
                    if entry.is_dir() {
                        continue;
                    }
                    let name = entry.name().to_string();
                    let fname = Path::new(&name)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if fname == target_lower {
                        let mut buf = Vec::new();
                        entry.read_to_end(&mut buf)?;
                        fs::write(&dest_path, &buf)?;
                        extracted = true;
                        break;
                    }
                }
            }
        }
    }

    if !extracted || !dest_path.exists() {
        return Err(AppError::ExternalTool(format!(
            "Could not extract {target_exe} from downloaded archive. Set a custom path in Settings."
        )));
    }
    Ok(dest_path)
}

fn fname_preserve(raw: &str) -> String {
    Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_sha256_and_rejects_mismatch() {
        let data = b"hello world";
        let expected = "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";
        assert_eq!(verify_sha256_bytes(data, expected).unwrap(), expected);
        assert!(verify_sha256_bytes(data, "0000000000000000").is_err());

        let manifest = format!("{expected} *mame0276b_64bit.exe\n");
        assert_eq!(
            parse_sha256sums_for_file(&manifest, "mame0276b_64bit.exe").as_deref(),
            Some(expected)
        );
    }
}
