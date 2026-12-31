use crate::error::{AppError, AppResult};
use crate::services::scanner::matcher::normalize_title_key;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaConnectionTestResult {
    pub ok: bool,
    pub username: String,
    pub total_points: i64,
    pub total_softcore_points: i64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSyncResult {
    pub systems_synced: usize,
    pub games_matched: usize,
    pub wrong_revision_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RaApiGame {
    #[serde(alias = "ID", alias = "id")]
    pub id: i64,
    #[serde(alias = "Title", alias = "title", default)]
    pub title: String,
    #[serde(alias = "NumAchievements", alias = "numAchievements", default)]
    pub num_achievements: i64,
    #[serde(alias = "Hashes", alias = "hashes", default)]
    pub hashes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RaLocalGameInput {
    pub game_id: i64,
    pub parent_game_id: Option<i64>,
    pub name: String,
    pub md5_candidates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaGameMatchUpdate {
    pub game_id: i64,
    pub ra_game_id: i64,
    pub num_achievements: i64,
    pub status: &'static str, // "supported" | "wrong_revision"
}

pub fn parse_ra_game_list_json(body: &str) -> AppResult<Vec<RaApiGame>> {
    serde_json::from_str::<Vec<RaApiGame>>(body)
        .map_err(|e| AppError::ExternalTool(format!("Failed to parse RetroAchievements response: {e}")))
}

pub fn match_games_against_ra(
    games: &[RaLocalGameInput],
    ra_games: &[RaApiGame],
) -> Vec<RaGameMatchUpdate> {
    let mut hash_map: HashMap<String, (i64, i64)> = HashMap::new();
    let mut title_map: HashMap<String, (i64, i64)> = HashMap::new();

    for ra in ra_games {
        if ra.num_achievements <= 0 {
            continue;
        }
        for hash in &ra.hashes {
            let norm = hash.trim().to_ascii_lowercase();
            if !norm.is_empty() {
                hash_map
                    .entry(norm)
                    .or_insert((ra.id, ra.num_achievements));
            }
        }
        let tkey = normalize_title_key(&ra.title);
        if !tkey.is_empty() {
            let entry = title_map.entry(tkey).or_insert((ra.id, ra.num_achievements));
            if ra.num_achievements > entry.1 {
                *entry = (ra.id, ra.num_achievements);
            }
        }
    }

    let mut matched_by_game: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut matched_by_family: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut updates = Vec::new();

    // Pass 1: exact MD5 hash match (supported)
    for g in games {
        let mut found: Option<(i64, i64)> = None;
        for md5 in &g.md5_candidates {
            let key = md5.trim().to_ascii_lowercase();
            if let Some(&info) = hash_map.get(&key) {
                found = Some(info);
                break;
            }
        }
        if let Some((ra_id, ach)) = found {
            matched_by_game.insert(g.game_id, (ra_id, ach));
            let fam = g.parent_game_id.unwrap_or(g.game_id);
            let entry = matched_by_family.entry(fam).or_insert((ra_id, ach));
            if ach > entry.1 {
                *entry = (ra_id, ach);
            }
            updates.push(RaGameMatchUpdate {
                game_id: g.game_id,
                ra_game_id: ra_id,
                num_achievements: ach,
                status: "supported",
            });
        }
    }

    // Pass 2: wrong revision detection via sibling family or normalized title
    for g in games {
        if matched_by_game.contains_key(&g.game_id) {
            continue;
        }
        let fam = g.parent_game_id.unwrap_or(g.game_id);
        let fallback = matched_by_family
            .get(&fam)
            .copied()
            .or_else(|| title_map.get(&normalize_title_key(&g.name)).copied());
        if let Some((ra_id, ach)) = fallback {
            updates.push(RaGameMatchUpdate {
                game_id: g.game_id,
                ra_game_id: ra_id,
                num_achievements: ach,
                status: "wrong_revision",
            });
        }
    }

    updates
}

pub async fn test_ra_connection_async(
    client: &reqwest::Client,
    username: &str,
    api_key: &str,
) -> AppResult<RaConnectionTestResult> {
    let user = username.trim();
    let key = api_key.trim();
    if user.is_empty() || key.is_empty() {
        return Err(AppError::InvalidInput(
            "Enter both your RetroAchievements username and Web API key.".to_string(),
        ));
    }
    let url = format!(
        "https://retroachievements.org/API/API_GetUserProfile.php?u={}&y={}",
        crate::services::media::encode_uri_segment(user),
        crate::services::media::encode_uri_segment(key)
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("RetroAchievements connection failed: {e}")))?;

    if !resp.status().is_success() {
        return Ok(RaConnectionTestResult {
            ok: false,
            username: user.to_string(),
            total_points: 0,
            total_softcore_points: 0,
            message: format!("HTTP {} from RetroAchievements API.", resp.status()),
        });
    }

    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Invalid RetroAchievements JSON: {e}")))?;
    let total_points = val.get("TotalPoints").and_then(|v| v.as_i64()).unwrap_or(0);
    let softcore = val
        .get("TotalSoftcorePoints")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let resolved_user = val
        .get("User")
        .and_then(|v| v.as_str())
        .unwrap_or(user)
        .to_string();

    Ok(RaConnectionTestResult {
        ok: true,
        username: resolved_user.clone(),
        total_points,
        total_softcore_points: softcore,
        message: format!("Connected as {resolved_user} ({total_points} pts)."),
    })
}

pub async fn fetch_ra_console_games_async(
    client: &reqwest::Client,
    ra_console_id: i64,
    api_key: &str,
) -> AppResult<Vec<RaApiGame>> {
    let url = format!(
        "https://retroachievements.org/API/API_GetGameList.php?i={ra_console_id}&h=1&f=1&y={}",
        crate::services::media::encode_uri_segment(api_key.trim())
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("RetroAchievements API error: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "HTTP {} fetching RA console {ra_console_id}",
            resp.status()
        )));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Failed to read RA response: {e}")))?;
    parse_ra_game_list_json(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ra_game_list_and_matches_supported_and_wrong_revision() {
        let json = r#"[
            {"ID": 100, "Title": "Chrono Trigger", "NumAchievements": 80, "Hashes": ["aabbccdd11223344"]},
            {"ID": 200, "Title": "Zero Ach Game", "NumAchievements": 0, "Hashes": ["deadbeef"]}
        ]"#;
        let ra_games = parse_ra_game_list_json(json).unwrap();
        assert_eq!(ra_games.len(), 2);

        let local = vec![
            RaLocalGameInput {
                game_id: 1,
                parent_game_id: None,
                name: "Chrono Trigger (USA)".to_string(),
                md5_candidates: vec!["AABBCCDD11223344".to_string()],
            },
            RaLocalGameInput {
                game_id: 2,
                parent_game_id: Some(1),
                name: "Chrono Trigger (Japan)".to_string(),
                md5_candidates: vec!["9999999999999999".to_string()],
            },
            RaLocalGameInput {
                game_id: 3,
                parent_game_id: None,
                name: "Zero Ach Game (USA)".to_string(),
                md5_candidates: vec!["deadbeef".to_string()],
            },
        ];

        let matches = match_games_against_ra(&local, &ra_games);
        assert_eq!(matches.len(), 2);
        assert_eq!(
            matches[0],
            RaGameMatchUpdate {
                game_id: 1,
                ra_game_id: 100,
                num_achievements: 80,
                status: "supported",
            }
        );
        assert_eq!(
            matches[1],
            RaGameMatchUpdate {
                game_id: 2,
                ra_game_id: 100,
                num_achievements: 80,
                status: "wrong_revision",
            }
        );
    }
}
