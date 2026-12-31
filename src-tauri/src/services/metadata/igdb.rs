use crate::error::{AppError, AppResult};
use crate::services::metadata::{
    clean_title_for_search, MetadataConnectionTestResult, MetadataGameInput, ScrapedMetadata,
};

pub fn catalog_id_to_igdb_platform_id(catalog_id: &str) -> Option<i64> {
    match catalog_id.trim().to_ascii_lowercase().as_str() {
        "nes" => Some(18),
        "fds" => Some(51),
        "snes" => Some(19),
        "n64" => Some(4),
        "gc" => Some(21),
        "wii" => Some(5),
        "gb" => Some(33),
        "gbc" => Some(22),
        "gba" => Some(24),
        "nds" => Some(20),
        "3ds" => Some(37),
        "virtualboy" => Some(87),
        "psx" => Some(7),
        "ps2" => Some(8),
        "ps3" => Some(9),
        "psp" => Some(38),
        "genesis" => Some(29),
        "mastersystem" => Some(64),
        "gamegear" => Some(35),
        "segacd" => Some(78),
        "sega32x" => Some(30),
        "saturn" => Some(32),
        "dreamcast" => Some(23),
        "sg1000" => Some(84),
        "xbox" => Some(11),
        "xbox360" => Some(12),
        "atari2600" => Some(59),
        "atari5200" => Some(66),
        "atari7800" => Some(60),
        "jaguar" => Some(62),
        "lynx" => Some(61),
        "atarist" => Some(63),
        "amiga" => Some(16),
        "c64" => Some(15),
        "pce" => Some(86),
        "pcecd" => Some(150),
        "3do" => Some(50),
        "colecovision" => Some(68),
        "vectrex" => Some(70),
        "wonderswan" => Some(57),
        "wonderswancolor" => Some(123),
        "ngp" => Some(119),
        "ngpc" => Some(120),
        "neogeocd" => Some(136),
        _ => None,
    }
}

/// Converts Unix epoch seconds to a Gregorian calendar year (UTC) without extra dependencies.
fn unix_secs_to_year(secs: i64) -> Option<i64> {
    let days = secs.div_euclid(86_400);
    // Howard Hinnant's civil_from_days algorithm (year only)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    if (1950..=2100).contains(&year) {
        Some(year)
    } else {
        None
    }
}

fn norm_cmp(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn parse_igdb_games_response(json: &str, target_title: &str) -> Option<ScrapedMetadata> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let arr = root.as_array()?;
    if arr.is_empty() {
        return None;
    }

    let target_norm = norm_cmp(target_title);
    let best = arr
        .iter()
        .max_by_key(|item| {
            let name_norm = item
                .get("name")
                .and_then(|v| v.as_str())
                .map(norm_cmp)
                .unwrap_or_default();
            let exact = name_norm == target_norm;
            let starts = !target_norm.is_empty() && name_norm.starts_with(&target_norm);
            let has_summary = item.get("summary").and_then(|v| v.as_str()).is_some();
            (exact, starts, has_summary)
        })?;

    let provider_game_id = best.get("id").and_then(|v| v.as_i64()).map(|n| n.to_string());
    let release_year = best
        .get("first_release_date")
        .and_then(|v| v.as_i64())
        .and_then(unix_secs_to_year);

    let genre = best.get("genres").and_then(|v| v.as_array()).and_then(|g| {
        let names: Vec<String> = g
            .iter()
            .filter_map(|item| {
                item.get("name")
                    .and_then(|n| n.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .take(3)
            .collect();
        if names.is_empty() {
            None
        } else {
            Some(names.join(", "))
        }
    });

    let mut developer: Option<String> = None;
    let mut publisher: Option<String> = None;
    if let Some(companies) = best.get("involved_companies").and_then(|v| v.as_array()) {
        for ic in companies {
            let cname = ic
                .get("company")
                .and_then(|c| c.get("name"))
                .and_then(|n| n.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let Some(name) = cname else { continue };
            if developer.is_none() && ic.get("developer").and_then(|v| v.as_bool()) == Some(true) {
                developer = Some(name.to_string());
            }
            if publisher.is_none() && ic.get("publisher").and_then(|v| v.as_bool()) == Some(true) {
                publisher = Some(name.to_string());
            }
        }
    }

    let overview = best
        .get("summary")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let rating = best
        .get("total_rating")
        .or_else(|| best.get("rating"))
        .and_then(|v| v.as_f64())
        .map(|r| ((r / 10.0) * 10.0).round() / 10.0)
        .filter(|&r| r > 0.0 && r <= 10.0);

    let players = best
        .get("multiplayer_modes")
        .and_then(|v| v.as_array())
        .and_then(|modes| {
            modes
                .iter()
                .filter_map(|m| m.get("offlinemax").and_then(|v| v.as_i64()))
                .max()
        })
        .filter(|&n| n > 0)
        .map(|n| if n == 1 { "1".to_string() } else { format!("1-{n}") });

    let screenshot_urls: Vec<String> = best
        .get("screenshots")
        .and_then(|v| v.as_array())
        .map(|shots| {
            shots
                .iter()
                .filter_map(|s| s.get("image_id").and_then(|v| v.as_str()))
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .take(2)
                .map(|id| format!("https://images.igdb.com/igdb/image/upload/t_screenshot_big/{id}.jpg"))
                .collect()
        })
        .unwrap_or_default();

    Some(ScrapedMetadata {
        release_year,
        genre,
        developer,
        publisher,
        overview,
        players,
        rating,
        provider: "igdb".to_string(),
        provider_game_id,
        screenshot_urls,
    })
}

pub async fn fetch_igdb_token_async(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
) -> AppResult<String> {
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "Enter both IGDB (Twitch) Client ID and Client Secret.".to_string(),
        ));
    }
    let resp = client
        .post("https://id.twitch.tv/oauth2/token")
        .form(&[
            ("client_id", client_id.trim()),
            ("client_secret", client_secret.trim()),
            ("grant_type", "client_credentials"),
        ])
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Twitch OAuth request failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "Twitch OAuth returned HTTP {}",
            resp.status()
        )));
    }
    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Invalid Twitch OAuth JSON: {e}")))?;
    val.get("access_token")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| AppError::ExternalTool("Twitch OAuth response missing access_token.".to_string()))
}

pub async fn test_igdb_connection_async(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
) -> AppResult<MetadataConnectionTestResult> {
    match fetch_igdb_token_async(client, client_id, client_secret).await {
        Ok(token) => {
            let probe = client
                .post("https://api.igdb.com/v4/games")
                .header("Client-ID", client_id.trim())
                .header("Authorization", format!("Bearer {token}"))
                .body("fields id,name; limit 1;")
                .send()
                .await;
            match probe {
                Ok(r) if r.status().is_success() => Ok(MetadataConnectionTestResult {
                    ok: true,
                    provider: "igdb".to_string(),
                    message: "Connected to IGDB via Twitch OAuth.".to_string(),
                }),
                Ok(r) => Ok(MetadataConnectionTestResult {
                    ok: false,
                    provider: "igdb".to_string(),
                    message: format!("IGDB returned HTTP {}", r.status()),
                }),
                Err(e) => Ok(MetadataConnectionTestResult {
                    ok: false,
                    provider: "igdb".to_string(),
                    message: format!("IGDB request failed: {e}"),
                }),
            }
        }
        Err(e) => Ok(MetadataConnectionTestResult {
            ok: false,
            provider: "igdb".to_string(),
            message: e.to_string(),
        }),
    }
}

pub async fn fetch_igdb_metadata_async(
    client: &reqwest::Client,
    client_id: &str,
    access_token: &str,
    input: &MetadataGameInput,
) -> AppResult<Option<ScrapedMetadata>> {
    let clean_title = clean_title_for_search(&input.name);
    if clean_title.is_empty() {
        return Ok(None);
    }
    let escaped_title = clean_title.replace('"', "");
    let platform_clause = input
        .catalog_id
        .as_deref()
        .and_then(catalog_id_to_igdb_platform_id)
        .map(|pid| format!(" where platforms = ({pid});"))
        .unwrap_or_default();
    let query = format!(
        "search \"{escaped_title}\"; \
         fields name,summary,first_release_date,total_rating,rating,\
         genres.name,involved_companies.developer,involved_companies.publisher,\
         involved_companies.company.name,multiplayer_modes.offlinemax,screenshots.image_id;\
         {platform_clause} limit 5;"
    );

    let resp = client
        .post("https://api.igdb.com/v4/games")
        .header("Client-ID", client_id.trim())
        .header("Authorization", format!("Bearer {access_token}"))
        .body(query)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("IGDB request failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "IGDB returned HTTP {}",
            resp.status()
        )));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| AppError::ExternalTool(format!("IGDB read error: {e}")))?;
    Ok(parse_igdb_games_response(&body, &clean_title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_igdb_games_payload_and_picks_best_match() {
        let json = r#"[
            {
                "id": 999,
                "name": "Chrono Trigger: Something Else",
                "first_release_date": 1000000000,
                "summary": "Spin-off"
            },
            {
                "id": 1221,
                "name": "Chrono Trigger",
                "first_release_date": 794880000,
                "total_rating": 94.3,
                "summary": "Acclaimed SNES RPG.",
                "genres": [{ "name": "Role-playing (RPG)" }],
                "involved_companies": [
                    { "developer": true, "publisher": true, "company": { "name": "Square" } }
                ],
                "multiplayer_modes": [{ "offlinemax": 1 }],
                "screenshots": [{ "image_id": "sc1234" }]
            }
        ]"#;
        let meta = parse_igdb_games_response(json, "Chrono Trigger").unwrap();
        assert_eq!(meta.provider, "igdb");
        assert_eq!(meta.provider_game_id.as_deref(), Some("1221"));
        assert_eq!(meta.release_year, Some(1995));
        assert_eq!(meta.developer.as_deref(), Some("Square"));
        assert_eq!(meta.publisher.as_deref(), Some("Square"));
        assert_eq!(meta.genre.as_deref(), Some("Role-playing (RPG)"));
        assert_eq!(meta.overview.as_deref(), Some("Acclaimed SNES RPG."));
        assert_eq!(meta.rating, Some(9.4));
        assert_eq!(meta.players.as_deref(), Some("1"));
        assert_eq!(
            meta.screenshot_urls,
            vec!["https://images.igdb.com/igdb/image/upload/t_screenshot_big/sc1234.jpg"]
        );
    }
}
