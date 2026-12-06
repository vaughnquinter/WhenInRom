use serde::{Deserialize, Serialize};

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
