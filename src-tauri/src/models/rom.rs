use serde::{Deserialize, Serialize};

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
