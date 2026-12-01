use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSubcategory {
    pub key: String,
    pub label: String,
    pub total_roms: i64,
    pub have_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSummary {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub version: String,
    pub dat_path: String,
    pub rom_folder: Option<String>,
    pub last_scanned: Option<String>,
    pub total_roms: i64,
    pub have_count: i64,
    pub missing_count: i64,
    pub bad_hash_count: i64,
    pub extra_count: i64,
    pub folder_has_files: bool,
    pub subcategories: Vec<SystemSubcategory>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RomEntryView {
    pub id: i64,
    pub system_id: i64,
    pub system_name: String,
    pub game_name: String,
    pub rom_name: String,
    pub region: String,
    pub size: Option<i64>,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub serial: Option<String>,
    pub status: String, // "have" | "missing" | "bad_hash"
    pub classification: String,
    pub matched_file_path: Option<String>,
    pub matched_file_size: Option<i64>,
    pub matched_crc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFileView {
    pub id: i64,
    pub system_id: i64,
    pub system_name: String,
    pub file_path: String,
    pub file_name: String,
    pub archive_member: Option<String>,
    pub file_size: i64,
    pub crc: Option<String>,
    pub sha1: Option<String>,
    pub reason: String,
    pub classification: String,
    pub matched_system_name: Option<String>,
    pub matched_game_name: Option<String>,
}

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
}

fn default_one_g1r_regions() -> String {
    "USA,World,Europe,Japan,Other".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeOptions {
    pub create_missing_folders: bool,
    pub rename_folders: bool,
    pub nest_by_manufacturer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestProgress {
    pub phase: String,
    pub current: usize,
    pub total: usize,
    pub current_file: String,
    pub moved_count: usize,
    pub skipped_count: usize,
    pub unmatched_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestResultItem {
    pub file_name: String,
    pub source_path: String,
    pub target_path: Option<String>,
    pub system_name: Option<String>,
    pub game_name: Option<String>,
    pub status: String, // "moved" | "already_placed" | "skipped" | "unmatched" | "error"
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestResult {
    pub total_files: usize,
    pub moved_count: usize,
    pub skipped_count: usize,
    pub unmatched_count: usize,
    pub error_count: usize,
    pub items: Vec<IngestResultItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverResult {
    pub main_folder: String,
    pub matched_count: usize,
    pub downloaded_count: usize,
    pub unmatched_folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOpItem {
    pub id: i64,
    pub source_path: String,
    pub target_path: String,
    pub label: String,
    pub status: String, // "ready" | "skip"
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOpPreview {
    pub action: String,
    pub ready_count: usize,
    pub skip_count: usize,
    pub items: Vec<FileOpItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOpResult {
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedDat {
    pub name: String,
    pub description: String,
    pub version: String,
    pub entries: Vec<ParsedRomEntry>,
}

#[derive(Debug, Clone)]
pub struct ParsedRomEntry {
    pub game_name: String,
    pub rom_name: String,
    pub region: String,
    pub size: Option<i64>,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub serial: Option<String>,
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
