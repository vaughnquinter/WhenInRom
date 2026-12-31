use serde::{Deserialize, Serialize};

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
pub struct IngestOptions {
    pub transfer_mode: String, // "move" | "copy"
    pub extract_archives: bool,
    pub rename_to_canonical: bool,
    pub verified_only: bool,
    pub conflict_policy: String, // "skip" | "overwrite" | "keep_both"
    pub include_sidecars: bool,
    pub apply_1g1r_filter: bool,
}

impl Default for IngestOptions {
    fn default() -> Self {
        Self {
            transfer_mode: "move".to_string(),
            extract_archives: false,
            rename_to_canonical: false,
            verified_only: false,
            conflict_policy: "skip".to_string(),
            include_sidecars: true,
            apply_1g1r_filter: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestPreviewItem {
    pub id: usize,
    pub file_name: String,
    pub source_path: String,
    pub archive_kind: String, // "none" | "single_zip" | "multi_zip" | "nested_zip" | "single_7z" | "other_archive"
    pub archive_member_name: Option<String>,
    pub is_sidecar: bool,
    pub paired_parent_id: Option<usize>,
    pub file_size: i64,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub rom_id: Option<i64>,
    pub system_id: Option<i64>,
    pub system_name: Option<String>,
    pub game_name: Option<String>,
    pub canonical_rom_name: Option<String>,
    pub target_folder: Option<String>,
    pub match_status: String, // "have" | "bad_hash" | "unmatched" | "sidecar"
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
    pub already_in_target_folder: bool,
    pub will_create_target_folder: bool,
    pub filtered_by_1g1r: bool,
    pub existing_conflict: bool,
    pub existing_canonical_conflict: bool,
    pub existing_unzipped_conflict: bool,
    pub existing_unzipped_canonical_conflict: bool,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestPreview {
    pub plan_id: String,
    pub total_files: usize,
    pub default_apply_1g1r: bool,
    pub items: Vec<IngestPreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestApplyRequest {
    pub plan_id: String,
    pub options: IngestOptions,
    pub selected_item_ids: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestResult {
    pub total_files: usize,
    pub moved_count: usize,
    pub skipped_count: usize,
    pub unmatched_count: usize,
    pub error_count: usize,
    pub batch_id: Option<i64>,
    pub items: Vec<IngestResultItem>,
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
    pub batch_id: Option<i64>,
}
