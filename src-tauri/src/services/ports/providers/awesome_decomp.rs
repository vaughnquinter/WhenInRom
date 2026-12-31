use crate::error::AppResult;
use crate::services::ports::{
    norm_https_url, norm_opt_str, normalize_platform_to_catalog_ids, normalize_port_title_key,
    NativePortProvider, ProviderPortEntry,
};
use std::path::{Path, PathBuf};

pub struct AwesomeDecompGamesProvider;

impl NativePortProvider for AwesomeDecompGamesProvider {
    fn provider_id(&self) -> &'static str {
        "awesome_decomp_games"
    }

    fn display_name(&self) -> &'static str {
        "Awesome Decomp Games"
    }

    fn autodetect_local_path(&self) -> Option<PathBuf> {
        None
    }

    fn parse_local_install(&self, _local_path: &Path) -> Vec<ProviderPortEntry> {
        Vec::new()
    }

    fn parse_remote_catalog(&self, json: &str) -> AppResult<Vec<ProviderPortEntry>> {
        let root: serde_json::Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };

        let list = if let Some(arr) = root.as_array() {
            arr.as_slice()
        } else if let Some(arr) = root.get("games").and_then(|v| v.as_array()) {
            arr.as_slice()
        } else {
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        for item in list {
            if item.get("link_ok").and_then(|v| v.as_bool()) == Some(false) {
                continue;
            }

            let kind = match item.get("type").and_then(|v| v.as_str()) {
                Some("static-recomp") => "recomp",
                Some("decompilation") => "decomp",
                Some("source-port") | Some("engine-remake") | Some("browser-port") => "source_port",
                _ => continue,
            };

            let releases = item.get("releases").and_then(|v| v.as_u64()).unwrap_or(0);
            let playability = item
                .get("ratings")
                .and_then(|r| r.get("playability"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let archived = item
                .get("archived")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if archived && releases == 0 {
                continue;
            }
            if releases == 0 && playability < 3 {
                continue;
            }

            let Some(platform_raw) = norm_opt_str(item.get("platform")) else {
                continue;
            };
            let catalog_ids = normalize_platform_to_catalog_ids(&platform_raw);
            if catalog_ids.is_empty() {
                continue;
            }

            let Some(title) = norm_opt_str(item.get("title")) else {
                continue;
            };
            let title_key = normalize_port_title_key(&title);
            if title_key.is_empty() {
                continue;
            }

            let homepage_url =
                norm_https_url(item.get("url")).or_else(|| norm_https_url(item.get("homepage")));

            for cat_id in catalog_ids {
                out.push(ProviderPortEntry {
                    project_name: title.clone(),
                    kind: kind.to_string(),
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
        Some("https://raw.githubusercontent.com/SubmitGame/awesome-decomp-games/main/data/games.json")
    }
}
