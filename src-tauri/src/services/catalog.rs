#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub system_name: &'static str,
    pub category: &'static str,
    pub is_core: bool,
    pub dat_url: &'static str,
    pub fallback_url: Option<&'static str>,
    pub file_name: &'static str,
    pub media_slug: &'static str,
    pub ra_console_id: Option<i64>,
    pub aliases: &'static [&'static str],
}

pub static DAT_CATALOG: &[CatalogEntry] = &[
    // =========================================================================
    // CORE TIER (43 popular consoles — created in "Start Fresh" & bundled)
    // =========================================================================

    // Nintendo (12)
    CatalogEntry {
        id: "nes",
        system_name: "Nintendo - Nintendo Entertainment System",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20Entertainment%20System.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo Entertainment System.dat",
        media_slug: "Nintendo - Nintendo Entertainment System",
        ra_console_id: Some(7),
        aliases: &["nes", "fc", "famicom", "nintendo entertainment system", "nintendo - nintendo entertainment system"],
    },
    CatalogEntry {
        id: "fds",
        system_name: "Nintendo - Family Computer Disk System",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Family%20Computer%20Disk%20System.dat",
        fallback_url: None,
        file_name: "Nintendo - Family Computer Disk System.dat",
        media_slug: "Nintendo - Family Computer Disk System",
        ra_console_id: Some(81),
        aliases: &["fds", "famicom disk system", "family computer disk system"],
    },
    CatalogEntry {
        id: "snes",
        system_name: "Nintendo - Super Nintendo Entertainment System",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System.dat",
        fallback_url: None,
        file_name: "Nintendo - Super Nintendo Entertainment System.dat",
        media_slug: "Nintendo - Super Nintendo Entertainment System",
        ra_console_id: Some(3),
        aliases: &["snes", "sfc", "super nintendo", "super famicom", "super nintendo entertainment system", "nintendo - super nintendo entertainment system"],
    },
    CatalogEntry {
        id: "n64",
        system_name: "Nintendo - Nintendo 64",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%2064.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo 64.dat",
        media_slug: "Nintendo - Nintendo 64",
        ra_console_id: Some(2),
        aliases: &["n64", "nintendo 64", "nintendo64", "nintendo - nintendo 64"],
    },
    CatalogEntry {
        id: "gc",
        system_name: "Nintendo - GameCube",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/gc/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Nintendo%20-%20GameCube.dat"),
        file_name: "Nintendo - GameCube.dat",
        media_slug: "Nintendo - GameCube",
        ra_console_id: Some(16),
        aliases: &["gc", "ngc", "gamecube", "nintendo gamecube", "nintendo - gamecube"],
    },
    CatalogEntry {
        id: "wii",
        system_name: "Nintendo - Wii",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/wii/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Nintendo%20-%20Wii.dat"),
        file_name: "Nintendo - Wii.dat",
        media_slug: "Nintendo - Wii",
        ra_console_id: Some(19),
        aliases: &["wii", "nintendo wii", "nintendo - wii"],
    },
    CatalogEntry {
        id: "gb",
        system_name: "Nintendo - Game Boy",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy.dat",
        fallback_url: None,
        file_name: "Nintendo - Game Boy.dat",
        media_slug: "Nintendo - Game Boy",
        ra_console_id: Some(4),
        aliases: &["gb", "gameboy", "game boy", "nintendo - game boy"],
    },
    CatalogEntry {
        id: "gbc",
        system_name: "Nintendo - Game Boy Color",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Color.dat",
        fallback_url: None,
        file_name: "Nintendo - Game Boy Color.dat",
        media_slug: "Nintendo - Game Boy Color",
        ra_console_id: Some(6),
        aliases: &["gbc", "gameboy color", "game boy color", "nintendo - game boy color"],
    },
    CatalogEntry {
        id: "gba",
        system_name: "Nintendo - Game Boy Advance",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Advance.dat",
        fallback_url: None,
        file_name: "Nintendo - Game Boy Advance.dat",
        media_slug: "Nintendo - Game Boy Advance",
        ra_console_id: Some(5),
        aliases: &["gba", "gameboy advance", "game boy advance", "nintendo - game boy advance"],
    },
    CatalogEntry {
        id: "nds",
        system_name: "Nintendo - Nintendo DS",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20DS.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo DS.dat",
        media_slug: "Nintendo - Nintendo DS",
        ra_console_id: Some(18),
        aliases: &["nds", "ds", "nintendo ds", "nintendo - nintendo ds"],
    },
    CatalogEntry {
        id: "3ds",
        system_name: "Nintendo - Nintendo 3DS",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%203DS.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo 3DS.dat",
        media_slug: "Nintendo - Nintendo 3DS",
        ra_console_id: Some(62),
        aliases: &["3ds", "n3ds", "nintendo 3ds", "nintendo - nintendo 3ds"],
    },
    CatalogEntry {
        id: "virtualboy",
        system_name: "Nintendo - Virtual Boy",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Virtual%20Boy.dat",
        fallback_url: None,
        file_name: "Nintendo - Virtual Boy.dat",
        media_slug: "Nintendo - Virtual Boy",
        ra_console_id: Some(28),
        aliases: &["vb", "virtualboy", "virtual boy", "nintendo - virtual boy"],
    },

    // Sony (4)
    CatalogEntry {
        id: "psx",
        system_name: "Sony - PlayStation",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/psx/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation.dat"),
        file_name: "Sony - PlayStation.dat",
        media_slug: "Sony - PlayStation",
        ra_console_id: Some(12),
        aliases: &["psx", "ps1", "psone", "ps", "playstation", "sony playstation", "sony - playstation"],
    },
    CatalogEntry {
        id: "ps2",
        system_name: "Sony - PlayStation 2",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/ps2/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%202.dat"),
        file_name: "Sony - PlayStation 2.dat",
        media_slug: "Sony - PlayStation 2",
        ra_console_id: Some(21),
        aliases: &["ps2", "playstation 2", "playstation2", "sony playstation 2", "sony - playstation 2"],
    },
    CatalogEntry {
        id: "ps3",
        system_name: "Sony - PlayStation 3",
        category: "Redump",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%203.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation 3.dat",
        media_slug: "Sony - PlayStation 3",
        ra_console_id: None,
        aliases: &["ps3", "playstation 3", "playstation3", "sony - playstation 3"],
    },
    CatalogEntry {
        id: "psp",
        system_name: "Sony - PlayStation Portable",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/psp/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%20Portable.dat"),
        file_name: "Sony - PlayStation Portable.dat",
        media_slug: "Sony - PlayStation Portable",
        ra_console_id: Some(41),
        aliases: &["psp", "playstation portable", "sony psp", "sony - playstation portable"],
    },

    // Sega (8)
    CatalogEntry {
        id: "mastersystem",
        system_name: "Sega - Master System - Mark III",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Master%20System%20-%20Mark%20III.dat",
        fallback_url: None,
        file_name: "Sega - Master System - Mark III.dat",
        media_slug: "Sega - Master System - Mark III",
        ra_console_id: Some(11),
        aliases: &["sms", "mastersystem", "master system", "sega master system", "sega - master system - mark iii"],
    },
    CatalogEntry {
        id: "genesis",
        system_name: "Sega - Mega Drive - Genesis",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Mega%20Drive%20-%20Genesis.dat",
        fallback_url: None,
        file_name: "Sega - Mega Drive - Genesis.dat",
        media_slug: "Sega - Mega Drive - Genesis",
        ra_console_id: Some(1),
        aliases: &["genesis", "megadrive", "mega drive", "md", "sega genesis", "sega mega drive", "sega - mega drive - genesis"],
    },
    CatalogEntry {
        id: "segacd",
        system_name: "Sega - Mega-CD - Sega CD",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/mcd/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Mega-CD%20-%20Sega%20CD.dat"),
        file_name: "Sega - Mega-CD - Sega CD.dat",
        media_slug: "Sega - Mega-CD - Sega CD",
        ra_console_id: Some(9),
        aliases: &["segacd", "sega cd", "megacd", "mega cd", "mega-cd", "sega - mega-cd - sega cd"],
    },
    CatalogEntry {
        id: "sega32x",
        system_name: "Sega - 32X",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%2032X.dat",
        fallback_url: None,
        file_name: "Sega - 32X.dat",
        media_slug: "Sega - 32X",
        ra_console_id: Some(10),
        aliases: &["32x", "sega32x", "sega 32x", "sega - 32x"],
    },
    CatalogEntry {
        id: "gamegear",
        system_name: "Sega - Game Gear",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Game%20Gear.dat",
        fallback_url: None,
        file_name: "Sega - Game Gear.dat",
        media_slug: "Sega - Game Gear",
        ra_console_id: Some(15),
        aliases: &["gg", "gamegear", "game gear", "sega game gear", "sega - game gear"],
    },
    CatalogEntry {
        id: "saturn",
        system_name: "Sega - Saturn",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/ss/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Saturn.dat"),
        file_name: "Sega - Saturn.dat",
        media_slug: "Sega - Saturn",
        ra_console_id: Some(39),
        aliases: &["saturn", "sega saturn", "sega - saturn"],
    },
    CatalogEntry {
        id: "dreamcast",
        system_name: "Sega - Dreamcast",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/dc/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Dreamcast.dat"),
        file_name: "Sega - Dreamcast.dat",
        media_slug: "Sega - Dreamcast",
        ra_console_id: Some(40),
        aliases: &["dc", "dreamcast", "sega dreamcast", "sega - dreamcast"],
    },
    CatalogEntry {
        id: "sg1000",
        system_name: "Sega - SG-1000",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20SG-1000.dat",
        fallback_url: None,
        file_name: "Sega - SG-1000.dat",
        media_slug: "Sega - SG-1000",
        ra_console_id: Some(33),
        aliases: &["sg1000", "sg-1000", "sega - sg-1000"],
    },

    // NEC (2)
    CatalogEntry {
        id: "pce",
        system_name: "NEC - PC Engine - TurboGrafx 16",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/NEC%20-%20PC%20Engine%20-%20TurboGrafx%2016.dat",
        fallback_url: None,
        file_name: "NEC - PC Engine - TurboGrafx 16.dat",
        media_slug: "NEC - PC Engine - TurboGrafx 16",
        ra_console_id: Some(8),
        aliases: &["pce", "pcengine", "pc engine", "tg16", "turbografx16", "turbografx-16", "turbografx 16"],
    },
    CatalogEntry {
        id: "pcecd",
        system_name: "NEC - PC Engine CD - TurboGrafx-CD",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/pce/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/NEC%20-%20PC%20Engine%20CD%20-%20TurboGrafx-CD.dat"),
        file_name: "NEC - PC Engine CD - TurboGrafx-CD.dat",
        media_slug: "NEC - PC Engine CD - TurboGrafx-CD",
        ra_console_id: Some(76),
        aliases: &["pcecd", "pce-cd", "tgcd", "tg-cd", "turbografx cd", "pc engine cd"],
    },

    // SNK & Bandai (5)
    CatalogEntry {
        id: "ngp",
        system_name: "SNK - Neo Geo Pocket",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/SNK%20-%20Neo%20Geo%20Pocket.dat",
        fallback_url: None,
        file_name: "SNK - Neo Geo Pocket.dat",
        media_slug: "SNK - Neo Geo Pocket",
        ra_console_id: Some(14),
        aliases: &["ngp", "neogeo pocket", "neo geo pocket"],
    },
    CatalogEntry {
        id: "ngpc",
        system_name: "SNK - Neo Geo Pocket Color",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/SNK%20-%20Neo%20Geo%20Pocket%20Color.dat",
        fallback_url: None,
        file_name: "SNK - Neo Geo Pocket Color.dat",
        media_slug: "SNK - Neo Geo Pocket Color",
        ra_console_id: Some(14),
        aliases: &["ngpc", "neogeo pocket color", "neo geo pocket color"],
    },
    CatalogEntry {
        id: "neogeocd",
        system_name: "SNK - Neo Geo CD",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/ngcd/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/SNK%20-%20Neo%20Geo%20CD.dat"),
        file_name: "SNK - Neo Geo CD.dat",
        media_slug: "SNK - Neo Geo CD",
        ra_console_id: Some(56),
        aliases: &["neogeocd", "neocd", "neo geo cd", "neo-geo cd"],
    },
    CatalogEntry {
        id: "wonderswan",
        system_name: "Bandai - WonderSwan",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Bandai%20-%20WonderSwan.dat",
        fallback_url: None,
        file_name: "Bandai - WonderSwan.dat",
        media_slug: "Bandai - WonderSwan",
        ra_console_id: Some(53),
        aliases: &["ws", "wonderswan", "bandai - wonderswan"],
    },
    CatalogEntry {
        id: "wonderswancolor",
        system_name: "Bandai - WonderSwan Color",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Bandai%20-%20WonderSwan%20Color.dat",
        fallback_url: None,
        file_name: "Bandai - WonderSwan Color.dat",
        media_slug: "Bandai - WonderSwan Color",
        ra_console_id: Some(53),
        aliases: &["wsc", "wonderswancolor", "wonderswan color", "bandai - wonderswan color"],
    },

    // Atari (5)
    CatalogEntry {
        id: "atari2600",
        system_name: "Atari - 2600",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%202600.dat",
        fallback_url: None,
        file_name: "Atari - 2600.dat",
        media_slug: "Atari - 2600",
        ra_console_id: Some(25),
        aliases: &["atari2600", "2600", "a2600", "atari 2600", "atari - 2600"],
    },
    CatalogEntry {
        id: "atari5200",
        system_name: "Atari - 5200",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%205200.dat",
        fallback_url: None,
        file_name: "Atari - 5200.dat",
        media_slug: "Atari - 5200",
        ra_console_id: Some(50),
        aliases: &["atari5200", "5200", "a5200", "atari 5200", "atari - 5200"],
    },
    CatalogEntry {
        id: "atari7800",
        system_name: "Atari - 7800",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%207800.dat",
        fallback_url: None,
        file_name: "Atari - 7800.dat",
        media_slug: "Atari - 7800",
        ra_console_id: Some(51),
        aliases: &["atari7800", "7800", "a7800", "atari 7800", "atari - 7800"],
    },
    CatalogEntry {
        id: "lynx",
        system_name: "Atari - Lynx",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%20Lynx.dat",
        fallback_url: None,
        file_name: "Atari - Lynx.dat",
        media_slug: "Atari - Lynx",
        ra_console_id: Some(13),
        aliases: &["lynx", "atarilynx", "atari lynx", "atari - lynx"],
    },
    CatalogEntry {
        id: "jaguar",
        system_name: "Atari - Jaguar",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%20Jaguar.dat",
        fallback_url: None,
        file_name: "Atari - Jaguar.dat",
        media_slug: "Atari - Jaguar",
        ra_console_id: Some(17),
        aliases: &["jaguar", "atarijaguar", "atari jaguar", "atari - jaguar"],
    },

    // Other Core (7)
    CatalogEntry {
        id: "colecovision",
        system_name: "Coleco - ColecoVision",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Coleco%20-%20ColecoVision.dat",
        fallback_url: None,
        file_name: "Coleco - ColecoVision.dat",
        media_slug: "Coleco - ColecoVision",
        ra_console_id: Some(44),
        aliases: &["coleco", "colecovision", "coleco - colecovision"],
    },
    CatalogEntry {
        id: "vectrex",
        system_name: "GCE - Vectrex",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/GCE%20-%20Vectrex.dat",
        fallback_url: None,
        file_name: "GCE - Vectrex.dat",
        media_slug: "GCE - Vectrex",
        ra_console_id: Some(46),
        aliases: &["vectrex", "gce - vectrex"],
    },
    CatalogEntry {
        id: "3do",
        system_name: "The 3DO Company - 3DO",
        category: "Redump",
        is_core: true,
        dat_url: "http://redump.org/datfile/3do/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/The%203DO%20Company%20-%203DO.dat"),
        file_name: "The 3DO Company - 3DO.dat",
        media_slug: "The 3DO Company - 3DO",
        ra_console_id: Some(43),
        aliases: &["3do", "panasonic 3do", "the 3do company - 3do"],
    },
    CatalogEntry {
        id: "xbox",
        system_name: "Microsoft - Xbox",
        category: "Redump",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Microsoft%20-%20Xbox.dat",
        fallback_url: None,
        file_name: "Microsoft - Xbox.dat",
        media_slug: "Microsoft - Xbox",
        ra_console_id: None,
        aliases: &["xbox", "microsoft xbox", "microsoft - xbox"],
    },
    CatalogEntry {
        id: "xbox360",
        system_name: "Microsoft - Xbox 360",
        category: "Redump",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Microsoft%20-%20Xbox%20360.dat",
        fallback_url: None,
        file_name: "Microsoft - Xbox 360.dat",
        media_slug: "Microsoft - Xbox 360",
        ra_console_id: None,
        aliases: &["xbox360", "xbox 360", "x360", "microsoft - xbox 360"],
    },
    CatalogEntry {
        id: "c64",
        system_name: "Commodore - 64",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%2064.dat",
        fallback_url: None,
        file_name: "Commodore - 64.dat",
        media_slug: "Commodore - 64",
        ra_console_id: Some(30),
        aliases: &["c64", "commodore 64", "commodore - 64"],
    },
    CatalogEntry {
        id: "amiga",
        system_name: "Commodore - Amiga",
        category: "No-Intro",
        is_core: true,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%20Amiga.dat",
        fallback_url: None,
        file_name: "Commodore - Amiga.dat",
        media_slug: "Commodore - Amiga",
        ra_console_id: Some(35),
        aliases: &["amiga", "commodore amiga", "commodore - amiga"],
    },

    // =========================================================================
    // EXTENDED TIER (69 on-demand Libretro-DB No-Intro & Redump systems)
    // =========================================================================

    // Redump Extended (9)
    CatalogEntry {
        id: "jaguarcd",
        system_name: "Atari - Jaguar CD Interactive Multimedia System",
        category: "Redump",
        is_core: false,
        dat_url: "http://redump.org/datfile/ajcd/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Atari%20-%20Jaguar%20CD.dat"),
        file_name: "Atari - Jaguar CD.dat",
        media_slug: "Atari - Jaguar CD Interactive Multimedia System",
        ra_console_id: Some(77),
        aliases: &["jaguarcd", "jaguar cd", "atari jaguar cd", "ajcd"],
    },
    CatalogEntry {
        id: "cd32",
        system_name: "Commodore - CD32",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Commodore%20-%20CD32.dat",
        fallback_url: None,
        file_name: "Commodore - CD32.dat",
        media_slug: "Commodore - CD32",
        ra_console_id: None,
        aliases: &["cd32", "amigacd32", "amiga cd32", "commodore cd32"],
    },
    CatalogEntry {
        id: "cdtv",
        system_name: "Commodore - CDTV",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Commodore%20-%20CDTV.dat",
        fallback_url: None,
        file_name: "Commodore - CDTV.dat",
        media_slug: "Commodore - CDTV",
        ra_console_id: None,
        aliases: &["cdtv", "commodore cdtv"],
    },
    CatalogEntry {
        id: "fmtowns",
        system_name: "Fujitsu - FM Towns",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Fujitsu%20-%20FM%20Towns.dat",
        fallback_url: None,
        file_name: "Fujitsu - FM Towns.dat",
        media_slug: "Fujitsu - FM Towns",
        ra_console_id: None,
        aliases: &["fmtowns", "fm towns", "fujitsu fm towns"],
    },
    CatalogEntry {
        id: "pc98",
        system_name: "NEC - PC-98",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/NEC%20-%20PC-98.dat",
        fallback_url: None,
        file_name: "NEC - PC-98.dat",
        media_slug: "NEC - PC-98",
        ra_console_id: None,
        aliases: &["pc98", "pc-98", "nec pc-98"],
    },
    CatalogEntry {
        id: "pcfx",
        system_name: "NEC - PC-FX",
        category: "Redump",
        is_core: false,
        dat_url: "http://redump.org/datfile/pcfx/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/NEC%20-%20PC-FX.dat"),
        file_name: "NEC - PC-FX.dat",
        media_slug: "NEC - PC-FX",
        ra_console_id: Some(49),
        aliases: &["pcfx", "pc-fx", "nec pc-fx"],
    },
    CatalogEntry {
        id: "cdi",
        system_name: "Philips - CD-i",
        category: "Redump",
        is_core: false,
        dat_url: "http://redump.org/datfile/cdi/",
        fallback_url: Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Philips%20-%20CD-i.dat"),
        file_name: "Philips - CD-i.dat",
        media_slug: "Philips - CD-i",
        ra_console_id: Some(42),
        aliases: &["cdi", "cd-i", "philips cd-i"],
    },
    CatalogEntry {
        id: "naomi",
        system_name: "Sega - Naomi",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Naomi.dat",
        fallback_url: None,
        file_name: "Sega - Naomi.dat",
        media_slug: "Sega - Naomi",
        ra_console_id: None,
        aliases: &["naomi", "sega naomi"],
    },
    CatalogEntry {
        id: "naomi2",
        system_name: "Sega - Naomi 2",
        category: "Redump",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sega%20-%20Naomi%202.dat",
        fallback_url: None,
        file_name: "Sega - Naomi 2.dat",
        media_slug: "Sega - Naomi 2",
        ra_console_id: None,
        aliases: &["naomi2", "naomi 2", "sega naomi 2"],
    },

    // No-Intro Extended (60)
    CatalogEntry {
        id: "arduboy",
        system_name: "Arduboy Inc - Arduboy",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Arduboy%20Inc%20-%20Arduboy.dat",
        fallback_url: None,
        file_name: "Arduboy Inc - Arduboy.dat",
        media_slug: "Arduboy Inc - Arduboy",
        ra_console_id: Some(71),
        aliases: &["arduboy"],
    },
    CatalogEntry {
        id: "atari8bit",
        system_name: "Atari - 8-bit Family",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%208-bit%20Family.dat",
        fallback_url: None,
        file_name: "Atari - 8-bit Family.dat",
        media_slug: "Atari - 8-bit Family",
        ra_console_id: None,
        aliases: &["atari8bit", "atari 800", "atari800", "atari 8-bit"],
    },
    CatalogEntry {
        id: "atarist",
        system_name: "Atari - ST",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Atari%20-%20ST.dat",
        fallback_url: None,
        file_name: "Atari - ST.dat",
        media_slug: "Atari - ST",
        ra_console_id: Some(36),
        aliases: &["atarist", "atari st"],
    },
    CatalogEntry {
        id: "pocketchallengev2",
        system_name: "Benesse - Pocket Challenge V2",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Benesse%20-%20Pocket%20Challenge%20V2.dat",
        fallback_url: None,
        file_name: "Benesse - Pocket Challenge V2.dat",
        media_slug: "Benesse - Pocket Challenge V2",
        ra_console_id: None,
        aliases: &["pocketchallengev2", "pocket challenge v2"],
    },
    CatalogEntry {
        id: "loopy",
        system_name: "Casio - Loopy",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Casio%20-%20Loopy.dat",
        fallback_url: None,
        file_name: "Casio - Loopy.dat",
        media_slug: "Casio - Loopy",
        ra_console_id: None,
        aliases: &["loopy", "casio loopy"],
    },
    CatalogEntry {
        id: "pv1000",
        system_name: "Casio - PV-1000",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Casio%20-%20PV-1000.dat",
        fallback_url: None,
        file_name: "Casio - PV-1000.dat",
        media_slug: "Casio - PV-1000",
        ra_console_id: None,
        aliases: &["pv1000", "pv-1000", "casio pv-1000"],
    },
    CatalogEntry {
        id: "plus4",
        system_name: "Commodore - Plus-4",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%20Plus-4.dat",
        fallback_url: None,
        file_name: "Commodore - Plus-4.dat",
        media_slug: "Commodore - Plus-4",
        ra_console_id: None,
        aliases: &["plus4", "c16", "commodore plus 4", "commodore plus-4"],
    },
    CatalogEntry {
        id: "vic20",
        system_name: "Commodore - VIC-20",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Commodore%20-%20VIC-20.dat",
        fallback_url: None,
        file_name: "Commodore - VIC-20.dat",
        media_slug: "Commodore - VIC-20",
        ra_console_id: Some(34),
        aliases: &["vic20", "vic-20", "commodore vic-20"],
    },
    CatalogEntry {
        id: "arcadia2001",
        system_name: "Emerson - Arcadia 2001",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Emerson%20-%20Arcadia%202001.dat",
        fallback_url: None,
        file_name: "Emerson - Arcadia 2001.dat",
        media_slug: "Emerson - Arcadia 2001",
        ra_console_id: Some(73),
        aliases: &["arcadia2001", "arcadia 2001"],
    },
    CatalogEntry {
        id: "adventurevision",
        system_name: "Entex - Adventure Vision",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Entex%20-%20Adventure%20Vision.dat",
        fallback_url: None,
        file_name: "Entex - Adventure Vision.dat",
        media_slug: "Entex - Adventure Vision",
        ra_console_id: None,
        aliases: &["adventurevision", "adventure vision"],
    },
    CatalogEntry {
        id: "supercassettevision",
        system_name: "Epoch - Super Cassette Vision",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Epoch%20-%20Super%20Cassette%20Vision.dat",
        fallback_url: None,
        file_name: "Epoch - Super Cassette Vision.dat",
        media_slug: "Epoch - Super Cassette Vision",
        ra_console_id: None,
        aliases: &["scv", "supercassettevision", "super cassette vision"],
    },
    CatalogEntry {
        id: "channelf",
        system_name: "Fairchild - Channel F",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Fairchild%20-%20Channel%20F.dat",
        fallback_url: None,
        file_name: "Fairchild - Channel F.dat",
        media_slug: "Fairchild - Channel F",
        ra_console_id: Some(57),
        aliases: &["channelf", "channel f", "fairchild channel f"],
    },
    CatalogEntry {
        id: "superacan",
        system_name: "Funtech - Super Acan",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Funtech%20-%20Super%20Acan.dat",
        fallback_url: None,
        file_name: "Funtech - Super Acan.dat",
        media_slug: "Funtech - Super Acan",
        ra_console_id: None,
        aliases: &["superacan", "super acan", "supracan"],
    },
    CatalogEntry {
        id: "gp32",
        system_name: "GamePark - GP32",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/GamePark%20-%20GP32.dat",
        fallback_url: None,
        file_name: "GamePark - GP32.dat",
        media_slug: "GamePark - GP32",
        ra_console_id: None,
        aliases: &["gp32", "gamepark gp32"],
    },
    CatalogEntry {
        id: "gamemaster",
        system_name: "Hartung - Game Master",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Hartung%20-%20Game%20Master.dat",
        fallback_url: None,
        file_name: "Hartung - Game Master.dat",
        media_slug: "Hartung - Game Master",
        ra_console_id: None,
        aliases: &["gamemaster", "game master", "hartung game master"],
    },
    CatalogEntry {
        id: "vc4000",
        system_name: "Interton - VC 4000",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Interton%20-%20VC%204000.dat",
        fallback_url: None,
        file_name: "Interton - VC 4000.dat",
        media_slug: "Interton - VC 4000",
        ra_console_id: Some(74),
        aliases: &["vc4000", "vc 4000", "interton vc 4000"],
    },
    CatalogEntry {
        id: "picno",
        system_name: "Konami - Picno",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Konami%20-%20Picno.dat",
        fallback_url: None,
        file_name: "Konami - Picno.dat",
        media_slug: "Konami - Picno",
        ra_console_id: None,
        aliases: &["picno", "konami picno"],
    },
    CatalogEntry {
        id: "leappad",
        system_name: "LeapFrog - LeapPad",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/LeapFrog%20-%20LeapPad.dat",
        fallback_url: None,
        file_name: "LeapFrog - LeapPad.dat",
        media_slug: "LeapFrog - LeapPad",
        ra_console_id: None,
        aliases: &["leappad", "leapfrog leappad"],
    },
    CatalogEntry {
        id: "leapster",
        system_name: "LeapFrog - Leapster Learning Game System",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/LeapFrog%20-%20Leapster%20Learning%20Game%20System.dat",
        fallback_url: None,
        file_name: "LeapFrog - Leapster Learning Game System.dat",
        media_slug: "LeapFrog - Leapster Learning Game System",
        ra_console_id: None,
        aliases: &["leapster", "leapfrog leapster"],
    },
    CatalogEntry {
        id: "odyssey2",
        system_name: "Magnavox - Odyssey2",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Magnavox%20-%20Odyssey2.dat",
        fallback_url: None,
        file_name: "Magnavox - Odyssey2.dat",
        media_slug: "Magnavox - Odyssey2",
        ra_console_id: Some(23),
        aliases: &["odyssey2", "o2", "magnavox odyssey 2", "odyssey 2"],
    },
    CatalogEntry {
        id: "intellivision",
        system_name: "Mattel - Intellivision",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Mattel%20-%20Intellivision.dat",
        fallback_url: None,
        file_name: "Mattel - Intellivision.dat",
        media_slug: "Mattel - Intellivision",
        ra_console_id: Some(45),
        aliases: &["intellivision", "mattel intellivision", "intv"],
    },
    CatalogEntry {
        id: "msx",
        system_name: "Microsoft - MSX",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Microsoft%20-%20MSX.dat",
        fallback_url: None,
        file_name: "Microsoft - MSX.dat",
        media_slug: "Microsoft - MSX",
        ra_console_id: Some(29),
        aliases: &["msx", "microsoft msx"],
    },
    CatalogEntry {
        id: "msx2",
        system_name: "Microsoft - MSX2",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Microsoft%20-%20MSX2.dat",
        fallback_url: None,
        file_name: "Microsoft - MSX2.dat",
        media_slug: "Microsoft - MSX2",
        ra_console_id: Some(29),
        aliases: &["msx2", "microsoft msx2"],
    },
    CatalogEntry {
        id: "xbox360_digital",
        system_name: "Microsoft - Xbox 360 (Digital)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Microsoft%20-%20Xbox%20360%20%28Digital%29.dat",
        fallback_url: None,
        file_name: "Microsoft - Xbox 360 (Digital).dat",
        media_slug: "Microsoft - Xbox 360",
        ra_console_id: None,
        aliases: &["xbox360 digital", "xbla"],
    },
    CatalogEntry {
        id: "xbox360_god",
        system_name: "Microsoft - XBOX 360 (Games on Demand)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Microsoft%20-%20XBOX%20360%20%28Games%20on%20Demand%29.dat",
        fallback_url: None,
        file_name: "Microsoft - XBOX 360 (Games on Demand).dat",
        media_slug: "Microsoft - Xbox 360",
        ra_console_id: None,
        aliases: &["xbox360 god", "xbox 360 games on demand"],
    },
    CatalogEntry {
        id: "xbox360_tu",
        system_name: "Microsoft - XBOX 360 (Title Updates)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Microsoft%20-%20XBOX%20360%20%28Title%20Updates%29.dat",
        fallback_url: None,
        file_name: "Microsoft - XBOX 360 (Title Updates).dat",
        media_slug: "Microsoft - Xbox 360",
        ra_console_id: None,
        aliases: &["xbox360 title updates", "xbox 360 title updates"],
    },
    CatalogEntry {
        id: "j2me",
        system_name: "Mobile - J2ME",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Mobile%20-%20J2ME.dat",
        fallback_url: None,
        file_name: "Mobile - J2ME.dat",
        media_slug: "Mobile - J2ME",
        ra_console_id: None,
        aliases: &["j2me", "java me", "mobile j2me"],
    },
    CatalogEntry {
        id: "palmos",
        system_name: "Mobile - Palm OS",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Mobile%20-%20Palm%20OS.dat",
        fallback_url: None,
        file_name: "Mobile - Palm OS.dat",
        media_slug: "Mobile - Palm OS",
        ra_console_id: None,
        aliases: &["palmos", "palm os"],
    },
    CatalogEntry {
        id: "symbian",
        system_name: "Mobile - Symbian",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Mobile%20-%20Symbian.dat",
        fallback_url: None,
        file_name: "Mobile - Symbian.dat",
        media_slug: "Mobile - Symbian",
        ra_console_id: None,
        aliases: &["symbian", "mobile symbian"],
    },
    CatalogEntry {
        id: "zeebo",
        system_name: "Mobile - Zeebo",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Mobile%20-%20Zeebo.dat",
        fallback_url: None,
        file_name: "Mobile - Zeebo.dat",
        media_slug: "Mobile - Zeebo",
        ra_console_id: None,
        aliases: &["zeebo", "mobile zeebo"],
    },
    CatalogEntry {
        id: "supergrafx",
        system_name: "NEC - PC Engine SuperGrafx",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/NEC%20-%20PC%20Engine%20SuperGrafx.dat",
        fallback_url: None,
        file_name: "NEC - PC Engine SuperGrafx.dat",
        media_slug: "NEC - PC Engine SuperGrafx",
        ra_console_id: Some(8),
        aliases: &["sgx", "supergrafx", "pc engine supergrafx"],
    },
    CatalogEntry {
        id: "ereader",
        system_name: "Nintendo - e-Reader",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20e-Reader.dat",
        fallback_url: None,
        file_name: "Nintendo - e-Reader.dat",
        media_slug: "Nintendo - e-Reader",
        ra_console_id: None,
        aliases: &["ereader", "e-reader", "nintendo e-reader"],
    },
    CatalogEntry {
        id: "new3ds",
        system_name: "Nintendo - New Nintendo 3DS",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20New%20Nintendo%203DS.dat",
        fallback_url: None,
        file_name: "Nintendo - New Nintendo 3DS.dat",
        media_slug: "Nintendo - Nintendo 3DS",
        ra_console_id: Some(62),
        aliases: &["new3ds", "new 3ds", "new nintendo 3ds"],
    },
    CatalogEntry {
        id: "new3ds_digital",
        system_name: "Nintendo - New Nintendo 3DS (Digital)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20New%20Nintendo%203DS%20%28Digital%29.dat",
        fallback_url: None,
        file_name: "Nintendo - New Nintendo 3DS (Digital).dat",
        media_slug: "Nintendo - Nintendo 3DS",
        ra_console_id: Some(62),
        aliases: &["new3ds digital", "new 3ds digital"],
    },
    CatalogEntry {
        id: "3ds_digital",
        system_name: "Nintendo - Nintendo 3DS (Digital)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%203DS%20%28Digital%29.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo 3DS (Digital).dat",
        media_slug: "Nintendo - Nintendo 3DS",
        ra_console_id: Some(62),
        aliases: &["3ds digital", "nintendo 3ds digital", "3ds eshop"],
    },
    CatalogEntry {
        id: "n64dd",
        system_name: "Nintendo - Nintendo 64DD",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%2064DD.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo 64DD.dat",
        media_slug: "Nintendo - Nintendo 64DD",
        ra_console_id: None,
        aliases: &["n64dd", "64dd", "nintendo 64dd"],
    },
    CatalogEntry {
        id: "nds_downloadplay",
        system_name: "Nintendo - Nintendo DS (Download Play)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20DS%20%28Download%20Play%29.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo DS (Download Play).dat",
        media_slug: "Nintendo - Nintendo DS",
        ra_console_id: Some(18),
        aliases: &["nds download play", "ds download play"],
    },
    CatalogEntry {
        id: "dsi",
        system_name: "Nintendo - Nintendo DSi",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Nintendo%20DSi.dat",
        fallback_url: None,
        file_name: "Nintendo - Nintendo DSi.dat",
        media_slug: "Nintendo - Nintendo DSi",
        ra_console_id: Some(78),
        aliases: &["dsi", "nintendo dsi"],
    },
    CatalogEntry {
        id: "pokemini",
        system_name: "Nintendo - Pokemon Mini",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Pokemon%20Mini.dat",
        fallback_url: None,
        file_name: "Nintendo - Pokemon Mini.dat",
        media_slug: "Nintendo - Pokemon Mini",
        ra_console_id: Some(24),
        aliases: &["pokemini", "pokemon mini", "pokemonmini"],
    },
    CatalogEntry {
        id: "satellaview",
        system_name: "Nintendo - Satellaview",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Satellaview.dat",
        fallback_url: None,
        file_name: "Nintendo - Satellaview.dat",
        media_slug: "Nintendo - Satellaview",
        ra_console_id: None,
        aliases: &["satellaview", "bsx", "bs-x"],
    },
    CatalogEntry {
        id: "sufamiturbo",
        system_name: "Nintendo - Sufami Turbo",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Sufami%20Turbo.dat",
        fallback_url: None,
        file_name: "Nintendo - Sufami Turbo.dat",
        media_slug: "Nintendo - Sufami Turbo",
        ra_console_id: None,
        aliases: &["sufami", "sufamiturbo", "sufami turbo"],
    },
    CatalogEntry {
        id: "wii_digital",
        system_name: "Nintendo - Wii (Digital)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Wii%20%28Digital%29.dat",
        fallback_url: None,
        file_name: "Nintendo - Wii (Digital).dat",
        media_slug: "Nintendo - Wii",
        ra_console_id: None,
        aliases: &["wiiware", "wii digital", "wii virtual console"],
    },
    CatalogEntry {
        id: "wiiu_digital",
        system_name: "Nintendo - Wii U (Digital)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Nintendo%20-%20Wii%20U%20%28Digital%29.dat",
        fallback_url: None,
        file_name: "Nintendo - Wii U (Digital).dat",
        media_slug: "Nintendo - Wii U",
        ra_console_id: None,
        aliases: &["wiiu", "wii u", "wiiu digital", "wii u digital"],
    },
    CatalogEntry {
        id: "videopacplus",
        system_name: "Philips - Videopac+",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Philips%20-%20Videopac%2B.dat",
        fallback_url: None,
        file_name: "Philips - Videopac+.dat",
        media_slug: "Philips - Videopac+",
        ra_console_id: None,
        aliases: &["videopac", "videopac+", "videopacplus"],
    },
    CatalogEntry {
        id: "studio2",
        system_name: "RCA - Studio II",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/RCA%20-%20Studio%20II.dat",
        fallback_url: None,
        file_name: "RCA - Studio II.dat",
        media_slug: "RCA - Studio II",
        ra_console_id: None,
        aliases: &["studio2", "studio ii", "rca studio ii"],
    },
    CatalogEntry {
        id: "beena",
        system_name: "Sega - Beena",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20Beena.dat",
        fallback_url: None,
        file_name: "Sega - Beena.dat",
        media_slug: "Sega - Beena",
        ra_console_id: None,
        aliases: &["beena", "sega beena"],
    },
    CatalogEntry {
        id: "pico",
        system_name: "Sega - PICO",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sega%20-%20PICO.dat",
        fallback_url: None,
        file_name: "Sega - PICO.dat",
        media_slug: "Sega - PICO",
        ra_console_id: None,
        aliases: &["pico", "sega pico"],
    },
    CatalogEntry {
        id: "x1",
        system_name: "Sharp - X1",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sharp%20-%20X1.dat",
        fallback_url: None,
        file_name: "Sharp - X1.dat",
        media_slug: "Sharp - X1",
        ra_console_id: None,
        aliases: &["x1", "sharp x1"],
    },
    CatalogEntry {
        id: "x68000",
        system_name: "Sharp - X68000",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sharp%20-%20X68000.dat",
        fallback_url: None,
        file_name: "Sharp - X68000.dat",
        media_slug: "Sharp - X68000",
        ra_console_id: None,
        aliases: &["x68000", "x68k", "sharp x68000"],
    },
    CatalogEntry {
        id: "zxspectrum3",
        system_name: "Sinclair - ZX Spectrum +3",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sinclair%20-%20ZX%20Spectrum%20%2B3.dat",
        fallback_url: None,
        file_name: "Sinclair - ZX Spectrum +3.dat",
        media_slug: "Sinclair - ZX Spectrum +3",
        ra_console_id: None,
        aliases: &["zxspectrum", "zx spectrum", "zxspectrum3", "spectrum +3"],
    },
    CatalogEntry {
        id: "ps3_psn",
        system_name: "Sony - PlayStation 3 (PSN)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%203%20%28PSN%29.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation 3 (PSN).dat",
        media_slug: "Sony - PlayStation 3",
        ra_console_id: None,
        aliases: &["ps3 psn", "psn ps3"],
    },
    CatalogEntry {
        id: "psp_psn",
        system_name: "Sony - PlayStation Portable (PSN)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%20Portable%20%28PSN%29.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation Portable (PSN).dat",
        media_slug: "Sony - PlayStation Portable",
        ra_console_id: Some(41),
        aliases: &["psp psn", "psn psp"],
    },
    CatalogEntry {
        id: "psp_psx2psp",
        system_name: "Sony - PlayStation Portable (PSX2PSP)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%20Portable%20%28PSX2PSP%29.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation Portable (PSX2PSP).dat",
        media_slug: "Sony - PlayStation Portable",
        ra_console_id: Some(41),
        aliases: &["psx2psp", "psp psx2psp"],
    },
    CatalogEntry {
        id: "psp_umd_music",
        system_name: "Sony - PlayStation Portable (UMD Music)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%20Portable%20%28UMD%20Music%29.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation Portable (UMD Music).dat",
        media_slug: "Sony - PlayStation Portable",
        ra_console_id: None,
        aliases: &["umd music", "psp umd music"],
    },
    CatalogEntry {
        id: "psp_umd_video",
        system_name: "Sony - PlayStation Portable (UMD Video)",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%20Portable%20%28UMD%20Video%29.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation Portable (UMD Video).dat",
        media_slug: "Sony - PlayStation Portable",
        ra_console_id: None,
        aliases: &["umd video", "psp umd video"],
    },
    CatalogEntry {
        id: "psvita",
        system_name: "Sony - PlayStation Vita",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Sony%20-%20PlayStation%20Vita.dat",
        fallback_url: None,
        file_name: "Sony - PlayStation Vita.dat",
        media_slug: "Sony - PlayStation Vita",
        ra_console_id: None,
        aliases: &["psvita", "vita", "playstation vita", "ps vita"],
    },
    CatalogEntry {
        id: "gamecom",
        system_name: "Tiger - Game.com",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Tiger%20-%20Game.com.dat",
        fallback_url: None,
        file_name: "Tiger - Game.com.dat",
        media_slug: "Tiger - Game.com",
        ra_console_id: None,
        aliases: &["gamecom", "game.com", "tiger game.com"],
    },
    CatalogEntry {
        id: "creativision",
        system_name: "VTech - CreatiVision",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/VTech%20-%20CreatiVision.dat",
        fallback_url: None,
        file_name: "VTech - CreatiVision.dat",
        media_slug: "VTech - CreatiVision",
        ra_console_id: None,
        aliases: &["creativision", "vtech creativision"],
    },
    CatalogEntry {
        id: "vsmile",
        system_name: "VTech - V.Smile",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/VTech%20-%20V.Smile.dat",
        fallback_url: None,
        file_name: "VTech - V.Smile.dat",
        media_slug: "VTech - V.Smile",
        ra_console_id: None,
        aliases: &["vsmile", "v.smile", "vtech v.smile"],
    },
    CatalogEntry {
        id: "supervision",
        system_name: "Watara - Supervision",
        category: "No-Intro",
        is_core: false,
        dat_url: "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/Watara%20-%20Supervision.dat",
        fallback_url: None,
        file_name: "Watara - Supervision.dat",
        media_slug: "Watara - Supervision",
        ra_console_id: Some(63),
        aliases: &["supervision", "watara supervision"],
    },
];

pub fn core_catalog_entries() -> impl Iterator<Item = &'static CatalogEntry> {
    DAT_CATALOG.iter().filter(|e| e.is_core)
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn match_folder_to_catalog(folder_name: &str) -> Option<&'static CatalogEntry> {
    let lower = folder_name.trim().to_lowercase();
    let norm = normalize(folder_name);

    // Check core entries first so popular consoles always win ambiguous folder names.
    for entry in DAT_CATALOG.iter().filter(|e| e.is_core) {
        if entry.aliases.iter().any(|&a| a == lower) {
            return Some(entry);
        }
    }
    for entry in DAT_CATALOG.iter().filter(|e| !e.is_core) {
        if entry.aliases.iter().any(|&a| a == lower) {
            return Some(entry);
        }
    }
    for entry in DAT_CATALOG.iter().filter(|e| e.is_core) {
        if entry.aliases.iter().any(|&a| normalize(a) == norm)
            || normalize(entry.system_name) == norm
        {
            return Some(entry);
        }
    }
    DAT_CATALOG.iter().filter(|e| !e.is_core).find(|entry| {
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
    use std::collections::HashSet;

    #[test]
    fn catalog_has_unique_ids_filenames_and_two_tier_counts() {
        let mut ids = HashSet::new();
        let mut files = HashSet::new();
        for entry in DAT_CATALOG {
            assert!(ids.insert(entry.id), "duplicate catalog id: {}", entry.id);
            assert!(
                files.insert(entry.file_name),
                "duplicate catalog file_name: {}",
                entry.file_name
            );
        }
        assert_eq!(core_catalog_entries().count(), 43);
        assert_eq!(DAT_CATALOG.len(), 112);
    }

    #[test]
    fn core_aliases_win_over_extended_variants() {
        assert_eq!(match_folder_to_catalog("wii").map(|e| e.id), Some("wii"));
        assert_eq!(match_folder_to_catalog("3ds").map(|e| e.id), Some("3ds"));
        assert_eq!(
            match_folder_to_catalog("xbox360").map(|e| e.id),
            Some("xbox360")
        );
        assert_eq!(match_folder_to_catalog("psp").map(|e| e.id), Some("psp"));
        assert_eq!(match_folder_to_catalog("ps3").map(|e| e.id), Some("ps3"));
    }

    #[test]
    fn extended_aliases_resolve_cleanly() {
        assert_eq!(
            match_folder_to_catalog("x68000").map(|e| e.id),
            Some("x68000")
        );
        assert_eq!(
            match_folder_to_catalog("wiiu").map(|e| e.id),
            Some("wiiu_digital")
        );
        assert_eq!(match_folder_to_catalog("cd32").map(|e| e.id), Some("cd32"));
        assert_eq!(match_folder_to_catalog("pc98").map(|e| e.id), Some("pc98"));
        assert_eq!(match_folder_to_catalog("pico").map(|e| e.id), Some("pico"));
        assert_eq!(
            match_folder_to_catalog("zxspectrum").map(|e| e.id),
            Some("zxspectrum3")
        );
    }

    #[test]
    fn canonicalizes_catalog_aliases_and_suffixes() {
        let res = resolve_canonical_system("SNES (No-Intro) (2026-11-17)");
        assert_eq!(res.catalog_id, Some("snes"));
        assert_eq!(
            res.display_name,
            "Nintendo - Super Nintendo Entertainment System"
        );
        assert_eq!(res.canonical_key, "catalog:snes");
    }

    #[test]
    fn canonicalizes_custom_systems_consistently() {
        let a = resolve_canonical_system("Sharp  -  X68000 (TOSEC)");
        let b = resolve_canonical_system("Sharp - X68000");
        assert_eq!(a.catalog_id, Some("x68000"));
        assert_eq!(a.display_name, "Sharp - X68000");
        assert_eq!(a.canonical_key, b.canonical_key);
    }

    #[test]
    fn detects_unofficial_dats() {
        assert!(is_unofficial_dat(
            "Unofficial - Nintendo - Game Boy Advance",
            "gba.dat"
        ));
        assert!(!is_unofficial_dat(
            "Nintendo - Game Boy Advance",
            "Nintendo - Game Boy Advance.dat"
        ));
    }

    #[test]
    fn jaguarcd_uses_valid_redump_and_libretro_urls() {
        let entry = find_catalog_by_id("jaguarcd").expect("jaguarcd catalog entry missing");
        assert_eq!(entry.dat_url, "http://redump.org/datfile/ajcd/");
        assert_eq!(
            entry.fallback_url,
            Some("https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Atari%20-%20Jaguar%20CD.dat")
        );
        assert_eq!(entry.file_name, "Atari - Jaguar CD.dat");
    }
}
