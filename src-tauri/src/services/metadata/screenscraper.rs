use crate::error::{AppError, AppResult};
use crate::models::AppSettings;
use crate::services::metadata::{
    MetadataConnectionTestResult, MetadataGameInput, ScrapedMetadata,
};

pub fn catalog_id_to_screenscraper_id(catalog_id: &str) -> Option<i64> {
    match catalog_id.trim().to_ascii_lowercase().as_str() {
        "nes" => Some(3),
        "fds" => Some(106),
        "snes" => Some(4),
        "n64" => Some(14),
        "gc" => Some(13),
        "wii" => Some(16),
        "gb" => Some(9),
        "gbc" => Some(10),
        "gba" => Some(12),
        "nds" => Some(15),
        "3ds" => Some(17),
        "virtualboy" => Some(11),
        "psx" => Some(57),
        "ps2" => Some(58),
        "ps3" => Some(59),
        "psp" => Some(61),
        "genesis" => Some(1),
        "mastersystem" => Some(2),
        "gamegear" => Some(21),
        "segacd" => Some(20),
        "sega32x" => Some(19),
        "saturn" => Some(22),
        "dreamcast" => Some(23),
        "sg1000" => Some(109),
        "xbox" => Some(32),
        "xbox360" => Some(33),
        "atari2600" => Some(26),
        "atari5200" => Some(40),
        "atari7800" => Some(41),
        "jaguar" => Some(27),
        "lynx" => Some(28),
        "atarist" => Some(42),
        "amiga" => Some(64),
        "c64" => Some(66),
        "pce" => Some(31),
        "pcecd" => Some(114),
        "3do" => Some(29),
        "colecovision" => Some(48),
        "vectrex" => Some(102),
        "wonderswan" => Some(45),
        "wonderswancolor" => Some(46),
        "ngp" => Some(25),
        "ngpc" => Some(82),
        "neogeocd" => Some(70),
        _ => None,
    }
}

fn pick_lang_text(arr: Option<&serde_json::Value>) -> Option<String> {
    let items = arr?.as_array()?;
    let preferred = ["en", "us", "wor", "eu", "fr", "jp"];
    for lang in preferred {
        if let Some(found) = items.iter().find(|it| {
            it.get("langue")
                .and_then(|v| v.as_str())
                .is_some_and(|l| l.eq_ignore_ascii_case(lang))
        }) {
            if let Some(text) = found
                .get("text")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(text.to_string());
            }
        }
    }
    items.iter().find_map(|it| {
        it.get("text")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

fn parse_year_from_date(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.len() >= 4 {
        let y: i64 = trimmed[..4].parse().ok()?;
        if (1950..=2100).contains(&y) {
            return Some(y);
        }
    }
    None
}

pub fn parse_screenscraper_response(json: &str) -> Option<ScrapedMetadata> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let jeu = root.get("response")?.get("jeu")?;
    let provider_game_id = jeu
        .get("id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_i64().map(|n| n.to_string()))
        })
        .filter(|s| !s.trim().is_empty());

    let overview = pick_lang_text(jeu.get("synopsis"));
    let developer = jeu
        .get("developpeur")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let publisher = jeu
        .get("editeur")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let players = jeu
        .get("joueurs")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    // ScreenScraper note is out of 20 -> normalize to 0..10
    let rating = jeu
        .get("note")
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map(|n| ((n / 2.0) * 10.0).round() / 10.0)
        .filter(|&r| r > 0.0 && r <= 10.0);

    let genre = jeu.get("genres").and_then(|g| g.as_array()).and_then(|arr| {
        let names: Vec<String> = arr
            .iter()
            .filter_map(|item| pick_lang_text(item.get("noms")))
            .take(3)
            .collect();
        if names.is_empty() {
            None
        } else {
            Some(names.join(", "))
        }
    });

    let release_year = jeu.get("dates").and_then(|d| d.as_array()).and_then(|arr| {
        for reg in ["us", "wor", "eu", "jp"] {
            if let Some(found) = arr.iter().find(|it| {
                it.get("region")
                    .and_then(|v| v.as_str())
                    .is_some_and(|r| r.eq_ignore_ascii_case(reg))
            }) {
                if let Some(y) = found
                    .get("text")
                    .and_then(|v| v.as_str())
                    .and_then(parse_year_from_date)
                {
                    return Some(y);
                }
            }
        }
        arr.iter()
            .filter_map(|it| it.get("text").and_then(|v| v.as_str()))
            .find_map(parse_year_from_date)
    });

    let mut screenshot_urls: Vec<String> = Vec::new();
    if let Some(medias) = jeu.get("medias").and_then(|m| m.as_array()) {
        for media_type in ["ss", "sstitle"] {
            if screenshot_urls.len() >= 2 {
                break;
            }
            let found = medias.iter().find(|m| {
                m.get("type")
                    .and_then(|v| v.as_str())
                    .is_some_and(|t| t.eq_ignore_ascii_case(media_type))
            });
            if let Some(url) = found
                .and_then(|m| m.get("url"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|u| u.starts_with("https://"))
            {
                screenshot_urls.push(url.to_string());
            }
        }
    }

    Some(ScrapedMetadata {
        release_year,
        genre,
        developer,
        publisher,
        overview,
        players,
        rating,
        provider: "screenscraper".to_string(),
        provider_game_id,
        screenshot_urls,
    })
}

pub async fn test_screenscraper_connection_async(
    client: &reqwest::Client,
    username: &str,
    password: &str,
    dev_id: Option<&str>,
    dev_password: Option<&str>,
) -> AppResult<MetadataConnectionTestResult> {
    if username.trim().is_empty() || password.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "Enter both ScreenScraper username and password.".to_string(),
        ));
    }
    let mut url = reqwest::Url::parse("https://api.screenscraper.fr/api2/ssuserInfos.php")
        .map_err(|e| AppError::Internal(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("softname", "WhenInRom");
        q.append_pair("output", "json");
        q.append_pair("ssid", username.trim());
        q.append_pair("sspassword", password.trim());
        if let (Some(id), Some(pw)) = (
            dev_id.map(str::trim).filter(|s| !s.is_empty()),
            dev_password.map(str::trim).filter(|s| !s.is_empty()),
        ) {
            q.append_pair("devid", id);
            q.append_pair("devpassword", pw);
        }
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("ScreenScraper request failed: {e}")))?;
    if !resp.status().is_success() {
        return Ok(MetadataConnectionTestResult {
            ok: false,
            provider: "screenscraper".to_string(),
            message: format!("ScreenScraper returned HTTP {}", resp.status()),
        });
    }
    let text = resp
        .text()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Failed to read ScreenScraper reply: {e}")))?;
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => {
            return Ok(MetadataConnectionTestResult {
                ok: false,
                provider: "screenscraper".to_string(),
                message: "Unexpected non-JSON response from ScreenScraper.".to_string(),
            });
        }
    };
    let user_id = parsed
        .get("response")
        .and_then(|r| r.get("ssuser"))
        .and_then(|u| u.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if user_id.is_empty() {
        return Ok(MetadataConnectionTestResult {
            ok: false,
            provider: "screenscraper".to_string(),
            message: "Invalid ScreenScraper credentials.".to_string(),
        });
    }
    Ok(MetadataConnectionTestResult {
        ok: true,
        provider: "screenscraper".to_string(),
        message: format!("Connected as {user_id}."),
    })
}

pub async fn fetch_screenscraper_metadata_async(
    client: &reqwest::Client,
    settings: &AppSettings,
    input: &MetadataGameInput,
) -> AppResult<Option<ScrapedMetadata>> {
    if settings.screenscraper_username.trim().is_empty()
        || settings.screenscraper_password.trim().is_empty()
    {
        return Ok(None);
    }
    let system_id = input
        .catalog_id
        .as_deref()
        .and_then(catalog_id_to_screenscraper_id);

    let mut url = reqwest::Url::parse("https://api.screenscraper.fr/api2/jeuInfos.php")
        .map_err(|e| AppError::Internal(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("softname", "WhenInRom");
        q.append_pair("output", "json");
        q.append_pair("ssid", settings.screenscraper_username.trim());
        q.append_pair("sspassword", settings.screenscraper_password.trim());
        if !settings.screenscraper_dev_id.trim().is_empty()
            && !settings.screenscraper_dev_password.trim().is_empty()
        {
            q.append_pair("devid", settings.screenscraper_dev_id.trim());
            q.append_pair("devpassword", settings.screenscraper_dev_password.trim());
        }
        if let Some(sid) = system_id {
            q.append_pair("systemeid", &sid.to_string());
        }
        if let Some(crc) = input.primary_crc.as_deref().filter(|s| !s.trim().is_empty()) {
            q.append_pair("crc", crc);
        }
        if let Some(md5) = input.primary_md5.as_deref().filter(|s| !s.trim().is_empty()) {
            q.append_pair("md5", md5);
        }
        if let Some(sha1) = input
            .primary_sha1
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            q.append_pair("sha1", sha1);
        }
        if let Some(sz) = input.primary_size {
            q.append_pair("romtaille", &sz.to_string());
        }
        let rom_name = input
            .primary_rom_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&input.name);
        q.append_pair("romnom", rom_name);
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("ScreenScraper request failed: {e}")))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "ScreenScraper returned HTTP {}",
            resp.status()
        )));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| AppError::ExternalTool(format!("ScreenScraper read error: {e}")))?;
    Ok(parse_screenscraper_response(&body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_screenscraper_game_payload() {
        let json = r#"{
            "response": {
                "jeu": {
                    "id": "1234",
                    "developpeur": { "text": "Square" },
                    "editeur": { "text": "Square" },
                    "joueurs": { "text": "1" },
                    "note": { "text": "19" },
                    "synopsis": [
                        { "langue": "fr", "text": "Resume FR" },
                        { "langue": "en", "text": "Time travel RPG classic." }
                    ],
                    "genres": [
                        { "noms": [{ "langue": "en", "text": "RPG" }] },
                        { "noms": [{ "langue": "en", "text": "Adventure" }] }
                    ],
                    "dates": [
                        { "region": "jp", "text": "1995-03-11" },
                        { "region": "us", "text": "1995-08-11" }
                    ],
                    "medias": [
                        { "type": "ss", "url": "https://www.screenscraper.fr/ss.png" },
                        { "type": "sstitle", "url": "https://www.screenscraper.fr/title.png" }
                    ]
                }
            }
        }"#;
        let meta = parse_screenscraper_response(json).unwrap();
        assert_eq!(meta.provider, "screenscraper");
        assert_eq!(meta.provider_game_id.as_deref(), Some("1234"));
        assert_eq!(meta.release_year, Some(1995));
        assert_eq!(meta.developer.as_deref(), Some("Square"));
        assert_eq!(meta.genre.as_deref(), Some("RPG, Adventure"));
        assert_eq!(meta.overview.as_deref(), Some("Time travel RPG classic."));
        assert_eq!(meta.players.as_deref(), Some("1"));
        assert_eq!(meta.rating, Some(9.5));
        assert_eq!(meta.screenshot_urls.len(), 2);
    }
}
