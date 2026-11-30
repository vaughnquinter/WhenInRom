use crate::models::{ParsedDat, ParsedRomEntry};
use anyhow::{Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use regex_lite::Regex;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

pub fn extract_region(game_name: &str) -> String {
    static REGION_RE: OnceLock<Regex> = OnceLock::new();
    let re = REGION_RE.get_or_init(|| {
        Regex::new(r"\((USA|Europe|Japan|World|UK|Germany|France|Spain|Italy|Korea|China|Taiwan|Brazil|Australia|Asia|Sweden|Netherlands|Russia|Canada|Unknown|[^)]*?(?:USA|Europe|Japan|World)[^)]*?)\)").unwrap()
    });
    if let Some(caps) = re.captures(game_name) {
        if let Some(m) = caps.get(1) {
            return m.as_str().to_string();
        }
    }
    "Unknown".to_string()
}

pub fn parse_dat_file(path: &Path) -> Result<ParsedDat> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read DAT file: {}", path.display()))?;
    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown System");
    parse_dat_str(&content, fallback_name)
}

pub fn parse_dat_str(content: &str, fallback_name: &str) -> Result<ParsedDat> {
    let trimmed = content.trim_start();
    if trimmed.starts_with('<') {
        parse_xml_dat(content, fallback_name)
    } else {
        parse_clrmamepro_dat(content, fallback_name)
    }
}

fn parse_xml_dat(content: &str, fallback_name: &str) -> Result<ParsedDat> {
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
            Err(e) => return Err(anyhow::anyhow!("XML parse error: {}", e)),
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

fn parse_clrmamepro_dat(content: &str, fallback_name: &str) -> Result<ParsedDat> {
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut version = String::new();
    let mut entries = Vec::new();

    let mut in_header = false;
    let mut current_game: Option<String> = None;
    let mut current_serial: Option<String> = None;

    let name_re = Regex::new(r#"name\s+"([^"]+)""#).unwrap();
    let desc_re = Regex::new(r#"description\s+"([^"]+)""#).unwrap();
    let ver_re = Regex::new(r#"version\s+"?([^"\s)]+)"?"#).unwrap();
    let size_re = Regex::new(r#"size\s+(\d+)"#).unwrap();
    let crc_re = Regex::new(r#"crc\s+([0-9a-fA-F]{8})"#).unwrap();
    let md5_re = Regex::new(r#"md5\s+([0-9a-fA-F]{32})"#).unwrap();
    let sha1_re = Regex::new(r#"sha1\s+([0-9a-fA-F]{40})"#).unwrap();
    let serial_re = Regex::new(r#"serial\s+"([^"]+)""#).unwrap();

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
            if let Some(c) = name_re.captures(t) {
                name = c[1].to_string();
            }
            if let Some(c) = desc_re.captures(t) {
                description = c[1].to_string();
            }
            if let Some(c) = ver_re.captures(t) {
                version = c[1].to_string();
            }
        } else if let Some(ref mut g_name) = current_game {
            if t.starts_with("name ") && g_name.is_empty() {
                if let Some(c) = name_re.captures(t) {
                    *g_name = c[1].to_string();
                }
            } else if t.starts_with("serial ") {
                if let Some(c) = serial_re.captures(t) {
                    current_serial = Some(c[1].to_string());
                }
            } else if t.starts_with("rom ") || t.starts_with("disk ") {
                let rom_name = name_re
                    .captures(t)
                    .map(|c| c[1].to_string())
                    .unwrap_or_else(|| g_name.clone());
                let size = size_re.captures(t).and_then(|c| c[1].parse::<i64>().ok());
                let crc = crc_re.captures(t).map(|c| c[1].to_lowercase());
                let md5 = md5_re.captures(t).map(|c| c[1].to_lowercase());
                let sha1 = sha1_re.captures(t).map(|c| c[1].to_lowercase());
                let serial = serial_re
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
