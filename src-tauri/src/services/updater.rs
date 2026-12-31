use crate::error::{AppError, AppResult};
use crate::portable::now_epoch_string;
use serde::{Deserialize, Serialize};

const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/vaughnquinter/WhenInRom/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: Option<String>,
    pub release_notes: Option<String>,
    pub is_portable: bool,
    pub checked_at: String,
}

fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = cleaned.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_semver(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_github_release_json(
    body: &str,
    current_version: &str,
    is_portable: bool,
) -> AppResult<UpdateCheckResult> {
    let val: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| AppError::ExternalTool(format!("Invalid GitHub release JSON: {e}")))?;
    let latest_version = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(current_version)
        .trim_start_matches(['v', 'V'])
        .to_string();
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let release_notes = val
        .get("body")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(600).collect());

    Ok(UpdateCheckResult {
        current_version: current_version.to_string(),
        update_available: is_newer_semver(current_version, &latest_version),
        latest_version,
        release_url,
        release_notes,
        is_portable,
        checked_at: now_epoch_string(),
    })
}

pub async fn check_github_updates_async(
    client: &reqwest::Client,
    current_version: &str,
    is_portable: bool,
) -> AppResult<UpdateCheckResult> {
    let resp = client
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Failed to check for updates: {e}")))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            update_available: false,
            release_url: Some("https://github.com/vaughnquinter/WhenInRom/releases".to_string()),
            release_notes: Some("No published releases found yet.".to_string()),
            is_portable,
            checked_at: now_epoch_string(),
        });
    }
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "HTTP {} checking GitHub releases",
            resp.status()
        )));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Failed to read release response: {e}")))?;
    parse_github_release_json(&body, current_version, is_portable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_semver("1.0.0", "1.0.1"));
        assert!(is_newer_semver("1.0.0", "v1.2.0"));
        assert!(!is_newer_semver("1.0.0", "1.0.0"));
        assert!(!is_newer_semver("1.2.0", "1.1.9"));
        assert!(is_newer_semver("0.9.5", "1.0.0-beta.1"));
    }

    #[test]
    fn parses_github_release_json() {
        let json = r#"{
            "tag_name": "v1.1.0",
            "html_url": "https://github.com/vaughnquinter/WhenInRom/releases/tag/v1.1.0",
            "body": "Bug fixes and improvements."
        }"#;
        let res = parse_github_release_json(json, "1.0.0", true).unwrap();
        assert!(res.update_available);
        assert_eq!(res.latest_version, "1.1.0");
        assert!(res.is_portable);
    }
}
