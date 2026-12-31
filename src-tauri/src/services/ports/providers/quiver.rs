use crate::error::AppResult;
use crate::services::ports::{
    norm_opt_lower, norm_opt_str, normalize_platform_to_catalog_ids, normalize_port_title_key,
    NativePortProvider, ProviderPortEntry,
};
use std::path::{Path, PathBuf};

pub struct QuiverProvider;

impl NativePortProvider for QuiverProvider {
    fn provider_id(&self) -> &'static str {
        "quiver"
    }

    fn display_name(&self) -> &'static str {
        "Quiver"
    }

    fn autodetect_local_path(&self) -> Option<PathBuf> {
        crate::services::platform::user_data_dirs()
            .into_iter()
            .flat_map(|dir| [dir.join("Quiver"), dir.join("quiver-launcher")])
            .find(|p| p.is_dir())
    }

    fn parse_local_install(&self, local_path: &Path) -> Vec<ProviderPortEntry> {
        let mut entries = Vec::new();
        for fname in ["catalog.json", "library.json", "games.json"] {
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
            .get("apps")
            .or_else(|| root.get("games"))
            .or_else(|| root.get("catalog"))
            .and_then(|v| v.as_array())
        {
            arr.as_slice()
        } else {
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        for item in list {
            let Some(name) = norm_opt_str(item.get("name").or_else(|| item.get("title"))) else {
                continue;
            };
            let title = norm_opt_str(item.get("title")).unwrap_or_else(|| name.clone());
            let title_key = normalize_port_title_key(&title);
            if title_key.is_empty() {
                continue;
            }
            let Some(system_raw) = norm_opt_str(item.get("system").or_else(|| item.get("platform")))
            else {
                continue;
            };
            let catalog_ids = normalize_platform_to_catalog_ids(&system_raw);
            if catalog_ids.is_empty() {
                continue;
            }
            let homepage = norm_opt_str(item.get("url").or_else(|| item.get("repo")));
            let kind =
                norm_opt_lower(item.get("kind")).unwrap_or_else(|| "source_port".to_string());
            for cat_id in catalog_ids {
                out.push(ProviderPortEntry {
                    project_name: name.clone(),
                    kind: kind.clone(),
                    system_catalog_id: cat_id.to_string(),
                    normalized_title_key: title_key.clone(),
                    homepage_url: homepage.clone(),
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
        None
    }
}
