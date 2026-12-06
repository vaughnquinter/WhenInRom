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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntryView {
    pub id: String,
    pub system_name: String,
    pub category: String,
    pub already_imported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverResult {
    pub main_folder: String,
    pub matched_count: usize,
    pub downloaded_count: usize,
    pub unmatched_folders: Vec<String>,
}
