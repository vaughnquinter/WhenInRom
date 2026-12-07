#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub system_name: &'static str,
    pub category: &'static str,
    pub dat_url: &'static str,
    pub file_name: &'static str,
    pub aliases: &'static [&'static str],
}

pub static DAT_CATALOG: &[CatalogEntry] = &[
    // Nintendo
    CatalogEntry {
        id: "nes",
        system_name: "Nintendo - Nintendo Entertainment System",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20Entertainment%20System.dat",
        file_name: "Nintendo - Nintendo Entertainment System.dat",
        aliases: &["nes", "fc", "famicom", "nintendo entertainment system", "nintendo - nintendo entertainment system"],
    },
    CatalogEntry {
        id: "fds",
        system_name: "Nintendo - Family Computer Disk System",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Family%20Computer%20Disk%20System.dat",
        file_name: "Nintendo - Family Computer Disk System.dat",
        aliases: &["fds", "famicom disk system", "family computer disk system"],
    },
    CatalogEntry {
        id: "snes",
        system_name: "Nintendo - Super Nintendo Entertainment System",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System.dat",
        file_name: "Nintendo - Super Nintendo Entertainment System.dat",
        aliases: &["snes", "sfc", "super nintendo", "super famicom", "super nintendo entertainment system", "nintendo - super nintendo entertainment system"],
    },
    CatalogEntry {
        id: "n64",
        system_name: "Nintendo - Nintendo 64",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%2064.dat",
        file_name: "Nintendo - Nintendo 64.dat",
        aliases: &["n64", "nintendo 64", "nintendo64", "nintendo - nintendo 64"],
    },
    CatalogEntry {
        id: "gc",
        system_name: "Nintendo - GameCube",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Nintendo%20-%20GameCube.dat",
        file_name: "Nintendo - GameCube.dat",
        aliases: &["gc", "ngc", "gamecube", "nintendo gamecube", "nintendo - gamecube"],
    },
    CatalogEntry {
        id: "wii",
        system_name: "Nintendo - Wii",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Nintendo%20-%20Wii.dat",
        file_name: "Nintendo - Wii.dat",
        aliases: &["wii", "nintendo wii", "nintendo - wii"],
    },
    CatalogEntry {
        id: "gb",
        system_name: "Nintendo - Game Boy",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy.dat",
        file_name: "Nintendo - Game Boy.dat",
        aliases: &["gb", "gameboy", "game boy", "nintendo - game boy"],
    },
    CatalogEntry {
        id: "gbc",
        system_name: "Nintendo - Game Boy Color",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Color.dat",
        file_name: "Nintendo - Game Boy Color.dat",
        aliases: &["gbc", "gameboy color", "game boy color", "nintendo - game boy color"],
    },
    CatalogEntry {
        id: "gba",
        system_name: "Nintendo - Game Boy Advance",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Advance.dat",
        file_name: "Nintendo - Game Boy Advance.dat",
        aliases: &["gba", "gameboy advance", "game boy advance", "nintendo - game boy advance"],
    },
    CatalogEntry {
        id: "nds",
        system_name: "Nintendo - Nintendo DS",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20DS.dat",
        file_name: "Nintendo - Nintendo DS.dat",
        aliases: &["nds", "ds", "nintendo ds", "nintendo - nintendo ds"],
    },
    CatalogEntry {
        id: "3ds",
        system_name: "Nintendo - Nintendo 3DS",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%203DS.dat",
        file_name: "Nintendo - Nintendo 3DS.dat",
        aliases: &["3ds", "n3ds", "nintendo 3ds", "nintendo - nintendo 3ds"],
    },
    CatalogEntry {
        id: "virtualboy",
        system_name: "Nintendo - Virtual Boy",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Virtual%20Boy.dat",
        file_name: "Nintendo - Virtual Boy.dat",
        aliases: &["vb", "virtualboy", "virtual boy", "nintendo - virtual boy"],
    },
    // Sony
    CatalogEntry {
        id: "psx",
        system_name: "Sony - PlayStation",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation.dat",
        file_name: "Sony - PlayStation.dat",
        aliases: &["psx", "ps1", "psone", "ps", "playstation", "sony playstation", "sony - playstation"],
    },
    CatalogEntry {
        id: "ps2",
        system_name: "Sony - PlayStation 2",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%202.dat",
        file_name: "Sony - PlayStation 2.dat",
        aliases: &["ps2", "playstation 2", "playstation2", "sony playstation 2", "sony - playstation 2"],
    },
    CatalogEntry {
        id: "ps3",
        system_name: "Sony - PlayStation 3",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%203.dat",
        file_name: "Sony - PlayStation 3.dat",
        aliases: &["ps3", "playstation 3", "playstation3", "sony - playstation 3"],
    },
    CatalogEntry {
        id: "psp",
        system_name: "Sony - PlayStation Portable",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%20Portable.dat",
        file_name: "Sony - PlayStation Portable.dat",
        aliases: &["psp", "playstation portable", "sony psp", "sony - playstation portable"],
    },
    // Sega
    CatalogEntry {
        id: "mastersystem",
        system_name: "Sega - Master System - Mark III",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Master%20System%20-%20Mark%20III.dat",
        file_name: "Sega - Master System - Mark III.dat",
        aliases: &["sms", "mastersystem", "master system", "sega master system", "sega - master system - mark iii"],
    },
    CatalogEntry {
        id: "genesis",
        system_name: "Sega - Mega Drive - Genesis",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Mega%20Drive%20-%20Genesis.dat",
        file_name: "Sega - Mega Drive - Genesis.dat",
        aliases: &["genesis", "megadrive", "mega drive", "md", "sega genesis", "sega mega drive", "sega - mega drive - genesis"],
    },
    CatalogEntry {
        id: "segacd",
        system_name: "Sega - Mega-CD - Sega CD",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Mega-CD%20-%20Sega%20CD.dat",
        file_name: "Sega - Mega-CD - Sega CD.dat",
        aliases: &["segacd", "sega cd", "megacd", "mega cd", "mega-cd", "sega - mega-cd - sega cd"],
    },
    CatalogEntry {
        id: "sega32x",
        system_name: "Sega - 32X",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%2032X.dat",
        file_name: "Sega - 32X.dat",
        aliases: &["32x", "sega32x", "sega 32x", "sega - 32x"],
    },
    CatalogEntry {
        id: "gamegear",
        system_name: "Sega - Game Gear",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Game%20Gear.dat",
        file_name: "Sega - Game Gear.dat",
        aliases: &["gg", "gamegear", "game gear", "sega game gear", "sega - game gear"],
    },
    CatalogEntry {
        id: "saturn",
        system_name: "Sega - Saturn",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Saturn.dat",
        file_name: "Sega - Saturn.dat",
        aliases: &["saturn", "sega saturn", "sega - saturn"],
    },
    CatalogEntry {
        id: "dreamcast",
        system_name: "Sega - Dreamcast",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Dreamcast.dat",
        file_name: "Sega - Dreamcast.dat",
        aliases: &["dc", "dreamcast", "sega dreamcast", "sega - dreamcast"],
    },
    CatalogEntry {
        id: "sg1000",
        system_name: "Sega - SG-1000",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20SG-1000.dat",
        file_name: "Sega - SG-1000.dat",
        aliases: &["sg1000", "sg-1000", "sega - sg-1000"],
    },
    // NEC
    CatalogEntry {
        id: "pce",
        system_name: "NEC - PC Engine - TurboGrafx 16",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/NEC%20-%20PC%20Engine%20-%20TurboGrafx%2016.dat",
        file_name: "NEC - PC Engine - TurboGrafx 16.dat",
        aliases: &["pce", "pcengine", "pc engine", "tg16", "turbografx16", "turbografx-16", "turbografx 16"],
    },
    CatalogEntry {
        id: "pcecd",
        system_name: "NEC - PC Engine CD - TurboGrafx-CD",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/NEC%20-%20PC%20Engine%20CD%20-%20TurboGrafx-CD.dat",
        file_name: "NEC - PC Engine CD - TurboGrafx-CD.dat",
        aliases: &["pcecd", "pce-cd", "tgcd", "tg-cd", "turbografx cd", "pc engine cd"],
    },
    // SNK & Bandai
    CatalogEntry {
        id: "ngp",
        system_name: "SNK - Neo Geo Pocket",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/SNK%20-%20Neo%20Geo%20Pocket.dat",
        file_name: "SNK - Neo Geo Pocket.dat",
        aliases: &["ngp", "neogeo pocket", "neo geo pocket"],
    },
    CatalogEntry {
        id: "ngpc",
        system_name: "SNK - Neo Geo Pocket Color",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/SNK%20-%20Neo%20Geo%20Pocket%20Color.dat",
        file_name: "SNK - Neo Geo Pocket Color.dat",
        aliases: &["ngpc", "neogeo pocket color", "neo geo pocket color"],
    },
    CatalogEntry {
        id: "neogeocd",
        system_name: "SNK - Neo Geo CD",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/SNK%20-%20Neo%20Geo%20CD.dat",
        file_name: "SNK - Neo Geo CD.dat",
        aliases: &["neogeocd", "neocd", "neo geo cd", "neo-geo cd"],
    },
    CatalogEntry {
        id: "wonderswan",
        system_name: "Bandai - WonderSwan",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Bandai%20-%20WonderSwan.dat",
        file_name: "Bandai - WonderSwan.dat",
        aliases: &["ws", "wonderswan", "bandai - wonderswan"],
    },
    CatalogEntry {
        id: "wonderswancolor",
        system_name: "Bandai - WonderSwan Color",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Bandai%20-%20WonderSwan%20Color.dat",
        file_name: "Bandai - WonderSwan Color.dat",
        aliases: &["wsc", "wonderswancolor", "wonderswan color", "bandai - wonderswan color"],
    },
    // Atari
    CatalogEntry {
        id: "atari2600",
        system_name: "Atari - 2600",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%202600.dat",
        file_name: "Atari - 2600.dat",
        aliases: &["atari2600", "2600", "a2600", "atari 2600", "atari - 2600"],
    },
    CatalogEntry {
        id: "atari5200",
        system_name: "Atari - 5200",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%205200.dat",
        file_name: "Atari - 5200.dat",
        aliases: &["atari5200", "5200", "a5200", "atari 5200", "atari - 5200"],
    },
    CatalogEntry {
        id: "atari7800",
        system_name: "Atari - 7800",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%207800.dat",
        file_name: "Atari - 7800.dat",
        aliases: &["atari7800", "7800", "a7800", "atari 7800", "atari - 7800"],
    },
    CatalogEntry {
        id: "lynx",
        system_name: "Atari - Lynx",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%20Lynx.dat",
        file_name: "Atari - Lynx.dat",
        aliases: &["lynx", "atarilynx", "atari lynx", "atari - lynx"],
    },
    CatalogEntry {
        id: "jaguar",
        system_name: "Atari - Jaguar",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%20Jaguar.dat",
        file_name: "Atari - Jaguar.dat",
        aliases: &["jaguar", "atarijaguar", "atari jaguar", "atari - jaguar"],
    },
    // Other consoles & computers
    CatalogEntry {
        id: "colecovision",
        system_name: "Coleco - ColecoVision",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Coleco%20-%20ColecoVision.dat",
        file_name: "Coleco - ColecoVision.dat",
        aliases: &["coleco", "colecovision", "coleco - colecovision"],
    },
    CatalogEntry {
        id: "vectrex",
        system_name: "GCE - Vectrex",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/GCE%20-%20Vectrex.dat",
        file_name: "GCE - Vectrex.dat",
        aliases: &["vectrex", "gce - vectrex"],
    },
    CatalogEntry {
        id: "3do",
        system_name: "The 3DO Company - 3DO",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/The%203DO%20Company%20-%203DO.dat",
        file_name: "The 3DO Company - 3DO.dat",
        aliases: &["3do", "panasonic 3do", "the 3do company - 3do"],
    },
    CatalogEntry {
        id: "xbox",
        system_name: "Microsoft - Xbox",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Microsoft%20-%20Xbox.dat",
        file_name: "Microsoft - Xbox.dat",
        aliases: &["xbox", "microsoft xbox", "microsoft - xbox"],
    },
    CatalogEntry {
        id: "xbox360",
        system_name: "Microsoft - Xbox 360",
        category: "Redump",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Microsoft%20-%20Xbox%20360.dat",
        file_name: "Microsoft - Xbox 360.dat",
        aliases: &["xbox360", "xbox 360", "x360", "microsoft - xbox 360"],
    },
    CatalogEntry {
        id: "c64",
        system_name: "Commodore - 64",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%2064.dat",
        file_name: "Commodore - 64.dat",
        aliases: &["c64", "commodore 64", "commodore - 64"],
    },
    CatalogEntry {
        id: "amiga",
        system_name: "Commodore - Amiga",
        category: "No-Intro",
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%20Amiga.dat",
        file_name: "Commodore - Amiga.dat",
        aliases: &["amiga", "commodore amiga", "commodore - amiga"],
    },
];

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn match_folder_to_catalog(folder_name: &str) -> Option<&'static CatalogEntry> {
    let lower = folder_name.trim().to_lowercase();
    let norm = normalize(folder_name);

    for entry in DAT_CATALOG {
        if entry.aliases.iter().any(|&a| a == lower) {
            return Some(entry);
        }
    }

    DAT_CATALOG.iter().find(|entry| {
        entry.aliases.iter().any(|&a| normalize(a) == norm)
            || normalize(entry.system_name) == norm
    })
}

pub fn find_catalog_by_system_name(name: &str) -> Option<&'static CatalogEntry> {
    let trimmed = name.trim();
    DAT_CATALOG
        .iter()
        .find(|entry| entry.system_name.eq_ignore_ascii_case(trimmed))
}

pub fn find_catalog_by_id(id: &str) -> Option<&'static CatalogEntry> {
    let trimmed = id.trim();
    DAT_CATALOG
        .iter()
        .find(|entry| entry.id.eq_ignore_ascii_case(trimmed))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalSystem {
    pub catalog_id: Option<&'static str>,
    pub display_name: String,
    pub canonical_key: String,
}

pub fn is_unofficial_dat(name: &str, file_name: &str) -> bool {
    let check = |s: &str| {
        let lower = s.trim().to_lowercase();
        lower.starts_with("unofficial -")
            || lower.starts_with("unofficial-")
            || lower.contains("(unofficial)")
    };
    check(name) || check(file_name)
}

fn normalize_separator_spacing(s: &str) -> String {
    if let Some((mfg, console)) = s.split_once(" - ") {
        let m = mfg.split_whitespace().collect::<Vec<_>>().join(" ");
        let c = console.split_whitespace().collect::<Vec<_>>().join(" ");
        if !m.is_empty() && !c.is_empty() {
            return format!("{} - {}", m, c);
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_strippable_dat_tag(tag_inner: &str) -> bool {
    let lower = tag_inner.trim().to_lowercase();
    if matches!(
        lower.as_str(),
        "no-intro"
            | "nointro"
            | "redump"
            | "tosec"
            | "parent-clone"
            | "1g1r"
            | "sample"
            | "combined"
            | "headered"
            | "headerless"
            | "encrypted"
            | "decrypted"
            | "retool"
    ) {
        return true;
    }
    // Date / version tags like 2026-11-17, 20261117, 2026-01, v1.2
    let is_date_like = !lower.is_empty()
        && lower
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c == '.' || c == '_');
    let is_version_like = lower.starts_with('v')
        && lower.len() > 1
        && lower[1..]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.');
    is_date_like || is_version_like
}

fn strip_dat_suffixes(raw: &str) -> String {
    let mut cur = raw.trim().to_string();
    loop {
        let trimmed = cur.trim_end();
        if !trimmed.ends_with(')') {
            break;
        }
        let Some(open_idx) = trimmed.rfind('(') else {
            break;
        };
        let inner = &trimmed[open_idx + 1..trimmed.len() - 1];
        if is_strippable_dat_tag(inner) {
            cur = trimmed[..open_idx].trim_end().to_string();
        } else {
            break;
        }
    }
    normalize_separator_spacing(&cur)
}

pub fn resolve_canonical_system(raw_name: &str) -> CanonicalSystem {
    let cleaned = strip_dat_suffixes(raw_name);
    let matched = match_folder_to_catalog(&cleaned).or_else(|| match_folder_to_catalog(raw_name));

    if let Some(entry) = matched {
        return CanonicalSystem {
            catalog_id: Some(entry.id),
            display_name: entry.system_name.to_string(),
            canonical_key: format!("catalog:{}", entry.id),
        };
    }

    let display_name = if cleaned.is_empty() {
        raw_name.trim().to_string()
    } else {
        cleaned
    };
    let norm = normalize(&display_name);
    let canonical_key = if norm.is_empty() {
        format!("custom:{}", display_name.to_lowercase())
    } else {
        format!("custom:{}", norm)
    };

    CanonicalSystem {
        catalog_id: None,
        display_name,
        canonical_key,
    }
}

pub fn split_manufacturer_and_console(system_name: &str) -> (String, String) {
    let trimmed = system_name.trim();
    if let Some((mfg, console)) = trimmed.split_once(" - ") {
        let m = mfg.trim();
        let c = console.trim();
        if !m.is_empty() && !c.is_empty() {
            return (m.to_string(), c.to_string());
        }
    }
    ("Other".to_string(), trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_catalog_aliases_and_suffixes() {
        let res = resolve_canonical_system("SNES (No-Intro) (2026-11-17)");
        assert_eq!(res.catalog_id, Some("snes"));
        assert_eq!(
            res.display_name,
            "Nintendo - Super Nintendo Entertainment System"
        );
        assert_eq!(res.canonical_key, "catalog:snes");

        let sample = resolve_canonical_system("Nintendo - Super Nintendo Entertainment System (Sample)");
        assert_eq!(sample.catalog_id, Some("snes"));
        assert_eq!(sample.canonical_key, "catalog:snes");

        let psx = resolve_canonical_system("Sony - PlayStation (Redump)");
        assert_eq!(psx.catalog_id, Some("psx"));
        assert_eq!(psx.display_name, "Sony - PlayStation");
    }

    #[test]
    fn canonicalizes_custom_systems_consistently() {
        let a = resolve_canonical_system("Sharp  -  X68000 (TOSEC)");
        let b = resolve_canonical_system("Sharp - X68000");
        assert_eq!(a.catalog_id, None);
        assert_eq!(a.display_name, "Sharp - X68000");
        assert_eq!(a.canonical_key, b.canonical_key);
    }

    #[test]
    fn detects_unofficial_dats() {
        assert!(is_unofficial_dat(
            "Unofficial - Nintendo - Game Boy Advance",
            "gba.dat"
        ));
        assert!(is_unofficial_dat(
            "Nintendo - Game Boy Advance (Unofficial)",
            "gba.dat"
        ));
        assert!(is_unofficial_dat(
            "Some System",
            "Unofficial - Sony - PlayStation Portable.dat"
        ));
        assert!(!is_unofficial_dat(
            "Nintendo - Game Boy Advance",
            "Nintendo - Game Boy Advance.dat"
        ));
    }
}
