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
    pub catalog_id: Option<String>,
    pub dat_last_checked: Option<String>,
    pub media_slug: Option<String>,
    pub ra_console_id: Option<i64>,
    pub total_roms: i64,
    pub have_count: i64,
    pub partial_count: i64,
    pub missing_count: i64,
    pub bad_hash_count: i64,
    pub extra_count: i64,
    pub total_size: i64,
    pub matched_size: i64,
    pub folder_has_files: bool,
    pub subcategories: Vec<SystemSubcategory>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntryView {
    pub id: String,
    pub system_name: String,
    pub category: String,
    pub tier: String,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingInfo {
    pub portable_roms_path: String,
    pub is_portable_mode: bool,
    pub seven_zip_found: bool,
    pub chdman_found: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderPreviewMatch {
    pub folder_name: String,
    pub folder_path: String,
    pub catalog_id: Option<String>,
    pub system_name: Option<String>,
    pub has_files: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderDiscoveryPreview {
    pub main_folder: String,
    pub matched: Vec<FolderPreviewMatch>,
    pub unmatched: Vec<FolderPreviewMatch>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderMappingInput {
    pub catalog_id: String,
    pub folder_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingSetupRequest {
    pub mode: String,
    #[serde(alias = "sourceFolder")]
    pub library_folder: Option<String>,
    pub folder_mappings: Vec<FolderMappingInput>,
    pub one_g1r_enabled: bool,
    pub one_g1r_region_order: String,
    #[serde(default)]
    pub one_g1r_filter_imports: bool,
}
