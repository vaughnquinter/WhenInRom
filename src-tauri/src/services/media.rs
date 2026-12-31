use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxartFetchResult {
    pub fetched: usize,
    pub already_cached: usize,
    pub missing: usize,
    pub failed: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCacheStats {
    pub cached_count: i64,
    pub missing_count: i64,
    pub pending_count: i64,
    pub disk_bytes: u64,
}

/// Replaces characters that Libretro-Thumbnails forbids in filenames (`&*/:\`<>?\|"`).
pub fn sanitize_libretro_title(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|' | '"' => '_',
            other => other,
        })
        .collect()
}

pub fn encode_uri_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.as_bytes() {
        let ch = *byte;
        if ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_' | b'.' | b'~') {
            out.push(ch as char);
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", ch));
        }
    }
    out
}

/// Converts a Libretro media slug into its GitHub `libretro-thumbnails` repository name.
pub fn libretro_github_repo_slug(media_slug: &str) -> String {
    media_slug
        .chars()
        .map(|c| match c {
            ' ' | '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|' | '"' | '+' => '_',
            other => other,
        })
        .collect()
}

/// Returns candidate URLs for a Libretro asset (`Named_Boxarts`, `Named_Snaps`, `Named_Titles`):
/// primary `raw.githubusercontent.com/libretro-thumbnails` mirror, then `thumbnails.libretro.com`.
pub fn build_libretro_asset_urls(media_slug: &str, category: &str, game_name: &str) -> Vec<String> {
    let repo_slug = libretro_github_repo_slug(media_slug);
    let sanitized_slug = sanitize_libretro_title(media_slug);
    let sanitized_name = sanitize_libretro_title(game_name);
    let encoded_name = encode_uri_segment(&sanitized_name);
    vec![
        format!(
            "https://raw.githubusercontent.com/libretro-thumbnails/{}/master/{}/{}.png",
            encode_uri_segment(&repo_slug),
            encode_uri_segment(category),
            encoded_name
        ),
        format!(
            "https://thumbnails.libretro.com/{}/{}/{}.png",
            encode_uri_segment(&sanitized_slug),
            encode_uri_segment(category),
            encoded_name
        ),
    ]
}

pub fn build_libretro_boxart_url(media_slug: &str, game_name: &str) -> String {
    build_libretro_asset_urls(media_slug, "Named_Boxarts", game_name)
        .into_iter()
        .next()
        .unwrap_or_default()
}

pub fn boxart_cache_path(media_dir: &Path, media_slug: &str, game_name: &str) -> PathBuf {
    let folder = sanitize_libretro_title(media_slug);
    let mut hasher = Sha256::new();
    hasher.update(game_name.as_bytes());
    let digest = hex::encode(hasher.finalize());
    let short_hash = &digest[..16];
    media_dir.join(folder).join(format!("{short_hash}.png"))
}

pub fn is_valid_image_bytes(bytes: &[u8]) -> bool {
    if bytes.len() <= 64 {
        return false;
    }
    let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let is_jpg = bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
    is_png || is_jpg
}

pub async fn fetch_single_boxart_async(
    client: &reqwest::Client,
    media_dir: &Path,
    media_slug: &str,
    game_name: &str,
) -> (&'static str, Option<PathBuf>) {
    let dest = boxart_cache_path(media_dir, media_slug, game_name);
    if dest.is_file() && dest.metadata().map(|m| m.len() > 64).unwrap_or(false) {
        return ("cached", Some(dest));
    }

    let urls = build_libretro_asset_urls(media_slug, "Named_Boxarts", game_name);
    let mut saw_error = false;

    for url in urls {
        let resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(e) => {
                tracing::debug!(url = %url, error = %e, "Boxart fetch failed");
                saw_error = true;
                continue;
            }
        };

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            continue;
        }
        if !resp.status().is_success() {
            tracing::debug!(url = %url, status = %resp.status(), "Boxart non-success status");
            saw_error = true;
            continue;
        }

        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(_) => {
                saw_error = true;
                continue;
            }
        };
        if !is_valid_image_bytes(&bytes) {
            continue;
        }

        if let Some(parent) = dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                return ("pending", None);
            }
        }
        let tmp = dest.with_extension("png.tmp");
        if fs::write(&tmp, &bytes).is_err() {
            return ("pending", None);
        }
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        if fs::rename(&tmp, &dest).is_err() {
            let _ = fs::remove_file(&tmp);
            return ("pending", None);
        }

        return ("cached", Some(dest));
    }

    if saw_error {
        ("pending", None)
    } else {
        ("missing", None)
    }
}

pub async fn fetch_boxart_batch_async<F>(
    client: &reqwest::Client,
    media_dir: &Path,
    items: Vec<(i64, String, String)>,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> (Vec<(i64, &'static str, Option<PathBuf>)>, BoxartFetchResult)
where
    F: Fn(usize, usize, &str) + Send + Sync + 'static,
{
    let total = items.len();
    if total == 0 {
        return (
            Vec::new(),
            BoxartFetchResult {
                fetched: 0,
                already_cached: 0,
                missing: 0,
                failed: 0,
                cancelled: false,
            },
        );
    }

    let sem = Arc::new(Semaphore::new(6));
    let completed = Arc::new(AtomicUsize::new(0));
    let on_progress = Arc::new(on_progress);
    let mut handles = Vec::with_capacity(total);

    for (game_id, media_slug, game_name) in items {
        let client = client.clone();
        let media_dir = media_dir.to_path_buf();
        let sem = Arc::clone(&sem);
        let completed = Arc::clone(&completed);
        let on_progress = Arc::clone(&on_progress);
        let cancel = Arc::clone(&cancel_flag);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            if cancel.load(Ordering::Relaxed) {
                return (game_id, "pending", None, false, true);
            }
            let dest = boxart_cache_path(&media_dir, &media_slug, &game_name);
            let pre_cached =
                dest.is_file() && dest.metadata().map(|m| m.len() > 64).unwrap_or(false);
            let (status, path) = if pre_cached {
                ("cached", Some(dest))
            } else {
                fetch_single_boxart_async(&client, &media_dir, &media_slug, &game_name).await
            };
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            on_progress(done, total, &game_name);
            (game_id, status, path, pre_cached, false)
        }));
    }

    let mut updates = Vec::with_capacity(handles.len());
    let mut stats = BoxartFetchResult {
        fetched: 0,
        already_cached: 0,
        missing: 0,
        failed: 0,
        cancelled: false,
    };

    for handle in handles {
        let Ok((game_id, status, path, pre_cached, was_cancelled)) = handle.await else {
            stats.failed += 1;
            continue;
        };
        if was_cancelled {
            stats.cancelled = true;
            updates.push((game_id, status, path));
            continue;
        }
        match status {
            "cached" if pre_cached => stats.already_cached += 1,
            "cached" => stats.fetched += 1,
            "missing" => stats.missing += 1,
            _ => stats.failed += 1,
        }
        updates.push((game_id, status, path));
    }

    (updates, stats)
}

pub fn compute_media_disk_bytes(media_dir: &Path) -> u64 {
    if !media_dir.exists() {
        return 0;
    }
    walkdir::WalkDir::new(media_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn clear_media_cache_dir(media_dir: &Path, media_slug: Option<&str>) -> AppResult<u64> {
    let target = match media_slug {
        Some(slug) => media_dir.join(sanitize_libretro_title(slug)),
        None => media_dir.to_path_buf(),
    };
    if !target.exists() {
        return Ok(0);
    }
    let freed = compute_media_disk_bytes(&target);
    if media_slug.is_some() {
        fs::remove_dir_all(&target)?;
    } else {
        for entry in fs::read_dir(&target)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(&path)?;
            } else if path.is_file() {
                fs::remove_file(&path)?;
            }
        }
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_libretro_forbidden_characters() {
        assert_eq!(
            sanitize_libretro_title("A&B*C/D:E`F<G>H?I\\J|K\"L"),
            "A_B_C_D_E_F_G_H_I_J_K_L"
        );
        assert_eq!(
            sanitize_libretro_title("Zelda: A Link to the Past (USA)"),
            "Zelda_ A Link to the Past (USA)"
        );
    }

    #[test]
    fn builds_encoded_url_and_deterministic_cache_path() {
        assert_eq!(
            libretro_github_repo_slug("Nintendo - Game Boy Advance"),
            "Nintendo_-_Game_Boy_Advance"
        );
        let urls = build_libretro_asset_urls(
            "Nintendo - Super Nintendo Entertainment System",
            "Named_Boxarts",
            "Legend of Zelda, The: A Link to the Past (USA)",
        );
        assert_eq!(urls.len(), 2);
        assert_eq!(
            urls[0],
            "https://raw.githubusercontent.com/libretro-thumbnails/Nintendo_-_Super_Nintendo_Entertainment_System/master/Named_Boxarts/Legend%20of%20Zelda%2C%20The_%20A%20Link%20to%20the%20Past%20%28USA%29.png"
        );
        assert_eq!(
            urls[1],
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Legend%20of%20Zelda%2C%20The_%20A%20Link%20to%20the%20Past%20%28USA%29.png"
        );
        assert_eq!(
            build_libretro_boxart_url(
                "Nintendo - Super Nintendo Entertainment System",
                "Legend of Zelda, The: A Link to the Past (USA)",
            ),
            urls[0]
        );

        let dir = Path::new("data/media");
        let p1 = boxart_cache_path(dir, "Nintendo - Nintendo 64", "Super Mario 64 (USA)");
        let p2 = boxart_cache_path(dir, "Nintendo - Nintendo 64", "Super Mario 64 (USA)");
        assert_eq!(p1, p2);
        assert!(p1.to_string_lossy().ends_with(".png"));
    }

    #[test]
    fn validates_png_and_jpeg_magic_bytes() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        png.resize(128, 0);
        assert!(is_valid_image_bytes(&png));

        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpg.resize(128, 0);
        assert!(is_valid_image_bytes(&jpg));

        assert!(!is_valid_image_bytes(b"<html>404 Not Found</html>"));
        assert!(!is_valid_image_bytes(&[0x89, b'P', b'N', b'G']));
    }
}
