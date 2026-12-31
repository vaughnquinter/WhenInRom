use crate::error::AppResult;
use crate::services::ports::{
    norm_opt_lower, norm_opt_str, normalize_port_title_key, NativePortProvider,
    PortHashRequirement, ProviderPortEntry,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub struct FallbackCatalogProvider;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFallbackPort {
    project_name: String,
    kind: String,
    system_catalog_id: String,
    title: String,
    homepage_url: Option<String>,
    #[serde(default)]
    hashes: Vec<PortHashRequirement>,
}

const EMBEDDED_FALLBACK_JSON: &str = include_str!("fallback_ports.json");

impl NativePortProvider for FallbackCatalogProvider {
    fn provider_id(&self) -> &'static str {
        "fallback_catalog"
    }

    fn display_name(&self) -> &'static str {
        "Built-in Verified Catalog"
    }

    fn autodetect_local_path(&self) -> Option<PathBuf> {
        None
    }

    fn parse_local_install(&self, _local_path: &Path) -> Vec<ProviderPortEntry> {
        self.parse_remote_catalog(EMBEDDED_FALLBACK_JSON)
            .unwrap_or_default()
    }

    fn parse_remote_catalog(&self, json: &str) -> AppResult<Vec<ProviderPortEntry>> {
        let raw: Vec<RawFallbackPort> = serde_json::from_str(json)
            .map_err(|e| crate::error::AppError::Internal(format!("Invalid fallback port JSON: {e}")))?;
        Ok(raw
            .into_iter()
            .map(|r| ProviderPortEntry {
                project_name: r.project_name,
                kind: r.kind,
                system_catalog_id: r.system_catalog_id,
                normalized_title_key: normalize_port_title_key(&r.title),
                homepage_url: r.homepage_url,
                provider: self.provider_id().to_string(),
                installed_via: None,
                local_launch_path: None,
                hashes: r.hashes,
            })
            .collect())
    }

    fn default_catalog_url(&self) -> Option<&'static str> {
        None
    }
}

#[allow(dead_code)]
pub fn _keep_helpers_used() {
    let _ = (norm_opt_lower(None), norm_opt_str(None));
}
