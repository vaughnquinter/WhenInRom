use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub system_id: i64,
    pub system_name: String,
    pub phase: String,
    pub current: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub seven_zip_path: String,
    pub chdman_path: String,
    pub ra_username: String,
    pub ra_api_key: String,
    pub main_rom_folder: String,
    #[serde(default)]
    pub hide_empty_consoles: bool,
    #[serde(default)]
    pub one_g1r_enabled: bool,
    #[serde(default = "default_one_g1r_regions")]
    pub one_g1r_region_order: String,
    #[serde(default)]
    pub one_g1r_filter_imports: bool,
}

fn default_one_g1r_regions() -> String {
    "USA,World,Europe,Japan,Other".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: i64,
    pub timestamp: String,
    pub kind: String,
    pub summary: String,
    pub details: String,
}
