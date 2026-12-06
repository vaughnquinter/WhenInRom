use crate::error::{AppError, AppResult};
use crate::models::{ParsedDat, ParsedRomEntry};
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
    let mut entries = Vec::new();

    let mut in_header = false;
    let mut current_tag = String::new();
    let mut current_game: Option<String> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                current_tag = tag_name.clone();
                if tag_name == "header" {
                    in_header = true;
                } else if tag_name == "game" || tag_name == "machine" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"name" {
                            current_game = Some(attr.unescape_value().unwrap_or_default().to_string());
                        }
                    }
                } else if tag_name == "rom" || tag_name == "disk" {
                    if let Some(ref g_name) = current_game {
                        if let Some(entry) = parse_xml_rom_attrs(&e, g_name, tag_name == "disk") {
                            entries.push(entry);
                        }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "rom" || tag_name == "disk" {
                    if let Some(ref g_name) = current_game {
                        if let Some(entry) = parse_xml_rom_attrs(&e, g_name, tag_name == "disk") {
                            entries.push(entry);
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if in_header {
                    let text = e.unescape().unwrap_or_default().to_string();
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
                }
            }
            Ok(Event::End(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "header" {
                    in_header = false;
                } else if tag_name == "game" || tag_name == "machine" {
                    current_game = None;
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
        entries,
    })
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
    let mut entries = Vec::new();

    let mut in_header = false;
    let mut current_game: Option<String> = None;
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
            current_game = Some(String::new());
            current_serial = None;
            continue;
        }
        if t == ")" {
            if current_game.is_some() {
                current_game = None;
                current_serial = None;
            }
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
        } else if let Some(ref mut g_name) = current_game {
            if t.starts_with("name ") && g_name.is_empty() {
                if let Some(c) = re.name.captures(t) {
                    *g_name = c[1].to_string();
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
                    .unwrap_or_else(|| g_name.clone());
                let size = re.size.captures(t).and_then(|c| c[1].parse::<i64>().ok());
                let crc = re.crc.captures(t).map(|c| c[1].to_lowercase());
                let md5 = re.md5.captures(t).map(|c| c[1].to_lowercase());
                let sha1 = re.sha1.captures(t).map(|c| c[1].to_lowercase());
                let serial = re
                    .serial
                    .captures(t)
                    .map(|c| c[1].to_string())
                    .or_else(|| current_serial.clone());
                if !g_name.is_empty() {
                    entries.push(ParsedRomEntry {
                        game_name: g_name.clone(),
                        rom_name,
                        region: extract_region(g_name),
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
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_regions_from_game_names() {
        assert_eq!(extract_region("Super Mario World (USA)"), "USA");
        assert_eq!(extract_region("Terranigma (Europe)"), "Europe");
        assert_eq!(
            extract_region("Super Metroid (Japan, USA) (En,Ja)"),
            "Japan, USA"
        );
        assert_eq!(extract_region("Tetris (World)"), "World");
        assert_eq!(extract_region("Mystery ROM"), "Unknown");
    }

    #[test]
    fn parses_xml_dat_with_roms_disks_and_nodump() {
        let xml = r#"<?xml version="1.0"?>
<datafile>
  <header>
    <name>Sony - PlayStation</name>
    <description>Redump PSX</description>
    <version>2026-01-01</version>
  </header>
  <game name="Castlevania - Symphony of the Night (USA)">
    <rom name="Castlevania (Track 1).bin" size="1024" crc="AABBCCDD" md5="0123456789ABCDEF0123456789ABCDEF" sha1="ABCDEF0123456789ABCDEF0123456789ABCDEF01" serial="SLUS-00067" />
    <rom name="Bad Dump.bin" size="512" status="nodump" />
  </game>
  <machine name="Ridge Racer (USA)">
    <disk name="Ridge Racer (USA)" sha1="1111111111111111111111111111111111111111" />
  </machine>
</datafile>"#;

        let parsed = parse_dat_str(xml, "fallback").expect("XML DAT should parse");
        assert_eq!(parsed.name, "Sony - PlayStation");
        assert_eq!(parsed.description, "Redump PSX");
        assert_eq!(parsed.version, "2026-01-01");
        assert_eq!(parsed.entries.len(), 2);

        let rom = &parsed.entries[0];
        assert_eq!(rom.game_name, "Castlevania - Symphony of the Night (USA)");
        assert_eq!(rom.rom_name, "Castlevania (Track 1).bin");
        assert_eq!(rom.region, "USA");
        assert_eq!(rom.size, Some(1024));
        assert_eq!(rom.crc.as_deref(), Some("aabbccdd"));
        assert_eq!(
            rom.md5.as_deref(),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            rom.sha1.as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef01")
        );
        assert_eq!(rom.serial.as_deref(), Some("SLUS-00067"));

        let disk = &parsed.entries[1];
        assert_eq!(disk.game_name, "Ridge Racer (USA)");
        assert_eq!(disk.rom_name, "Ridge Racer (USA).chd");
        assert_eq!(
            disk.sha1.as_deref(),
            Some("1111111111111111111111111111111111111111")
        );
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
        assert_eq!(parsed.description, "Nintendo - GameCube");
        assert_eq!(parsed.version, "2026-02-01");
        assert_eq!(parsed.entries.len(), 1);

        let entry = &parsed.entries[0];
        assert_eq!(entry.game_name, "Metroid Prime (USA)");
        assert_eq!(entry.rom_name, "Metroid Prime (USA).iso");
        assert_eq!(entry.region, "USA");
        assert_eq!(entry.size, Some(1459978240));
        assert_eq!(entry.crc.as_deref(), Some("1234abcd"));
        assert_eq!(entry.serial.as_deref(), Some("DL-DOL-GM8E-USA"));
    }
}
