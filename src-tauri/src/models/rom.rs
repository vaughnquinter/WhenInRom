use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RomEntryView {
    pub id: i64,
    pub game_id: i64,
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
    pub matched_md5: Option<String>,
    pub matched_sha1: Option<String>,
    pub verified_format: Option<String>,
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEntryView {
    pub id: i64,
    pub system_id: i64,
    pub system_name: String,
    pub name: String,
    pub description: String,
    pub clone_of: Option<String>,
    pub parent_game_id: Option<i64>,
    pub category: String,
    pub region: String,
    pub languages: String,
    pub revision_score: i32,
    pub disc_number: Option<i32>,
    pub classification: String,
    pub is_1g1r: bool,
    pub status: String, // "have" | "partial" | "missing" | "bad_hash"
    pub total_size: i64,
    pub matched_size: i64,
    pub rom_count: i64,
    pub matched_rom_count: i64,
    pub primary_format: Option<String>,
    pub primary_crc: Option<String>,
    pub primary_matched_path: Option<String>,
    pub ra_game_id: Option<i64>,
    pub ra_achievement_count: Option<i64>,
    pub ra_status: Option<String>,
    pub boxart_status: String,
    pub boxart_path: Option<String>,
    pub pc_port_status: Option<String>,
    pub primary_mismatch_reason: Option<String>,
    pub primary_match_method: Option<String>,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub play_status: Option<String>,
    #[serde(default)]
    pub play_time_secs: i64,
    #[serde(default)]
    pub play_count: i64,
    #[serde(default)]
    pub last_played_at: Option<String>,
    #[serde(default)]
    pub release_year: Option<i64>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub rating: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePageResult {
    pub items: Vec<GameEntryView>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDetailView {
    pub game: GameEntryView,
    pub roms: Vec<RomEntryView>,
    pub clones: Vec<GameEntryView>,
    #[serde(default)]
    pub native_ports: Vec<crate::services::ports::GameNativePortView>,
    #[serde(default)]
    pub metadata: Option<crate::services::metadata::GameMetadataView>,
    #[serde(default)]
    pub collection_ids: Vec<i64>,
    #[serde(default)]
    pub emulator_profiles: Vec<crate::services::launcher::EmulatorProfileView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyGameResult {
    pub status: String, // "verified" | "mismatch" | "container_ok"
    pub summary: String,
    pub updated_db: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedDat {
    pub name: String,
    pub description: String,
    pub version: String,
    pub games: Vec<ParsedGame>,
}

impl ParsedDat {
    pub fn total_roms(&self) -> usize {
        self.games.iter().map(|g| g.roms.len()).sum()
    }

    pub fn iter_roms(&self) -> impl Iterator<Item = &ParsedRomEntry> {
        self.games.iter().flat_map(|g| g.roms.iter())
    }
}

#[derive(Debug, Clone)]
pub struct ParsedGame {
    pub name: String,
    pub description: String,
    pub clone_of: Option<String>,
    pub rom_of: Option<String>,
    pub category: String,
    pub region: String,
    pub languages: String,
    pub revision_score: i32,
    pub disc_number: Option<i32>,
    pub roms: Vec<ParsedRomEntry>,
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
