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
    #[serde(default)]
    pub dolphin_tool_path: String,
    pub ra_username: String,
    pub ra_api_key: String,
    #[serde(default)]
    pub screenscraper_username: String,
    #[serde(default)]
    pub screenscraper_password: String,
    #[serde(default)]
    pub screenscraper_dev_id: String,
    #[serde(default)]
    pub screenscraper_dev_password: String,
    #[serde(default)]
    pub igdb_client_id: String,
    #[serde(default)]
    pub igdb_client_secret: String,
    pub main_rom_folder: String,
    #[serde(default = "default_library_mode")]
    pub library_mode: String,
    #[serde(default)]
    pub hide_empty_consoles: bool,
    #[serde(default)]
    pub one_g1r_enabled: bool,
    #[serde(default = "default_one_g1r_regions")]
    pub one_g1r_region_order: String,
    #[serde(default)]
    pub one_g1r_filter_imports: bool,
    #[serde(default)]
    pub inbox_folder: String,
    #[serde(default = "default_inbox_mode")]
    pub inbox_mode: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_dat_update_frequency")]
    pub dat_update_frequency: String,
    #[serde(default)]
    pub auto_fetch_boxart: bool,
    #[serde(default)]
    pub auto_check_app_updates: bool,
}

fn default_library_mode() -> String {
    "managed".to_string()
}

fn default_one_g1r_regions() -> String {
    "USA,World,Europe,Japan,Other".to_string()
}

fn default_inbox_mode() -> String {
    "off".to_string()
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_density() -> String {
    "comfortable".to_string()
}

fn default_dat_update_frequency() -> String {
    "manual".to_string()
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
