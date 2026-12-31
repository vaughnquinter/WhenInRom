use crate::error::AppResult;
use crate::services::ports::providers::all_providers;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub mod providers;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortHashRequirement {
    pub sha1: Option<String>,
    pub md5: Option<String>,
    pub crc: Option<String>,
    pub n64_id: Option<String>,
    pub disc_serial: Option<String>,
    pub requirement_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ProviderPortEntry {
    pub project_name: String,
    pub kind: String, // "recomp" | "decomp" | "source_port"
    pub system_catalog_id: String,
    pub normalized_title_key: String,
    pub homepage_url: Option<String>,
    pub provider: String,
    pub installed_via: Option<String>,
    pub local_launch_path: Option<String>,
    pub hashes: Vec<PortHashRequirement>,
}

#[derive(Debug, Clone)]
pub struct MergedNativePort {
    pub project_name: String,
    pub kind: String,
    pub system_catalog_id: String,
    pub normalized_title_key: String,
    pub homepage_url: Option<String>,
    pub source_providers: Vec<String>,
    pub installed_via: Option<String>,
    pub local_launch_path: Option<String>,
    pub hashes: Vec<PortHashRequirement>,
}

#[derive(Debug, Clone)]
pub struct StoredNativePort {
    pub id: i64,
    pub system_catalog_id: Option<String>,
    pub normalized_title_key: String,
    pub installed_via: Option<String>,
    pub hashes: Vec<PortHashRequirement>,
}

#[derive(Debug, Clone)]
pub struct LocalGameForPortMatch {
    pub game_id: i64,
    pub system_catalog_id: Option<String>,
    pub name: String,
    pub status: String,
    pub crcs: Vec<String>,
    pub md5s: Vec<String>,
    pub sha1s: Vec<String>,
    pub serials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePortSourceView {
    pub id: i64,
    pub provider: String,
    pub display_name: String,
    pub enabled: bool,
    pub local_path: Option<String>,
    pub catalog_url: Option<String>,
    pub last_synced: Option<String>,
    pub detected_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePortSourceInput {
    pub provider: String,
    pub enabled: bool,
    pub local_path: Option<String>,
    pub catalog_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameNativePortView {
    pub port_id: i64,
    #[serde(default)]
    pub port_key: String,
    pub project_name: String,
    pub kind: String,
    pub status: String, // "installed_ready" | "rom_verified_ready" | "wrong_revision" | "rom_missing"
    pub homepage_url: Option<String>,
    pub source_providers: Vec<String>,
    pub installed_via: Option<String>,
    pub local_launch_path: Option<String>,
    #[serde(default)]
    pub custom_exe_path: Option<String>,
    #[serde(default)]
    pub custom_args: Option<String>,
    pub hashes: Vec<PortHashRequirement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortSyncSummary {
    pub sources_checked: usize,
    pub ports_total: usize,
    pub matched_games: usize,
    pub installed_ready: usize,
    pub rom_verified_ready: usize,
    pub warnings: Vec<String>,
}

pub trait NativePortProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn autodetect_local_path(&self) -> Option<PathBuf>;
    fn parse_local_install(&self, local_path: &Path) -> Vec<ProviderPortEntry>;
    fn parse_remote_catalog(&self, json: &str) -> AppResult<Vec<ProviderPortEntry>>;
    fn default_catalog_url(&self) -> Option<&'static str>;
}

pub fn provider_display_name(provider_id: &str) -> &'static str {
    for p in all_providers() {
        if p.provider_id() == provider_id {
            return p.display_name();
        }
    }
    match provider_id {
        "awesome_decomp_games" => "Awesome Decomp Games",
        "recomplauncher" => "RecompLauncher",
        "quiver" => "Quiver",
        "decompbuddy" => "DecompBuddy Catalog",
        "fallback_catalog" => "Built-in Verified Catalog",
        _ => "Custom Source",
    }
}

/// Maps upstream console/platform names to WhenInRom `DAT_CATALOG` IDs.
/// Returns an empty `Vec` for unrecognized or non-console platforms (e.g. PC, DOS, Switch, Android).
pub fn normalize_platform_to_catalog_ids(raw: &str) -> Vec<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Vec::new();
    }
    match lower.as_str() {
        "n64" | "nintendo 64" | "nintendo64" => vec!["n64"],
        "nes" | "famicom" | "nintendo entertainment system" => vec!["nes"],
        "fds" | "famicom disk system" | "family computer disk system" => vec!["fds"],
        "snes"
        | "sfc"
        | "super nintendo"
        | "super famicom"
        | "super nintendo entertainment system" => vec!["snes"],
        "gc" | "ngc" | "gamecube" | "nintendo gamecube" => vec!["gc"],
        "wii" | "nintendo wii" => vec!["wii"],
        "gb" | "game boy" | "gameboy" | "nintendo game boy" => vec!["gb"],
        "gbc" | "game boy color" | "gameboy color" | "nintendo game boy color" => vec!["gbc"],
        "gba" | "game boy advance" | "gameboy advance" | "nintendo game boy advance" => {
            vec!["gba"]
        }
        "ds" | "nds" | "nintendo ds" => vec!["nds"],
        "3ds" | "n3ds" | "nintendo 3ds" => vec!["3ds"],
        "vb" | "virtual boy" | "virtualboy" | "nintendo virtual boy" => vec!["virtualboy"],
        "ps1" | "psx" | "psone" | "playstation" | "sony playstation" => vec!["psx"],
        "ps2" | "playstation 2" | "sony playstation 2" => vec!["ps2"],
        "ps3" | "playstation 3" | "sony playstation 3" => vec!["ps3"],
        "psp" | "playstation portable" | "sony playstation portable" => vec!["psp"],
        "genesis"
        | "mega drive"
        | "megadrive"
        | "sega genesis"
        | "sega mega drive"
        | "sega mega drive - genesis" => vec!["genesis"],
        "sms" | "master system" | "sega master system" => vec!["mastersystem"],
        "master system/game gear" => vec!["mastersystem", "gamegear"],
        "gg" | "game gear" | "gamegear" | "sega game gear" => vec!["gamegear"],
        "sega cd" | "segacd" | "mega-cd" | "mega cd" => vec!["segacd"],
        "32x" | "sega 32x" | "sega32x" => vec!["sega32x"],
        "sega cd/32x" => vec!["segacd", "sega32x"],
        "saturn" | "sega saturn" => vec!["saturn"],
        "dreamcast" | "dc" | "sega dreamcast" => vec!["dreamcast"],
        "sg-1000" | "sg1000" => vec!["sg1000"],
        "xbox" | "og xbox" | "microsoft xbox" => vec!["xbox"],
        "xbox 360" | "xbox360" | "x360" | "microsoft xbox 360" => vec!["xbox360"],
        "atari 2600" | "atari2600" | "2600" => vec!["atari2600"],
        "atari 5200" | "atari5200" => vec!["atari5200"],
        "atari 7800" | "atari7800" => vec!["atari7800"],
        "atari 8-bit" | "atari8bit" => vec!["atari8bit"],
        "atari jaguar" | "jaguar" => vec!["jaguar"],
        "atari lynx" | "lynx" => vec!["lynx"],
        "atari st" | "atarist" => vec!["atarist"],
        "amiga" | "ami" | "commodore amiga" => vec!["amiga"],
        "commodore 64" | "commodore 64/8-bit" | "c64" => vec!["c64"],
        "cd-i" | "cdi" | "philips cd-i" => vec!["cdi"],
        "pc-98" | "pc-98/pc-88" | "pc98" => vec!["pc98"],
        "neo geo cd" | "neogeocd" => vec!["neogeocd"],
        "pce" | "pc engine" | "turbografx-16" | "turbografx 16" => vec!["pce"],
        "pcecd" | "pc engine cd" | "turbografx-cd" => vec!["pcecd"],
        "3do" => vec!["3do"],
        "colecovision" => vec!["colecovision"],
        "vectrex" => vec!["vectrex"],
        "wonderswan" => vec!["wonderswan"],
        "wonderswan color" => vec!["wonderswancolor"],
        "neo geo pocket" | "ngp" => vec!["ngp"],
        "neo geo pocket color" | "ngpc" => vec!["ngpc"],
        _ => crate::services::catalog::find_catalog_by_id(&lower)
            .map(|entry| vec![entry.id])
            .unwrap_or_default(),
    }
}

fn transliterate_latin_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        'ý' | 'ÿ' | 'Ý' => 'y',
        other => other,
    }
}

fn strip_title_suffixes(raw: &str) -> &str {
    let mut base = raw;
    if let Some(idx) = base.find(" # ") {
        base = &base[..idx];
    }
    if let Some(idx) = base.find(['(', '[']) {
        base = &base[..idx];
    }
    base.trim()
}

/// Normalizes a game/port title for native port matching:
/// - Strips parenthetical/bracketed tags and `" # ..."` suffixes
/// - Transliterates Latin accents and lowercases
/// - Strips No-Intro trailing articles and leading `"the "`, `"an "`, `"a "`
/// - Drops standalone `"and"` and converts standalone Roman numerals (`ii`..`ix`) to digits
pub fn normalize_port_title_key(raw: &str) -> String {
    let base = strip_title_suffixes(raw);
    let mut s: String = base
        .chars()
        .map(transliterate_latin_char)
        .flat_map(|c| c.to_lowercase())
        .collect();

    for art in [", the", ", an", ", a"] {
        let mid_dash = format!("{art} - ");
        if s.contains(&mid_dash) {
            s = s.replace(&mid_dash, " - ");
        }
        let mid_colon = format!("{art}: ");
        if s.contains(&mid_colon) {
            s = s.replace(&mid_colon, ": ");
        }
        if s.ends_with(art) {
            let new_len = s.len() - art.len();
            s.truncate(new_len);
        }
    }

    let trimmed = s.trim_start();
    let without_leading = trimmed
        .strip_prefix("the ")
        .or_else(|| trimmed.strip_prefix("an "))
        .or_else(|| trimmed.strip_prefix("a "))
        .unwrap_or(trimmed);

    let mut out = String::with_capacity(without_leading.len());
    for token in without_leading.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() || token == "and" {
            continue;
        }
        match token {
            "ii" => out.push('2'),
            "iii" => out.push('3'),
            "iv" => out.push('4'),
            "vi" => out.push('6'),
            "vii" => out.push('7'),
            "viii" => out.push('8'),
            "ix" => out.push('9'),
            other => out.push_str(other),
        }
    }
    out
}

/// Generates normalized lookup keys for a game title, including split keys for compound/bundle
/// releases such as `"Legend of Zelda, The - A Link to the Past & Four Swords (USA)"` or
/// `"Sonic & Knuckles + Sonic The Hedgehog 3"`.
pub fn generate_port_title_keys(raw: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut push_unique = |k: String| {
        if !k.is_empty() && !keys.contains(&k) {
            keys.push(k);
        }
    };

    push_unique(normalize_port_title_key(raw));

    let base = strip_title_suffixes(raw);
    if base.contains(" + ") {
        for part in base.split(" + ") {
            let k = normalize_port_title_key(part);
            if k.len() >= 6 {
                push_unique(k);
            }
        }
    }

    let split_sep = if let Some(pair) = base.split_once(" - ") {
        Some(pair)
    } else {
        base.split_once(": ")
    };

    if let Some((prefix, suffix)) = split_sep {
        if suffix.contains(" & ") || suffix.contains(" + ") {
            for part in suffix.split(" & ").flat_map(|s| s.split(" + ")) {
                let trimmed = part.trim();
                if !trimmed.is_empty() {
                    let combined = format!("{prefix} - {trimmed}");
                    let k = normalize_port_title_key(&combined);
                    if k.len() >= 6 {
                        push_unique(k);
                    }
                }
            }
        }
    }

    keys
}

fn canonical_homepage_key(url: &str) -> Option<String> {
    let trimmed = url.trim().to_ascii_lowercase();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(&trimmed);
    let without_www = without_scheme
        .strip_prefix("www.")
        .unwrap_or(without_scheme);
    let clean = without_www.trim_end_matches('/');
    let clean = clean.strip_suffix(".git").unwrap_or(clean);
    let clean = clean.trim_end_matches('/');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

/// Computes a stable natural key for a native port so IDs survive re-syncs.
pub fn compute_port_key(
    system_catalog_id: &str,
    normalized_title_key: &str,
    project_name: &str,
    homepage_url: Option<&str>,
) -> String {
    let sys = system_catalog_id.trim().to_ascii_lowercase();
    if let Some(url_key) = homepage_url.and_then(canonical_homepage_key) {
        format!("{sys}::url::{url_key}")
    } else {
        format!(
            "{sys}::title::{}::{}",
            normalized_title_key.trim().to_ascii_lowercase(),
            normalize_project_name_key(project_name)
        )
    }
}

impl MergedNativePort {
    pub fn port_key(&self) -> String {
        compute_port_key(
            &self.system_catalog_id,
            &self.normalized_title_key,
            &self.project_name,
            self.homepage_url.as_deref(),
        )
    }
}

/// Normalizes a project name for deduplication WITHOUT stripping parenthetical/bracketed
/// project identifiers (e.g. `"(MinishCapRecomp)"` vs `"(zelda-tmc-3ds)"`).
fn normalize_project_name_key(raw: &str) -> String {
    raw.chars()
        .map(transliterate_latin_char)
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn deduplicate_ports(entries: Vec<ProviderPortEntry>) -> Vec<MergedNativePort> {
    let mut merged: Vec<MergedNativePort> = Vec::new();
    let mut by_url: HashMap<(String, String), usize> = HashMap::new();
    let mut by_title_proj: HashMap<(String, String, String), usize> = HashMap::new();

    for entry in entries {
        let sys_lower = entry.system_catalog_id.to_ascii_lowercase();
        let proj_key = normalize_project_name_key(&entry.project_name);
        let entry_canonical_url = entry
            .homepage_url
            .as_deref()
            .and_then(canonical_homepage_key);
        let url_key = entry_canonical_url
            .as_ref()
            .map(|u| (sys_lower.clone(), u.clone()));
        let title_proj_key = (sys_lower, entry.normalized_title_key.clone(), proj_key);

        let existing_idx = url_key
            .as_ref()
            .and_then(|uk| by_url.get(uk).copied())
            .or_else(|| {
                by_title_proj
                    .get(&title_proj_key)
                    .copied()
                    .filter(|&idx| {
                        let existing_canonical_url = merged[idx]
                            .homepage_url
                            .as_deref()
                            .and_then(canonical_homepage_key);
                        match (&existing_canonical_url, &entry_canonical_url) {
                            (Some(a), Some(b)) => a == b,
                            _ => true,
                        }
                    })
            });

        if let Some(idx) = existing_idx {
            let existing = &mut merged[idx];
            if !existing.source_providers.contains(&entry.provider) {
                existing.source_providers.push(entry.provider);
            }
            if existing.homepage_url.is_none() {
                existing.homepage_url = entry.homepage_url;
            }
            if existing.installed_via.is_none() && entry.installed_via.is_some() {
                existing.installed_via = entry.installed_via;
                existing.local_launch_path = entry.local_launch_path;
            }
            let seen_hashes: HashSet<PortHashRequirement> =
                existing.hashes.iter().cloned().collect();
            for h in entry.hashes {
                if !seen_hashes.contains(&h) {
                    existing.hashes.push(h);
                }
            }
            if let Some(uk) = url_key {
                by_url.entry(uk).or_insert(idx);
            }
            by_title_proj.entry(title_proj_key).or_insert(idx);
        } else {
            let idx = merged.len();
            if let Some(uk) = url_key {
                by_url.insert(uk, idx);
            }
            by_title_proj.insert(title_proj_key, idx);
            merged.push(MergedNativePort {
                project_name: entry.project_name,
                kind: entry.kind,
                system_catalog_id: entry.system_catalog_id,
                normalized_title_key: entry.normalized_title_key,
                homepage_url: entry.homepage_url,
                source_providers: vec![entry.provider],
                installed_via: entry.installed_via,
                local_launch_path: entry.local_launch_path,
                hashes: entry.hashes,
            });
        }
    }

    merged
}

/// Computes the 4-state match table linking local games to native PC ports using O(1) hash maps:
/// 1. `installed_ready`
/// 2. `rom_verified_ready`
/// 3. `wrong_revision`
/// 4. `rom_missing`
pub fn match_games_to_ports(
    games: &[LocalGameForPortMatch],
    ports: &[StoredNativePort],
) -> Vec<(i64, i64, &'static str)> {
    let mut by_sys_title: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut by_sys_sha1: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut by_sys_md5: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut by_sys_crc: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut by_sys_serial: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut n64_ids_by_sys: HashMap<String, Vec<(String, usize)>> = HashMap::new();

    for (idx, p) in ports.iter().enumerate() {
        let sys_key = p
            .system_catalog_id
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        if sys_key.is_empty() {
            continue;
        }
        if !p.normalized_title_key.is_empty() {
            by_sys_title
                .entry((sys_key.clone(), p.normalized_title_key.clone()))
                .or_default()
                .push(idx);
            let renorm = normalize_port_title_key(&p.normalized_title_key);
            if !renorm.is_empty() && renorm != p.normalized_title_key {
                by_sys_title
                    .entry((sys_key.clone(), renorm))
                    .or_default()
                    .push(idx);
            }
        }
        for h in &p.hashes {
            if let Some(ref s) = h.sha1 {
                let norm = s.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    by_sys_sha1
                        .entry((sys_key.clone(), norm))
                        .or_default()
                        .push(idx);
                }
            }
            if let Some(ref m) = h.md5 {
                let norm = m.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    by_sys_md5
                        .entry((sys_key.clone(), norm))
                        .or_default()
                        .push(idx);
                }
            }
            if let Some(ref c) = h.crc {
                let norm = c.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    by_sys_crc
                        .entry((sys_key.clone(), norm))
                        .or_default()
                        .push(idx);
                }
            }
            if let Some(ref ser) = h.disc_serial {
                let norm = ser.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    by_sys_serial
                        .entry((sys_key.clone(), norm))
                        .or_default()
                        .push(idx);
                }
            }
            if let Some(ref n64) = h.n64_id {
                let norm = n64.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    n64_ids_by_sys
                        .entry(sys_key.clone())
                        .or_default()
                        .push((norm, idx));
                }
            }
        }
    }

    let mut matches = Vec::new();
    let mut hash_matched: HashSet<usize> = HashSet::new();
    let mut matched_indices: HashSet<usize> = HashSet::new();

    for game in games {
        let sys_key = game
            .system_catalog_id
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        if sys_key.is_empty() {
            continue;
        }

        hash_matched.clear();
        matched_indices.clear();

        for sha1 in &game.sha1s {
            let norm = sha1.trim().to_ascii_lowercase();
            if let Some(list) = by_sys_sha1.get(&(sys_key.clone(), norm)) {
                for &idx in list {
                    hash_matched.insert(idx);
                    matched_indices.insert(idx);
                }
            }
        }
        for md5 in &game.md5s {
            let norm = md5.trim().to_ascii_lowercase();
            if let Some(list) = by_sys_md5.get(&(sys_key.clone(), norm)) {
                for &idx in list {
                    hash_matched.insert(idx);
                    matched_indices.insert(idx);
                }
            }
        }
        for crc in &game.crcs {
            let norm = crc.trim().to_ascii_lowercase();
            if let Some(list) = by_sys_crc.get(&(sys_key.clone(), norm)) {
                for &idx in list {
                    hash_matched.insert(idx);
                    matched_indices.insert(idx);
                }
            }
        }
        for serial in &game.serials {
            let norm = serial.trim().to_ascii_lowercase();
            if let Some(list) = by_sys_serial.get(&(sys_key.clone(), norm.clone())) {
                for &idx in list {
                    hash_matched.insert(idx);
                    matched_indices.insert(idx);
                }
            }
            if let Some(n64_list) = n64_ids_by_sys.get(&sys_key) {
                for (n64_id, idx) in n64_list {
                    if norm.contains(n64_id) {
                        hash_matched.insert(*idx);
                        matched_indices.insert(*idx);
                    }
                }
            }
        }

        for key in generate_port_title_keys(&game.name) {
            if let Some(list) = by_sys_title.get(&(sys_key.clone(), key)) {
                for &idx in list {
                    matched_indices.insert(idx);
                }
            }
        }

        if matched_indices.is_empty() {
            continue;
        }

        let is_owned = game.status == "have" || game.status == "partial";
        let mut sorted_idxs: Vec<usize> = matched_indices.iter().copied().collect();
        sorted_idxs.sort_by_key(|&idx| ports[idx].id);

        for idx in sorted_idxs {
            let port = &ports[idx];
            let hash_match = hash_matched.contains(&idx);
            let status = if port.installed_via.is_some() {
                "installed_ready"
            } else if game.status == "have" && (hash_match || port.hashes.is_empty()) {
                "rom_verified_ready"
            } else if is_owned && !port.hashes.is_empty() && !hash_match {
                "wrong_revision"
            } else {
                "rom_missing"
            };
            matches.push((game.game_id, port.id, status));
        }
    }

    matches
}

pub fn norm_opt_lower(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
}

pub fn norm_opt_str(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(crate) fn norm_https_url(v: Option<&serde_json::Value>) -> Option<String> {
    norm_opt_str(v).filter(|s| s.starts_with("https://"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_catalog_parses_cleanly() {
        let provider = providers::fallback_catalog::FallbackCatalogProvider;
        let entries = provider.parse_local_install(Path::new("."));
        assert!(entries.len() >= 25);
        assert!(entries
            .iter()
            .any(|e| e.project_name.contains("Ship of Harkinian")));
        assert!(entries
            .iter()
            .any(|e| e.system_catalog_id == "gba" && e.project_name.contains("Pedestal")));
    }

    #[test]
    fn deduplicates_overlapping_providers_and_preserves_install() {
        let a = ProviderPortEntry {
            project_name: "Ship of Harkinian".to_string(),
            kind: "decomp".to_string(),
            system_catalog_id: "n64".to_string(),
            normalized_title_key: normalize_port_title_key("Legend of Zelda, The - Ocarina of Time"),
            homepage_url: Some("https://www.shipofharkinian.com/".to_string()),
            provider: "fallback_catalog".to_string(),
            installed_via: None,
            local_launch_path: None,
            hashes: vec![PortHashRequirement {
                sha1: Some("ad69c911".to_string()),
                md5: None,
                crc: None,
                n64_id: Some("NZLE".to_string()),
                disc_serial: None,
                requirement_label: Some("USA".to_string()),
            }],
        };
        let mut b = a.clone();
        b.provider = "recomplauncher".to_string();
        b.installed_via = Some("recomplauncher".to_string());
        b.local_launch_path = Some("C:\\Games\\soh.exe".to_string());

        let merged = deduplicate_ports(vec![a, b]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source_providers.len(), 2);
        assert_eq!(merged[0].installed_via.as_deref(), Some("recomplauncher"));
    }

    #[test]
    fn deduplicate_keeps_distinct_projects_for_same_game_with_different_urls() {
        let make = |name: &str, url: &str, provider: &str| ProviderPortEntry {
            project_name: name.to_string(),
            kind: "decomp".to_string(),
            system_catalog_id: "gba".to_string(),
            normalized_title_key: normalize_port_title_key("The Legend of Zelda: The Minish Cap"),
            homepage_url: Some(url.to_string()),
            provider: provider.to_string(),
            installed_via: None,
            local_launch_path: None,
            hashes: Vec::new(),
        };

        let merged = deduplicate_ports(vec![
            make(
                "The Legend of Zelda: The Minish Cap (MinishCapRecomp)",
                "https://github.com/mstan/MinishCapRecomp",
                "awesome_decomp_games",
            ),
            make(
                "The Legend of Zelda: The Minish Cap (zelda-tmc-3ds)",
                "https://github.com/EstebanPdN/zelda-tmc-3ds",
                "awesome_decomp_games",
            ),
            make(
                "The Legend of Zelda: The Minish Cap (tmc)",
                "https://github.com/MatheoVignaud/tmc",
                "decompbuddy",
            ),
            make(
                "The Legend of Zelda: The Minish Cap (tmc_macos)",
                "https://github.com/awkitsune/tmc_macos",
                "decompbuddy",
            ),
            make(
                "The Legend of Zelda: The Minish Cap",
                "https://github.com/mstan/MinishCapRecomp",
                "decompbuddy",
            ),
        ]);

        assert_eq!(merged.len(), 4);
        let recomp = merged
            .iter()
            .find(|p| p.homepage_url.as_deref() == Some("https://github.com/mstan/MinishCapRecomp"))
            .unwrap();
        assert_eq!(
            recomp.source_providers,
            vec!["awesome_decomp_games", "decompbuddy"]
        );
    }

    #[test]
    fn deduplicates_across_providers_by_canonical_github_url_preserving_hashes() {
        let fallback = ProviderPortEntry {
            project_name: "Zelda 64: Recompiled".to_string(),
            kind: "recomp".to_string(),
            system_catalog_id: "n64".to_string(),
            normalized_title_key: normalize_port_title_key("Legend of Zelda, The - Majora's Mask"),
            homepage_url: Some("https://github.com/Zelda64Recomp/Zelda64Recomp".to_string()),
            provider: "fallback_catalog".to_string(),
            installed_via: None,
            local_launch_path: None,
            hashes: vec![PortHashRequirement {
                sha1: Some("d6133ace5afaa0882cf214cf88daba39e266c078".to_string()),
                md5: None,
                crc: Some("b428d8a7".to_string()),
                n64_id: Some("NZSE".to_string()),
                disc_serial: None,
                requirement_label: Some("USA (v1.0)".to_string()),
            }],
        };
        let awesome = ProviderPortEntry {
            project_name: "The Legend of Zelda: Majora's Mask (Zelda64Recomp)".to_string(),
            kind: "recomp".to_string(),
            system_catalog_id: "n64".to_string(),
            normalized_title_key: normalize_port_title_key(
                "The Legend of Zelda: Majora's Mask (Zelda64Recomp)",
            ),
            homepage_url: Some("http://www.github.com/zelda64recomp/zelda64recomp.git/".to_string()),
            provider: "awesome_decomp_games".to_string(),
            installed_via: None,
            local_launch_path: None,
            hashes: Vec::new(),
        };

        let merged = deduplicate_ports(vec![fallback, awesome]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].source_providers,
            vec!["fallback_catalog", "awesome_decomp_games"]
        );
        assert_eq!(merged[0].hashes.len(), 1);
    }

    #[test]
    fn matches_all_four_native_port_states() {
        let games = vec![
            LocalGameForPortMatch {
                game_id: 1,
                system_catalog_id: Some("n64".to_string()),
                name: "Super Mario 64 (USA)".to_string(),
                status: "have".to_string(),
                crcs: vec!["3ce60709".to_string()],
                md5s: vec![],
                sha1s: vec!["9bef1128".to_string()],
                serials: vec![],
            },
            LocalGameForPortMatch {
                game_id: 2,
                system_catalog_id: Some("n64".to_string()),
                name: "Super Mario 64 (Japan)".to_string(),
                status: "have".to_string(),
                crcs: vec!["11111111".to_string()],
                md5s: vec![],
                sha1s: vec!["22222222".to_string()],
                serials: vec![],
            },
            LocalGameForPortMatch {
                game_id: 3,
                system_catalog_id: Some("n64".to_string()),
                name: "Super Mario 64 (Europe)".to_string(),
                status: "missing".to_string(),
                crcs: vec![],
                md5s: vec![],
                sha1s: vec![],
                serials: vec![],
            },
            LocalGameForPortMatch {
                game_id: 4,
                system_catalog_id: Some("ps2".to_string()),
                name: "Jak II (USA)".to_string(),
                status: "have".to_string(),
                crcs: vec![],
                md5s: vec![],
                sha1s: vec![],
                serials: vec!["SCUS-97265".to_string()],
            },
        ];

        let ports = vec![
            StoredNativePort {
                id: 10,
                system_catalog_id: Some("n64".to_string()),
                normalized_title_key: normalize_port_title_key("Super Mario 64"),
                installed_via: None,
                hashes: vec![PortHashRequirement {
                    sha1: Some("9bef1128".to_string()),
                    md5: None,
                    crc: Some("3ce60709".to_string()),
                    n64_id: None,
                    disc_serial: None,
                    requirement_label: Some("USA".to_string()),
                }],
            },
            StoredNativePort {
                id: 20,
                system_catalog_id: Some("ps2".to_string()),
                normalized_title_key: normalize_port_title_key("Jak II"),
                installed_via: Some("quiver".to_string()),
                hashes: vec![PortHashRequirement {
                    sha1: None,
                    md5: None,
                    crc: None,
                    n64_id: None,
                    disc_serial: Some("SCUS-97265".to_string()),
                    requirement_label: Some("USA".to_string()),
                }],
            },
        ];

        let matched = match_games_to_ports(&games, &ports);
        assert!(matched.contains(&(1, 10, "rom_verified_ready")));
        assert!(matched.contains(&(2, 10, "wrong_revision")));
        assert!(matched.contains(&(3, 10, "rom_missing")));
        assert!(matched.contains(&(4, 20, "installed_ready")));
    }

    #[test]
    fn matches_compound_and_roman_numeral_titles() {
        let games = vec![
            LocalGameForPortMatch {
                game_id: 100,
                system_catalog_id: Some("gba".to_string()),
                name: "Legend of Zelda, The - A Link to the Past & Four Swords (USA)".to_string(),
                status: "have".to_string(),
                crcs: vec!["8e91cd13".to_string()],
                md5s: vec![],
                sha1s: vec!["a272055abbbf6c26b0cd54c87395d01699589161".to_string()],
                serials: vec![],
            },
            LocalGameForPortMatch {
                game_id: 200,
                system_catalog_id: Some("ps2".to_string()),
                name: "Jak II (USA)".to_string(),
                status: "missing".to_string(),
                crcs: vec![],
                md5s: vec![],
                sha1s: vec![],
                serials: vec![],
            },
        ];

        let ports = vec![
            StoredNativePort {
                id: 1,
                system_catalog_id: Some("gba".to_string()),
                normalized_title_key: normalize_port_title_key(
                    "Legend of Zelda, The - A Link to the Past & Four Swords",
                ),
                installed_via: None,
                hashes: Vec::new(),
            },
            StoredNativePort {
                id: 2,
                system_catalog_id: Some("gba".to_string()),
                normalized_title_key: normalize_port_title_key("The Legend of Zelda: Four Swords"),
                installed_via: None,
                hashes: Vec::new(),
            },
            StoredNativePort {
                id: 3,
                system_catalog_id: Some("ps2".to_string()),
                normalized_title_key: normalize_port_title_key("Jak 2"),
                installed_via: None,
                hashes: Vec::new(),
            },
        ];

        let matched = match_games_to_ports(&games, &ports);
        assert!(matched.contains(&(100, 1, "rom_verified_ready")));
        assert!(matched.contains(&(100, 2, "rom_verified_ready")));
        assert!(matched.contains(&(200, 3, "rom_missing")));
        assert_eq!(
            normalize_port_title_key("Sonic & Knuckles"),
            normalize_port_title_key("Sonic and Knuckles")
        );
    }

    #[test]
    fn recomplauncher_parser_extracts_check_hashes_and_ids() {
        let json = r#"{
            "projects": [
                {
                    "name": "Star Fox 64: Recompiled",
                    "system": "n64",
                    "title": "Star Fox 64",
                    "url": "https://example.com/sf64",
                    "check": {
                        "sha1": "09f0d105f476b00efa5303a3ebc42e60a7753b7a",
                        "n64_id": "NFXE",
                        "ids": ["NFXE"]
                    }
                }
            ]
        }"#;
        let provider = providers::recomplauncher::RecompLauncherProvider;
        let entries = provider.parse_remote_catalog(json).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hashes.len(), 1);
        assert_eq!(entries[0].hashes[0].n64_id.as_deref(), Some("NFXE"));
    }

    #[test]
    fn awesome_decomp_parser_maps_platforms_and_filters_disassemblies() {
        let json = r#"{
            "games": [
                {
                    "title": "The Legend of Zelda: The Minish Cap (MinishCapRecomp)",
                    "platform": "GBA",
                    "type": "static-recomp",
                    "url": "https://github.com/mstan/MinishCapRecomp",
                    "releases": 5,
                    "link_ok": true,
                    "archived": false,
                    "ratings": { "playability": 4 }
                },
                {
                    "title": "Some Disassembly",
                    "platform": "GBA",
                    "type": "disassembly",
                    "url": "https://github.com/example/dasm",
                    "releases": 0,
                    "link_ok": true,
                    "ratings": { "playability": 3 }
                },
                {
                    "title": "Low Playability WIP",
                    "platform": "N64",
                    "type": "decompilation",
                    "url": "https://github.com/example/wip",
                    "releases": 0,
                    "link_ok": true,
                    "ratings": { "playability": 2 }
                },
                {
                    "title": "PC Native Game",
                    "platform": "PC",
                    "type": "source-port",
                    "url": "https://github.com/example/pc",
                    "releases": 10,
                    "link_ok": true,
                    "ratings": { "playability": 5 }
                },
                {
                    "title": "Dual Platform Title",
                    "platform": "Master System/Game Gear",
                    "type": "source-port",
                    "url": "https://github.com/example/dual",
                    "releases": 1,
                    "link_ok": true,
                    "ratings": { "playability": 4 }
                }
            ]
        }"#;
        let provider = providers::awesome_decomp::AwesomeDecompGamesProvider;
        let entries = provider.parse_remote_catalog(json).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].system_catalog_id, "gba");
        assert_eq!(entries[0].kind, "recomp");
        assert_eq!(entries[1].system_catalog_id, "mastersystem");
        assert_eq!(entries[2].system_catalog_id, "gamegear");
    }

    #[test]
    fn decompbuddy_finds_parser_maps_consoles_and_filters_non_pc() {
        let json = r#"{
            "updatedAt": "2026-12-01T00:00:00Z",
            "games": [
                {
                    "repo": "example/minish-pc",
                    "title": "The Legend of Zelda: The Minish Cap",
                    "console": "Game Boy Advance",
                    "platforms": ["Windows", "Linux"],
                    "notes": "Static recompilation port for PC"
                },
                {
                    "repo": "example/minish-3ds",
                    "title": "The Legend of Zelda: The Minish Cap",
                    "console": "Game Boy Advance",
                    "platforms": ["3DS"],
                    "notes": "3DS port"
                },
                {
                    "repo": "example/android-only",
                    "title": "Android Port",
                    "console": "PlayStation",
                    "platforms": ["Android"],
                    "notes": "Android only"
                },
                {
                    "repo": "example/switch-game",
                    "title": "Switch Port",
                    "console": "Nintendo Switch",
                    "platforms": ["Windows"],
                    "notes": "Not in DAT catalog"
                }
            ]
        }"#;
        let provider = providers::decompbuddy::DecompBuddyProvider;
        let entries = provider.parse_remote_catalog(json).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].project_name,
            "The Legend of Zelda: The Minish Cap (minish-pc)"
        );
        assert_eq!(entries[0].system_catalog_id, "gba");
        assert_eq!(entries[0].kind, "recomp");
        assert_eq!(
            entries[0].homepage_url.as_deref(),
            Some("https://github.com/example/minish-pc")
        );
    }
}
