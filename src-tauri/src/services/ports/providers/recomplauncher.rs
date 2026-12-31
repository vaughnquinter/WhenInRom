use crate::error::AppResult;
use crate::services::ports::{
    norm_opt_lower, norm_opt_str, normalize_platform_to_catalog_ids, normalize_port_title_key,
    NativePortProvider, PortHashRequirement, ProviderPortEntry,
};
use std::path::{Path, PathBuf};

pub struct RecompLauncherProvider;

impl NativePortProvider for RecompLauncherProvider {
    fn provider_id(&self) -> &'static str {
        "recomplauncher"
    }

    fn display_name(&self) -> &'static str {
        "RecompLauncher"
    }

    fn autodetect_local_path(&self) -> Option<PathBuf> {
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut candidates: Vec<PathBuf> = crate::services::platform::user_data_dirs()
            .into_iter()
            .flat_map(|dir| [dir.join("RecompLauncher"), dir.join("recomplauncher")])
            .collect();
        #[cfg(target_os = "linux")]
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(
                PathBuf::from(home).join(".var/app/io.github.elripalda.RecompLauncher/data"),
            );
        }
        candidates.into_iter().find(|p| p.is_dir())
    }

    fn parse_local_install(&self, local_path: &Path) -> Vec<ProviderPortEntry> {
        let manifest = if local_path.is_file() {
            local_path.to_path_buf()
        } else {
            local_path.join("recomplauncher.json")
        };
        if let Ok(text) = std::fs::read_to_string(&manifest) {
            if let Ok(mut entries) = self.parse_remote_catalog(&text) {
                for entry in &mut entries {
                    entry.installed_via = Some(self.provider_id().to_string());
                    entry.local_launch_path = Some(local_path.display().to_string());
                }
                return entries;
            }
        }
        Vec::new()
    }

    fn parse_remote_catalog(&self, json: &str) -> AppResult<Vec<ProviderPortEntry>> {
        let root: serde_json::Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };
        let list = if let Some(arr) = root.as_array() {
            arr.as_slice()
        } else if let Some(arr) = root.get("projects").and_then(|v| v.as_array()) {
            arr.as_slice()
        } else if let Some(arr) = root.get("games").and_then(|v| v.as_array()) {
            arr.as_slice()
        } else {
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        for item in list {
            let Some(name) = norm_opt_str(item.get("name").or_else(|| item.get("projectName")))
            else {
                continue;
            };
            let title = norm_opt_str(item.get("title")).unwrap_or_else(|| name.clone());
            let title_key = normalize_port_title_key(&title);
            if title_key.is_empty() {
                continue;
            }

            let homepage = norm_opt_str(
                item.get("url")
                    .or_else(|| item.get("homepageUrl"))
                    .or_else(|| item.get("repo")),
            );
            let kind = norm_opt_lower(item.get("kind")).unwrap_or_else(|| "recomp".to_string());

            let mut has_n64_id = false;
            let mut hashes = Vec::new();
            if let Some(check) = item.get("check") {
                let sha1 = norm_opt_lower(check.get("sha1"));
                let md5 = norm_opt_lower(check.get("md5"));
                let crc = norm_opt_lower(check.get("crc"));
                let n64_id = norm_opt_str(check.get("n64_id").or_else(|| check.get("n64Id")));
                has_n64_id = n64_id.is_some();
                let mut disc_serial =
                    norm_opt_str(check.get("serial").or_else(|| check.get("disc_serial")));
                if disc_serial.is_none() {
                    if let Some(ids) = check.get("ids").and_then(|v| v.as_array()) {
                        disc_serial = ids.first().and_then(|v| v.as_str()).map(str::to_string);
                    }
                }
                if sha1.is_some()
                    || md5.is_some()
                    || crc.is_some()
                    || n64_id.is_some()
                    || disc_serial.is_some()
                {
                    hashes.push(PortHashRequirement {
                        sha1,
                        md5,
                        crc,
                        n64_id,
                        disc_serial,
                        requirement_label: norm_opt_str(check.get("label")),
                    });
                }
            }

            let system_raw = norm_opt_str(
                item.get("system")
                    .or_else(|| item.get("platform"))
                    .or_else(|| item.get("systemCatalogId")),
            );
            let catalog_ids = match system_raw {
                Some(ref raw) => normalize_platform_to_catalog_ids(raw),
                None if has_n64_id => vec!["n64"],
                None => Vec::new(),
            };
            if catalog_ids.is_empty() {
                continue;
            }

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
                    hashes: hashes.clone(),
                });
            }
        }
        Ok(out)
    }

    fn default_catalog_url(&self) -> Option<&'static str> {
        None
    }
}
