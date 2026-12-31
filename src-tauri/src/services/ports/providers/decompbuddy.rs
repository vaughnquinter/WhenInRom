use crate::error::AppResult;
use crate::services::ports::{
    norm_https_url, norm_opt_lower, norm_opt_str, normalize_platform_to_catalog_ids,
    normalize_port_title_key, NativePortProvider, ProviderPortEntry,
};
use std::path::{Path, PathBuf};

pub struct DecompBuddyProvider;

fn supports_pc_or_web(item: &serde_json::Value) -> bool {
    let Some(platforms) = item.get("platforms").and_then(|v| v.as_array()) else {
        return true;
    };
    if platforms.is_empty() {
        return true;
    }
    platforms.iter().any(|p| {
        p.as_str().is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "windows" | "linux" | "macos" | "mac" | "pc" | "web" | "browser"
            )
        })
    })
}

fn infer_kind(item: &serde_json::Value, title: &str, repo: Option<&str>) -> String {
    if let Some(k) = norm_opt_lower(item.get("kind")) {
        return k;
    }
    let notes = item
        .get("notes")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let repo_lower = repo.unwrap_or("").to_ascii_lowercase();
    let title_lower = title.to_ascii_lowercase();
    if notes.contains("recomp") || repo_lower.contains("recomp") || title_lower.contains("recomp") {
        "recomp".to_string()
    } else if notes.contains("decomp")
        || repo_lower.contains("decomp")
        || title_lower.contains("decomp")
    {
        "decomp".to_string()
    } else {
        "source_port".to_string()
    }
}

impl NativePortProvider for DecompBuddyProvider {
    fn provider_id(&self) -> &'static str {
        "decompbuddy"
    }

    fn display_name(&self) -> &'static str {
        "DecompBuddy Catalog"
    }

    fn autodetect_local_path(&self) -> Option<PathBuf> {
        crate::services::platform::user_data_dirs()
            .into_iter()
            .flat_map(|dir| [dir.join("DecompBuddy"), dir.join("decomp-buddy")])
            .find(|p| p.is_dir())
    }

    fn parse_local_install(&self, local_path: &Path) -> Vec<ProviderPortEntry> {
        let mut entries = Vec::new();
        for fname in ["finds.json", "plans.json", "sources.json"] {
            let candidate = local_path.join(fname);
            if let Ok(text) = std::fs::read_to_string(&candidate) {
                if let Ok(mut parsed) = self.parse_remote_catalog(&text) {
                    for e in &mut parsed {
                        e.installed_via = Some(self.provider_id().to_string());
                        e.local_launch_path = Some(local_path.display().to_string());
                    }
                    entries.extend(parsed);
                }
            }
        }
        entries
    }

    fn parse_remote_catalog(&self, json: &str) -> AppResult<Vec<ProviderPortEntry>> {
        let root: serde_json::Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };
        let list = if let Some(arr) = root.as_array() {
            arr.as_slice()
        } else if let Some(arr) = root
            .get("games")
            .or_else(|| root.get("plans"))
            .or_else(|| root.get("sources"))
            .or_else(|| root.get("projects"))
            .and_then(|v| v.as_array())
        {
            arr.as_slice()
        } else {
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        for item in list {
            if !supports_pc_or_web(item) {
                continue;
            }
            let Some(title) = norm_opt_str(
                item.get("title")
                    .or_else(|| item.get("game"))
                    .or_else(|| item.get("name")),
            ) else {
                continue;
            };
            let Some(console_raw) = norm_opt_str(
                item.get("console")
                    .or_else(|| item.get("system"))
                    .or_else(|| item.get("platform")),
            ) else {
                continue;
            };
            let catalog_ids = normalize_platform_to_catalog_ids(&console_raw);
            if catalog_ids.is_empty() {
                continue;
            }

            let title_key = normalize_port_title_key(&title);
            if title_key.is_empty() {
                continue;
            }

            let repo_raw = norm_opt_str(item.get("repo"));
            let project_name = if !title.contains('(') {
                if let Some(repo_name) = repo_raw
                    .as_deref()
                    .and_then(|r| r.rsplit('/').next())
                    .filter(|s| !s.is_empty())
                {
                    format!("{title} ({repo_name})")
                } else {
                    title.clone()
                }
            } else {
                title.clone()
            };
            let homepage_url = repo_raw
                .as_deref()
                .and_then(|r| {
                    if r.starts_with("https://") {
                        Some(r.to_string())
                    } else if !r.starts_with("http") && r.contains('/') {
                        Some(format!("https://github.com/{r}"))
                    } else {
                        None
                    }
                })
                .or_else(|| norm_https_url(item.get("url")))
                .or_else(|| norm_https_url(item.get("website")));

            let kind = infer_kind(item, &title, repo_raw.as_deref());

            for cat_id in catalog_ids {
                out.push(ProviderPortEntry {
                    project_name: project_name.clone(),
                    kind: kind.clone(),
                    system_catalog_id: cat_id.to_string(),
                    normalized_title_key: title_key.clone(),
                    homepage_url: homepage_url.clone(),
                    provider: self.provider_id().to_string(),
                    installed_via: None,
                    local_launch_path: None,
                    hashes: Vec::new(),
                });
            }
        }
        Ok(out)
    }

    fn default_catalog_url(&self) -> Option<&'static str> {
        Some("https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/finds.json")
    }
}
