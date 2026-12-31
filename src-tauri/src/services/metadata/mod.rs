pub mod igdb;
pub mod screenscraper;

use crate::services::media::{
    build_libretro_asset_urls, is_valid_image_bytes, sanitize_libretro_title,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMetadataView {
    pub game_id: i64,
    pub release_year: Option<i64>,
    pub genre: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub overview: Option<String>,
    pub players: Option<String>,
    pub rating: Option<f64>,
    pub provider: Option<String>,
    pub provider_game_id: Option<String>,
    pub screenshots: Vec<String>,
    pub fetched_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScrapedMetadata {
    pub release_year: Option<i64>,
    pub genre: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub overview: Option<String>,
    pub players: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
    pub provider_game_id: Option<String>,
    pub screenshot_urls: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MetadataGameInput {
    pub game_id: i64,
    pub system_id: i64,
    pub catalog_id: Option<String>,
    pub media_slug: Option<String>,
    pub name: String,
    pub primary_rom_name: Option<String>,
    pub primary_crc: Option<String>,
    pub primary_md5: Option<String>,
    pub primary_sha1: Option<String>,
    pub primary_size: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataFetchResult {
    pub fetched: usize,
    pub skipped: usize,
    pub missing: usize,
    pub failed: usize,
    pub screenshots_cached: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataConnectionTestResult {
    pub ok: bool,
    pub provider: String,
    pub message: String,
}

/// Cleans a No-Intro/Redump title for metadata search (strips region/revision tags and moves
/// trailing articles such as `", The"` to the front).
pub fn clean_title_for_search(dat_name: &str) -> String {
    let mut base = dat_name.trim();
    if let Some(idx) = base.find(" # ") {
        base = &base[..idx];
    }
    if let Some(idx) = base.find(['(', '[']) {
        base = &base[..idx];
    }
    let mut s = base.trim().to_string();
    for (suffix, prefix) in [(", The", "The "), (", An", "An "), (", A", "A ")] {
        if let Some(idx) = s.find(&format!("{suffix} - ")) {
            let rest = &s[idx + suffix.len()..];
            s = format!("{prefix}{}{rest}", &s[..idx]);
            break;
        }
        if let Some(idx) = s.find(&format!("{suffix}: ")) {
            let rest = &s[idx + suffix.len()..];
            s = format!("{prefix}{}{rest}", &s[..idx]);
            break;
        }
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = format!("{prefix}{stripped}");
            break;
        }
    }
    s.trim().to_string()
}

/// Computes a portable path relative to `data/media/` for a cached game screenshot.
pub fn screenshot_cache_rel_path(
    media_slug: &str,
    game_name: &str,
    index: usize,
    ext: &str,
) -> String {
    let folder = sanitize_libretro_title(media_slug);
    let mut hasher = Sha256::new();
    hasher.update(game_name.as_bytes());
    let digest = hex::encode(hasher.finalize());
    let short_hash = &digest[..16];
    let clean_ext = if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        "jpg"
    } else {
        "png"
    };
    format!("{folder}/screenshots/{short_hash}_{index}.{clean_ext}")
}

/// Downloads up to 2 valid PNG/JPEG screenshots into `data/media/` and returns their relative paths.
pub async fn download_screenshots_async(
    client: &reqwest::Client,
    media_dir: &Path,
    media_slug: &str,
    game_name: &str,
    urls: &[String],
) -> Vec<String> {
    let mut saved = Vec::new();
    for (idx, url) in urls.iter().take(2).enumerate() {
        let lower = url.to_ascii_lowercase();
        let ext = if lower.contains(".jpg") || lower.contains(".jpeg") {
            "jpg"
        } else {
            "png"
        };
        let rel = screenshot_cache_rel_path(media_slug, game_name, idx, ext);
        let dest = media_dir.join(&rel);
        if dest.is_file() && dest.metadata().map(|m| m.len() > 64).unwrap_or(false) {
            saved.push(rel);
            continue;
        }

        let resp = match client.get(url).send().await {
            Ok(r) if r.status().is_success() => r,
            _ => continue,
        };
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(_) => continue,
        };
        if !is_valid_image_bytes(&bytes) {
            continue;
        }
        let actual_ext = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "jpg"
        } else {
            "png"
        };
        let final_rel = screenshot_cache_rel_path(media_slug, game_name, idx, actual_ext);
        let final_dest = media_dir.join(&final_rel);
        if let Some(parent) = final_dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        let tmp = final_dest.with_extension(format!("{actual_ext}.tmp"));
        if fs::write(&tmp, &bytes).is_err() {
            continue;
        }
        if final_dest.exists() {
            let _ = fs::remove_file(&final_dest);
        }
        if fs::rename(&tmp, &final_dest).is_err() {
            let _ = fs::remove_file(&tmp);
            continue;
        }
        saved.push(final_rel);
    }
    saved
}

/// Downloads the first valid PNG/JPEG screenshot from candidate URLs into slot `index`.
pub async fn download_first_valid_screenshot_async(
    client: &reqwest::Client,
    media_dir: &Path,
    media_slug: &str,
    game_name: &str,
    index: usize,
    urls: &[String],
) -> Option<String> {
    for ext in ["png", "jpg"] {
        let rel = screenshot_cache_rel_path(media_slug, game_name, index, ext);
        let dest = media_dir.join(&rel);
        if dest.is_file() && dest.metadata().map(|m| m.len() > 64).unwrap_or(false) {
            return Some(rel);
        }
    }

    for url in urls {
        let resp = match client.get(url).send().await {
            Ok(r) if r.status().is_success() => r,
            _ => continue,
        };
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(_) => continue,
        };
        if !is_valid_image_bytes(&bytes) {
            continue;
        }
        let actual_ext = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "jpg"
        } else {
            "png"
        };
        let final_rel = screenshot_cache_rel_path(media_slug, game_name, index, actual_ext);
        let final_dest = media_dir.join(&final_rel);
        if let Some(parent) = final_dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        let tmp = final_dest.with_extension(format!("{actual_ext}.tmp"));
        if fs::write(&tmp, &bytes).is_err() {
            continue;
        }
        if final_dest.exists() {
            let _ = fs::remove_file(&final_dest);
        }
        if fs::rename(&tmp, &final_dest).is_err() {
            let _ = fs::remove_file(&tmp);
            continue;
        }
        return Some(final_rel);
    }
    None
}

/// Zero-key fallback: fetches `Named_Snaps` and `Named_Titles` screenshots via GitHub raw mirror
/// first, falling back to `thumbnails.libretro.com`.
pub async fn fetch_libretro_screenshots_async(
    client: &reqwest::Client,
    media_dir: &Path,
    media_slug: &str,
    game_name: &str,
) -> Vec<String> {
    let mut saved = Vec::new();
    for (idx, category) in ["Named_Snaps", "Named_Titles"].iter().enumerate() {
        let urls = build_libretro_asset_urls(media_slug, category, game_name);
        if let Some(rel) =
            download_first_valid_screenshot_async(client, media_dir, media_slug, game_name, idx, &urls)
                .await
        {
            saved.push(rel);
        }
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_nointro_titles_for_search() {
        assert_eq!(
            clean_title_for_search("Legend of Zelda, The - Ocarina of Time (USA) (Rev 2)"),
            "The Legend of Zelda - Ocarina of Time"
        );
        assert_eq!(
            clean_title_for_search("Chrono Trigger (USA) [!]"),
            "Chrono Trigger"
        );
        assert_eq!(
            clean_title_for_search("Super Metroid, The (Japan, USA)"),
            "The Super Metroid"
        );
    }

    #[test]
    fn screenshot_rel_path_is_portable() {
        let rel = screenshot_cache_rel_path("Nintendo - SNES", "Chrono Trigger (USA)", 0, "png");
        assert!(rel.starts_with("Nintendo - SNES/screenshots/"));
        assert!(rel.ends_with("_0.png"));
        assert!(!rel.contains('\\'));
    }
}
