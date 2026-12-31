use crate::error::{AppError, AppResult};
use crate::portable::format_stored_dat_path;
use crate::services::catalog::CatalogEntry;
use futures_util::StreamExt;
use reqwest::header::{ETAG, IF_NONE_MATCH};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

#[derive(Debug, Clone)]
pub enum DownloadOutcome {
    NotModified,
    Updated { path: PathBuf, etag: Option<String> },
}

#[derive(Debug, Clone)]
pub struct DatBatchTarget {
    pub system_id: i64,
    pub entry: &'static CatalogEntry,
    pub previous_etag: Option<String>,
}

#[derive(Debug)]
pub struct DatBatchItemResult {
    pub system_id: i64,
    pub entry: &'static CatalogEntry,
    pub result: AppResult<DownloadOutcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedDatSystem {
    pub system_id: i64,
    pub system_name: String,
    pub catalog_id: String,
    pub remote_etag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatUpdateCheckResult {
    pub checked_count: usize,
    pub up_to_date_count: usize,
    pub skipped_count: usize,
    pub outdated_systems: Vec<OutdatedDatSystem>,
    pub checked_at: String,
}

pub fn build_http_client() -> AppResult<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .gzip(true)
        .user_agent("WhenInRom/1.0.0")
        .build()
        .map_err(|e| AppError::ExternalTool(format!("Failed to initialize HTTP client: {e}")))
}

pub fn normalize_etag(raw: &str) -> String {
    raw.trim().trim_start_matches("W/").trim().to_string()
}

pub fn etag_differs(previous: Option<&str>, remote: Option<&str>) -> bool {
    match (previous, remote) {
        (Some(p), Some(r)) => {
            let pn = normalize_etag(p);
            let rn = normalize_etag(r);
            !pn.is_empty() && !rn.is_empty() && pn != rn
        }
        (None, Some(r)) => !normalize_etag(r).is_empty(),
        _ => false,
    }
}

pub async fn download_dats_batch_async<F>(
    client: &Client,
    dats_dir: &Path,
    targets: Vec<DatBatchTarget>,
    force_refresh: bool,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> Vec<DatBatchItemResult>
where
    F: Fn(usize, usize, &str, &str) + Send + Sync + 'static,
{
    let total = targets.len();
    if total == 0 {
        return Vec::new();
    }
    let sem = Arc::new(Semaphore::new(4));
    let completed = Arc::new(AtomicUsize::new(0));
    let on_progress = Arc::new(on_progress);
    let mut handles = Vec::with_capacity(total);

    for target in targets {
        let client = client.clone();
        let dats_dir = dats_dir.to_path_buf();
        let sem = Arc::clone(&sem);
        let completed = Arc::clone(&completed);
        let on_progress = Arc::clone(&on_progress);
        let cancel = Arc::clone(&cancel_flag);
        let entry = target.entry;
        let system_id = target.system_id;
        let previous_etag = target.previous_etag;

        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            if cancel.load(Ordering::Relaxed) {
                return DatBatchItemResult {
                    system_id,
                    entry,
                    result: Err(AppError::Cancelled("DAT download cancelled.".to_string())),
                };
            }
            let res = download_dat_async(
                &client,
                &dats_dir,
                entry,
                force_refresh,
                previous_etag.as_deref(),
                &cancel,
                |_, _| {},
            )
            .await;
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            on_progress(done, total, entry.system_name, entry.file_name);
            DatBatchItemResult {
                system_id,
                entry,
                result: res,
            }
        }));
    }

    let mut out = Vec::with_capacity(total);
    for handle in handles {
        match handle.await {
            Ok(item) => out.push(item),
            Err(e) => tracing::warn!(error = %e, "DAT batch task panicked or aborted"),
        }
    }
    out
}

pub async fn check_dat_updates_async(
    client: &Client,
    targets: Vec<DatBatchTarget>,
    cancel_flag: &AtomicBool,
) -> DatUpdateCheckResult {
    let checked_at = crate::portable::now_epoch_string();
    if targets.is_empty() {
        return DatUpdateCheckResult {
            checked_count: 0,
            up_to_date_count: 0,
            skipped_count: 0,
            outdated_systems: Vec::new(),
            checked_at,
        };
    }

    let sem = Arc::new(Semaphore::new(4));
    let mut handles = Vec::with_capacity(targets.len());

    for target in targets {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        let client = client.clone();
        let sem = Arc::clone(&sem);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            let mut req = client.head(target.entry.dat_url);
            if let Some(ref etag) = target.previous_etag {
                if !etag.trim().is_empty() {
                    req = req.header(IF_NONE_MATCH, etag.as_str());
                }
            }
            let resp_opt = match req.send().await {
                Ok(r) if r.status() == reqwest::StatusCode::METHOD_NOT_ALLOWED => {
                    let mut get_req = client.get(target.entry.dat_url);
                    if let Some(ref etag) = target.previous_etag {
                        if !etag.trim().is_empty() {
                            get_req = get_req.header(IF_NONE_MATCH, etag.as_str());
                        }
                    }
                    get_req.send().await.ok()
                }
                Ok(r) => Some(r),
                Err(_) => None,
            };

            let Some(resp) = resp_opt else {
                return (target, None, false, true);
            };
            if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
                let prev = target.previous_etag.clone();
                return (target, prev, false, false);
            }
            if !resp.status().is_success() {
                return (target, None, false, true);
            }
            let remote_etag = resp
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let outdated = etag_differs(target.previous_etag.as_deref(), remote_etag.as_deref());
            (target, remote_etag, outdated, false)
        }));
    }

    let mut checked_count = 0usize;
    let mut up_to_date_count = 0usize;
    let mut skipped_count = 0usize;
    let mut outdated_systems = Vec::new();

    for handle in handles {
        let Ok((target, remote_etag, is_outdated, skipped)) = handle.await else {
            skipped_count += 1;
            continue;
        };
        if skipped {
            skipped_count += 1;
            continue;
        }
        checked_count += 1;
        if is_outdated {
            outdated_systems.push(OutdatedDatSystem {
                system_id: target.system_id,
                system_name: target.entry.system_name.to_string(),
                catalog_id: target.entry.id.to_string(),
                remote_etag,
            });
        } else {
            up_to_date_count += 1;
        }
    }

    DatUpdateCheckResult {
        checked_count,
        up_to_date_count,
        skipped_count,
        outdated_systems,
        checked_at,
    }
}

pub async fn download_dat_async<F>(
    client: &Client,
    dats_dir: &Path,
    entry: &CatalogEntry,
    force_refresh: bool,
    previous_etag: Option<&str>,
    cancel_flag: &AtomicBool,
    on_bytes: F,
) -> AppResult<DownloadOutcome>
where
    F: Fn(u64, u64) + Send + Sync,
{
    tokio::fs::create_dir_all(dats_dir).await?;
    let dest = dats_dir.join(entry.file_name);
    if !force_refresh && dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(DownloadOutcome::Updated {
            path: dest,
            etag: previous_etag.map(str::to_string),
        });
    }

    let mut urls: Vec<&str> = vec![entry.dat_url];
    if let Some(fallback) = entry.fallback_url {
        if fallback != entry.dat_url {
            urls.push(fallback);
        }
    }

    let mut last_err = None;
    for url in urls {
        for attempt in 0..3u32 {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled("DAT download cancelled.".to_string()));
            }
            match try_fetch_once(client, &dest, url, previous_etag, cancel_flag, &on_bytes).await {
                Ok(outcome) => return Ok(outcome),
                Err(AppError::Cancelled(msg)) => return Err(AppError::Cancelled(msg)),
                Err(err) => {
                    last_err = Some(err);
                    if attempt < 2 {
                        let backoff_ms = 400u64 * (1u64 << attempt);
                        tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    }
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        AppError::ExternalTool(format!("Failed to download {}", entry.file_name))
    }))
}

async fn try_fetch_once<F>(
    client: &Client,
    dest: &Path,
    url: &str,
    previous_etag: Option<&str>,
    cancel_flag: &AtomicBool,
    on_bytes: &F,
) -> AppResult<DownloadOutcome>
where
    F: Fn(u64, u64) + Send + Sync,
{
    let mut req = client.get(url);
    if let Some(etag) = previous_etag.filter(|s| !s.trim().is_empty()) {
        req = req.header(IF_NONE_MATCH, etag);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("HTTP error for {url}: {e}")))?;

    if resp.status() == reqwest::StatusCode::NOT_MODIFIED && dest.exists() {
        return Ok(DownloadOutcome::NotModified);
    }
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "HTTP {} downloading {url}",
            resp.status()
        )));
    }

    let etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let total_bytes = resp.content_length().unwrap_or(0);

    let mut bytes_vec = Vec::new();
    let mut stream = resp.bytes_stream();
    let mut downloaded = 0u64;
    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled("DAT download cancelled.".to_string()));
        }
        let chunk = chunk_res
            .map_err(|e| AppError::ExternalTool(format!("Stream error for {url}: {e}")))?;
        downloaded += chunk.len() as u64;
        bytes_vec.extend_from_slice(&chunk);
        on_bytes(downloaded, total_bytes);
    }

    let final_bytes = extract_dat_from_zip_if_needed(bytes_vec)?;
    let tmp_dest = dest.with_extension("dat.part");
    std::fs::write(&tmp_dest, &final_bytes)?;
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&tmp_dest, dest)?;

    Ok(DownloadOutcome::Updated {
        path: dest.to_path_buf(),
        etag,
    })
}

pub fn extract_dat_from_zip_if_needed(bytes: Vec<u8>) -> AppResult<Vec<u8>> {
    if bytes.len() < 4 || &bytes[0..4] != b"PK\x03\x04" {
        return Ok(bytes);
    }
    let cursor = std::io::Cursor::new(&bytes);
    let mut archive = zip::ZipArchive::new(cursor)?;
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let lower = entry.name().to_ascii_lowercase();
        if lower.ends_with(".dat") || lower.ends_with(".xml") {
            let mut out = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut out)?;
            return Ok(out);
        }
    }
    Err(AppError::DatParse(
        "Downloaded ZIP archive contained no .dat or .xml file.".to_string(),
    ))
}

pub fn ensure_dat_downloaded(
    dats_dir: &Path,
    entry: &CatalogEntry,
    force_refresh: bool,
) -> AppResult<PathBuf> {
    let dest = dats_dir.join(entry.file_name);
    if !force_refresh && dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(dest);
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::Internal(format!("Tokio runtime error: {e}")))?;
    let client = build_http_client()?;
    let cancel = AtomicBool::new(false);
    match rt.block_on(download_dat_async(
        &client,
        dats_dir,
        entry,
        force_refresh,
        None,
        &cancel,
        |_, _| {},
    ))? {
        DownloadOutcome::Updated { path, .. } => Ok(path),
        DownloadOutcome::NotModified => Ok(dest),
    }
}

/// Copies a manually imported local DAT/XML file into `dats_dir` and returns
/// the portable `"dats/<filename>"` path reference for SQLite storage.
pub fn store_local_dat_copy(dats_dir: &Path, src_path: &Path) -> AppResult<String> {
    std::fs::create_dir_all(dats_dir)?;
    if src_path.starts_with(dats_dir) {
        return Ok(format_stored_dat_path(dats_dir, src_path));
    }
    let Some(file_name) = src_path.file_name() else {
        return Ok(src_path.display().to_string());
    };
    let dest = dats_dir.join(file_name);
    if src_path != dest {
        std::fs::copy(src_path, &dest)?;
    }
    Ok(format_stored_dat_path(dats_dir, &dest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extracts_dat_from_zip_payload_and_passes_through_plain_dat() {
        let plain = b"<datafile></datafile>".to_vec();
        assert_eq!(extract_dat_from_zip_if_needed(plain.clone()).unwrap(), plain);

        let mut buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            zw.start_file("Sony - PSX.dat", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"<datafile><header/></datafile>").unwrap();
            zw.finish().unwrap();
        }
        let extracted = extract_dat_from_zip_if_needed(buf).unwrap();
        assert_eq!(extracted, b"<datafile><header/></datafile>");
    }

    #[test]
    fn compares_weak_and_strong_etags_cleanly() {
        assert!(!etag_differs(Some("\"abc\""), Some("W/\"abc\"")));
        assert!(etag_differs(Some("\"abc\""), Some("\"def\"")));
        assert!(etag_differs(None, Some("\"new\"")));
        assert!(!etag_differs(Some("\"abc\""), None));
    }
}
