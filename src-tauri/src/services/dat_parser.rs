use crate::error::{AppError, AppResult};
use crate::models::{ParsedDat, ParsedGame, ParsedRomEntry};
use crate::services::classify::effective_game_name;
use quick_xml::events::Event;
use quick_xml::Reader;
use regex_lite::Regex;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

struct ClrMameProRegexes {
    name: Regex,
    desc: Regex,
    ver: Regex,
    category: Regex,
    clone_of: Regex,
    rom_of: Regex,
    size: Regex,
    crc: Regex,
    md5: Regex,
    sha1: Regex,
    serial: Regex,
}

fn clrmamepro_regexes() -> &'static ClrMameProRegexes {
    static CMP_RE: OnceLock<ClrMameProRegexes> = OnceLock::new();
    CMP_RE.get_or_init(|| ClrMameProRegexes {
        name: Regex::new(r#"name\s+"([^"]+)""#).expect("valid name regex"),
        desc: Regex::new(r#"description\s+"([^"]+)""#).expect("valid desc regex"),
        ver: Regex::new(r#"version\s+"?([^"\s)]+)"?"#).expect("valid version regex"),
        category: Regex::new(r#"category\s+"([^"]+)""#).expect("valid category regex"),
        clone_of: Regex::new(r#"cloneof\s+"?([^"\s)]+)"?"#).expect("valid cloneof regex"),
        rom_of: Regex::new(r#"romof\s+"?([^"\s)]+)"?"#).expect("valid romof regex"),
        size: Regex::new(r#"size\s+(\d+)"#).expect("valid size regex"),
        crc: Regex::new(r#"crc\s+([0-9a-fA-F]{8})"#).expect("valid crc regex"),
        md5: Regex::new(r#"md5\s+([0-9a-fA-F]{32})"#).expect("valid md5 regex"),
        sha1: Regex::new(r#"sha1\s+([0-9a-fA-F]{40})"#).expect("valid sha1 regex"),
        serial: Regex::new(r#"serial\s+"([^"]+)""#).expect("valid serial regex"),
    })
}

pub fn extract_region(game_name: &str) -> String {
    static REGION_RE: OnceLock<Regex> = OnceLock::new();
    let re = REGION_RE.get_or_init(|| {
        Regex::new(r"\((USA|Europe|Japan|World|UK|Germany|France|Spain|Italy|Korea|China|Taiwan|Brazil|Australia|Asia|Sweden|Netherlands|Russia|Canada|Unknown|[^)]*?(?:USA|Europe|Japan|World)[^)]*?)\)")
            .expect("valid region regex")
    });
    if let Some(caps) = re.captures(game_name) {
        if let Some(m) = caps.get(1) {
            return m.as_str().to_string();
        }
    }
    "Unknown".to_string()
}

pub fn extract_languages(game_name: &str) -> String {
    const KNOWN_LANGS: &[&str] = &[
        "en", "ja", "fr", "de", "es", "it", "nl", "pt", "sv", "no", "da", "fi", "zh", "ko", "pl",
        "ru", "ca", "cs", "hu", "tr", "el", "he", "ar",
    ];
    let mut langs: Vec<String> = Vec::new();
    let mut rest = game_name;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = after[..close].trim();
        let parts: Vec<&str> = inside.split(',').map(str::trim).collect();
        if !parts.is_empty()
            && parts.iter().all(|p| {
                p.len() == 2 && KNOWN_LANGS.contains(&p.to_ascii_lowercase().as_str())
            })
        {
            for p in parts {
                let norm = format!(
                    "{}{}",
                    p.chars().next().unwrap_or(' ').to_ascii_uppercase(),
                    p.chars().skip(1).collect::<String>().to_ascii_lowercase()
                );
                if !langs.contains(&norm) {
                    langs.push(norm);
                }
            }
        }
        rest = &after[close + 1..];
    }
    langs.join(",")
}

pub fn extract_revision_score(game_name: &str) -> i32 {
    let lower = game_name.to_lowercase();
    let mut score = 0i32;
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = after[..close].trim();
        if let Some(rev_str) = inside.strip_prefix("rev ") {
            let r = rev_str.trim();
            if let Ok(n) = r.parse::<i32>() {
                score = score.max(n * 100);
            } else if r.len() == 1 {
                let b = r.as_bytes()[0];
                if b.is_ascii_lowercase() {
                    score = score.max(((b - b'a' + 1) as i32) * 100);
                }
            }
        } else if let Some(ver_str) = inside.strip_prefix('v') {
            let parts: Vec<&str> = ver_str.split('.').collect();
            if let Some(Ok(maj)) = parts.first().map(|p| p.parse::<i32>()) {
                let min = parts
                    .get(1)
                    .and_then(|p| {
                        p.chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect::<String>()
                            .parse::<i32>()
                            .ok()
                    })
                    .unwrap_or(0);
                score = score.max(maj * 100 + min);
            }
        }
        rest = &after[close + 1..];
    }
    score
}

pub fn extract_disc_number(game_name: &str) -> Option<i32> {
    let lower = game_name.to_lowercase();
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = after[..close].trim();
        if let Some(num_str) = inside
            .strip_prefix("disc ")
            .or_else(|| inside.strip_prefix("disk "))
        {
            let digits: String = num_str.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<i32>() {
                return Some(n);
            }
        }
        rest = &after[close + 1..];
    }
    None
}

fn finalize_game(mut game: ParsedGame) -> ParsedGame {
    if game.roms.len() == 1 {
        let eff = effective_game_name(&game.name, &game.roms[0].rom_name);
        if eff != game.name {
            game.name = eff.clone();
            game.roms[0].game_name = eff;
        }
    }
    if game.region.is_empty() {
        game.region = extract_region(&game.name);
    }
    if game.languages.is_empty() {
        game.languages = extract_languages(&game.name);
    }
    game.revision_score = extract_revision_score(&game.name);
    game.disc_number = extract_disc_number(&game.name);
    game
}

pub fn parse_dat_file(path: &Path) -> AppResult<ParsedDat> {
    let content = fs::read_to_string(path).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to read DAT file {}: {}", path.display(), e),
        ))
    })?;
    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown System");
    parse_dat_str(&content, fallback_name)
}

pub fn parse_dat_str(content: &str, fallback_name: &str) -> AppResult<ParsedDat> {
    let trimmed = content.trim_start();
    if trimmed.starts_with('<') {
        parse_xml_dat(content, fallback_name)
    } else {
        parse_clrmamepro_dat(content, fallback_name)
    }
}

fn parse_xml_dat(content: &str, fallback_name: &str) -> AppResult<ParsedDat> {
    let mut reader = Reader::from_str(content);
    reader.config_mut().trim_text(true);

    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut version = String::new();
    let mut games: Vec<ParsedGame> = Vec::new();

    let mut in_header = false;
    let mut current_tag = String::new();
    let mut current_game: Option<ParsedGame> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                current_tag = tag_name.clone();
                if tag_name == "header" {
                    in_header = true;
                } else if tag_name == "game" || tag_name == "machine" {
                    let mut g_name = String::new();
                    let mut clone_of = None;
                    let mut rom_of = None;
                    for attr in e.attributes().flatten() {
                        let val = attr.unescape_value().unwrap_or_default().to_string();
                        match attr.key.as_ref() {
                            b"name" => g_name = val,
                            b"cloneof" if !val.trim().is_empty() => clone_of = Some(val),
                            b"romof" if !val.trim().is_empty() => rom_of = Some(val),
                            _ => {}
                        }
                    }
                    if !g_name.is_empty() {
                        current_game = Some(ParsedGame {
                            region: extract_region(&g_name),
                            languages: extract_languages(&g_name),
                            revision_score: extract_revision_score(&g_name),
                            disc_number: extract_disc_number(&g_name),
                            name: g_name,
                            description: String::new(),
                            clone_of,
                            rom_of,
                            category: String::new(),
                            roms: Vec::new(),
                        });
                    }
                } else if tag_name == "release" {
                    if let Some(ref mut game) = current_game {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"language" {
                                let lang = attr.unescape_value().unwrap_or_default().to_string();
                                append_language(&mut game.languages, &lang);
                            }
                        }
                    }
                } else if tag_name == "rom" || tag_name == "disk" {
                    if let Some(ref mut game) = current_game {
                        if let Some(entry) =
                            parse_xml_rom_attrs(&e, &game.name, tag_name == "disk")
                        {
                            game.roms.push(entry);
                        }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "release" {
                    if let Some(ref mut game) = current_game {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"language" {
                                let lang = attr.unescape_value().unwrap_or_default().to_string();
                                append_language(&mut game.languages, &lang);
                            }
                        }
                    }
                } else if tag_name == "rom" || tag_name == "disk" {
                    if let Some(ref mut game) = current_game {
                        if let Some(entry) =
                            parse_xml_rom_attrs(&e, &game.name, tag_name == "disk")
                        {
                            game.roms.push(entry);
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().to_string();
                if in_header {
                    match current_tag.as_str() {
                        "name" => {
                            if !text.is_empty() {
                                name = text;
                            }
                        }
                        "description" => description = text,
                        "version" => version = text,
                        _ => {}
                    }
                } else if let Some(ref mut game) = current_game {
                    match current_tag.as_str() {
                        "description" if game.description.is_empty() => game.description = text,
                        "category" if game.category.is_empty() => game.category = text,
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "header" {
                    in_header = false;
                } else if tag_name == "game" || tag_name == "machine" {
                    if let Some(game) = current_game.take() {
                        if !game.roms.is_empty() {
                            games.push(finalize_game(game));
                        }
                    }
                }
                current_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(AppError::DatParse(format!("XML parse error: {}", e))),
            _ => {}
        }
        buf.clear();
    }

    if description.is_empty() {
        description = name.clone();
    }

    Ok(ParsedDat {
        name,
        description,
        version,
        games,
    })
}

fn append_language(target: &mut String, lang: &str) {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return;
    }
    let existing: Vec<&str> = target
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if existing.iter().any(|e| e.eq_ignore_ascii_case(trimmed)) {
        return;
    }
    if target.is_empty() {
        *target = trimmed.to_string();
    } else {
        target.push(',');
        target.push_str(trimmed);
    }
}

fn parse_xml_rom_attrs(
    e: &quick_xml::events::BytesStart,
    game_name: &str,
    is_disk: bool,
) -> Option<ParsedRomEntry> {
    let mut rom_name = String::new();
    let mut size: Option<i64> = None;
    let mut crc: Option<String> = None;
    let mut md5: Option<String> = None;
    let mut sha1: Option<String> = None;
    let mut serial: Option<String> = None;
    let mut status = String::new();

    for attr in e.attributes().flatten() {
        let key = attr.key.as_ref();
        let val = attr.unescape_value().unwrap_or_default().to_string();
        match key {
            b"name" => rom_name = val,
            b"size" => size = val.parse::<i64>().ok(),
            b"crc" => crc = Some(val.to_lowercase()),
            b"md5" => md5 = Some(val.to_lowercase()),
            b"sha1" => sha1 = Some(val.to_lowercase()),
            b"serial" => {
                if !val.is_empty() {
                    serial = Some(val);
                }
            }
            b"status" => status = val.to_lowercase(),
            _ => {}
        }
    }

    if status == "nodump" {
        return None;
    }

    if rom_name.is_empty() {
        rom_name = if is_disk {
            format!("{}.chd", game_name)
        } else {
            game_name.to_string()
        };
    } else if is_disk && !rom_name.to_lowercase().ends_with(".chd") {
        rom_name = format!("{}.chd", rom_name);
    }

    Some(ParsedRomEntry {
        game_name: game_name.to_string(),
        rom_name,
        region: extract_region(game_name),
        size,
        crc,
        md5,
        sha1,
        serial,
    })
}

fn parse_clrmamepro_dat(content: &str, fallback_name: &str) -> AppResult<ParsedDat> {
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut version = String::new();
    let mut games: Vec<ParsedGame> = Vec::new();

    let mut in_header = false;
    let mut current_game: Option<ParsedGame> = None;
    let mut current_serial: Option<String> = None;

    let re = clrmamepro_regexes();

    for line in content.lines() {
        let t = line.trim();
        if t.starts_with("clrmamepro") {
            in_header = true;
            continue;
        }
        if t.starts_with("game") || t.starts_with("machine") {
            in_header = false;
            current_game = Some(ParsedGame {
                name: String::new(),
                description: String::new(),
                clone_of: None,
                rom_of: None,
                category: String::new(),
                region: String::new(),
                languages: String::new(),
                revision_score: 0,
                disc_number: None,
                roms: Vec::new(),
            });
            current_serial = None;
            continue;
        }
        if t == ")" {
            if let Some(game) = current_game.take() {
                if !game.name.is_empty() && !game.roms.is_empty() {
                    games.push(finalize_game(game));
                }
            }
            current_serial = None;
            in_header = false;
            continue;
        }

        if in_header {
            if let Some(c) = re.name.captures(t) {
                name = c[1].to_string();
            }
            if let Some(c) = re.desc.captures(t) {
                description = c[1].to_string();
            }
            if let Some(c) = re.ver.captures(t) {
                version = c[1].to_string();
            }
        } else if let Some(ref mut game) = current_game {
            if t.starts_with("name ") && game.name.is_empty() {
                if let Some(c) = re.name.captures(t) {
                    game.name = c[1].to_string();
                }
            } else if t.starts_with("description ") && game.description.is_empty() {
                if let Some(c) = re.desc.captures(t) {
                    game.description = c[1].to_string();
                }
            } else if t.starts_with("category ") && game.category.is_empty() {
                if let Some(c) = re.category.captures(t) {
                    game.category = c[1].to_string();
                }
            } else if t.starts_with("cloneof ") && game.clone_of.is_none() {
                if let Some(c) = re.clone_of.captures(t) {
                    game.clone_of = Some(c[1].to_string());
                }
            } else if t.starts_with("romof ") && game.rom_of.is_none() {
                if let Some(c) = re.rom_of.captures(t) {
                    game.rom_of = Some(c[1].to_string());
                }
            } else if t.starts_with("serial ") {
                if let Some(c) = re.serial.captures(t) {
                    current_serial = Some(c[1].to_string());
                }
            } else if t.starts_with("rom ") || t.starts_with("disk ") {
                let rom_name = re
                    .name
                    .captures(t)
                    .map(|c| c[1].to_string())
                    .unwrap_or_else(|| game.name.clone());
                let size = re.size.captures(t).and_then(|c| c[1].parse::<i64>().ok());
                let crc = re.crc.captures(t).map(|c| c[1].to_lowercase());
                let md5 = re.md5.captures(t).map(|c| c[1].to_lowercase());
                let sha1 = re.sha1.captures(t).map(|c| c[1].to_lowercase());
                let serial = re
                    .serial
                    .captures(t)
                    .map(|c| c[1].to_string())
                    .or_else(|| current_serial.clone());
                if !game.name.is_empty() {
                    game.roms.push(ParsedRomEntry {
                        game_name: game.name.clone(),
                        rom_name,
                        region: extract_region(&game.name),
                        size,
                        crc,
                        md5,
                        sha1,
                        serial,
                    });
                }
            }
        }
    }

    if description.is_empty() {
        description = name.clone();
    }

    Ok(ParsedDat {
        name,
        description,
        version,
        games,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_regions_languages_revision_and_disc() {
        assert_eq!(extract_region("Super Mario World (USA)"), "USA");
        assert_eq!(extract_region("Terranigma (Europe)"), "Europe");
        assert_eq!(
            extract_region("Super Metroid (Japan, USA) (En,Ja)"),
            "Japan, USA"
        );
        assert_eq!(extract_languages("Super Metroid (Japan, USA) (En,Ja)"), "En,Ja");
        assert_eq!(extract_languages("Zelda (USA)"), "");
        assert_eq!(extract_revision_score("Mario (USA) (Rev 2)"), 200);
        assert_eq!(extract_revision_score("Mario (USA) (v1.2)"), 102);
        assert_eq!(extract_disc_number("Final Fantasy VII (USA) (Disc 2)"), Some(2));
        assert_eq!(extract_disc_number("Chrono Trigger (USA)"), None);
    }

    #[test]
    fn parses_xml_dat_with_parent_clone_and_multi_track_grouping() {
        let xml = r#"<?xml version="1.0"?>
<datafile>
  <header>
    <name>Sony - PlayStation</name>
    <description>Redump PSX</description>
    <version>2026-01-01</version>
  </header>
  <game name="Castlevania - Symphony of the Night (USA)" cloneof="Castlevania - Symphony of the Night (Japan)">
    <description>Castlevania SOTN</description>
    <category>Games</category>
    <release name="Castlevania - Symphony of the Night (USA)" region="USA" language="En" />
    <rom name="Castlevania (Track 1).bin" size="1024" crc="AABBCCDD" md5="0123456789ABCDEF0123456789ABCDEF" sha1="ABCDEF0123456789ABCDEF0123456789ABCDEF01" serial="SLUS-00067" />
    <rom name="Castlevania (Track 2).bin" size="2048" crc="11223344" />
    <rom name="Bad Dump.bin" size="512" status="nodump" />
  </game>
  <machine name="Ridge Racer (USA)">
    <disk name="Ridge Racer (USA)" sha1="1111111111111111111111111111111111111111" />
  </machine>
</datafile>"#;

        let parsed = parse_dat_str(xml, "fallback").expect("XML DAT should parse");
        assert_eq!(parsed.name, "Sony - PlayStation");
        assert_eq!(parsed.games.len(), 2);
        assert_eq!(parsed.total_roms(), 3);

        let sotn = &parsed.games[0];
        assert_eq!(sotn.name, "Castlevania - Symphony of the Night (USA)");
        assert_eq!(
            sotn.clone_of.as_deref(),
            Some("Castlevania - Symphony of the Night (Japan)")
        );
        assert_eq!(sotn.category, "Games");
        assert_eq!(sotn.languages, "En");
        assert_eq!(sotn.roms.len(), 2);
        assert_eq!(sotn.roms[0].serial.as_deref(), Some("SLUS-00067"));

        let disk = &parsed.games[1];
        assert_eq!(disk.roms[0].rom_name, "Ridge Racer (USA).chd");
    }

    #[test]
    fn parses_clrmamepro_dat_and_inherits_serial() {
        let dat = r#"
clrmamepro (
	name "Nintendo - GameCube"
	version "2026-02-01"
)

game (
	name "Metroid Prime (USA)"
	serial "DL-DOL-GM8E-USA"
	rom ( name "Metroid Prime (USA).iso" size 1459978240 crc 1234ABCD md5 FEDCBA9876543210FEDCBA9876543210 sha1 00112233445566778899AABBCCDDEEFF00112233 )
)
"#;

        let parsed = parse_dat_str(dat, "fallback").expect("ClrMamePro DAT should parse");
        assert_eq!(parsed.name, "Nintendo - GameCube");
        assert_eq!(parsed.games.len(), 1);
        assert_eq!(parsed.games[0].roms.len(), 1);
        let entry = &parsed.games[0].roms[0];
        assert_eq!(entry.rom_name, "Metroid Prime (USA).iso");
        assert_eq!(entry.crc.as_deref(), Some("1234abcd"));
        assert_eq!(entry.serial.as_deref(), Some("DL-DOL-GM8E-USA"));
    }
}
