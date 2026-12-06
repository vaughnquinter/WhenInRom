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
