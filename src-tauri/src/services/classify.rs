use std::path::Path;

pub fn classify_rom(game_name: &str, rom_name: &str) -> String {
    let g = game_name.to_lowercase();
    let r = rom_name.to_lowercase();
    let combined = format!("{} {}", g, r);

    if combined.contains("[bios]")
        || combined.contains("(bios)")
        || r.starts_with("scph")
        || r.contains("bios.")
        || r.contains("disksys")
        || r.contains("kickstart")
    {
        return "bios".to_string();
    }

    if combined.contains("(proto")
        || combined.contains("(sample")
        || combined.contains("(beta")
        || combined.contains("(demo")
        || combined.contains("(kiosk")
        || combined.contains("(preview")
    {
        return "prototype".to_string();
    }

    if combined.contains("[t-")
        || combined.contains("[t+")
        || combined.contains("[hack")
        || combined.contains("(hack")
        || combined.contains("(translated")
        || combined.contains("english translated")
        || combined.contains("(eng)")
        || combined.contains("randomizer")
        || combined.contains("msu-1")
        || combined.contains("msu1")
        || combined.contains("colorization")
        || combined.contains("redux")
    {
        return "hack".to_string();
    }

    if combined.contains("(homebrew")
        || combined.contains("(pd)")
        || combined.contains("(aftermarket")
        || combined.contains("(unl)")
    {
        return "homebrew".to_string();
    }

    if combined.contains("(rev ")
        || combined.contains("(v1.")
        || combined.contains("(v2.")
        || combined.contains("(alt")
    {
        return "revision".to_string();
    }

    "retail".to_string()
}

pub fn classify_extra_filename(file_name: &str, archive_member: Option<&str>) -> String {
    let target = archive_member.unwrap_or(file_name);
    let base = classify_rom(target, file_name);
    if base != "retail" && base != "revision" {
        return base;
    }

    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if matches!(
        ext.as_str(),
        "rvz" | "wbfs" | "cso" | "pbp" | "chd" | "wia" | "gcz"
    ) {
        return "disc_compressed".to_string();
    }

    "unidentified".to_string()
}

pub fn matches_classification_filter(classification: &str, filter: Option<&str>) -> bool {
    match filter {
        None | Some("") | Some("all") => true,
        Some(f) => classification == f,
    }
}

/// Preserves full No-Intro tags (e.g. `(Aftermarket) (Unl)`) from `rom_name` when
/// downstream mirrors like libretro-database strip them from `game_name`.
pub fn effective_game_name(game_name: &str, rom_name: &str) -> String {
    let stem = Path::new(rom_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if stem.len() > game_name.len() && stem.starts_with(game_name) {
        let suffix = stem[game_name.len()..].to_lowercase();
        if !suffix.contains("(track ") {
            return stem.to_string();
        }
    }
    game_name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_rom_tags_correctly() {
        assert_eq!(
            classify_rom("[BIOS] PlayStation (USA)", "scph1001.bin"),
            "bios"
        );
        assert_eq!(
            classify_rom("Star Fox 2 (USA) (Proto)", "sf2.sfc"),
            "prototype"
        );
        assert_eq!(classify_rom("Chrono Trigger (Eng)", "ct [T+Eng].sfc"), "hack");
        assert_eq!(
            classify_rom("14 Juillet (World) (Fr) (Unl)", "14.gb"),
            "homebrew"
        );
        assert_eq!(
            classify_rom("Super Mario 64 (USA) (Rev 1)", "sm64.z64"),
            "revision"
        );
        assert_eq!(classify_rom("Super Metroid (USA)", "sm.sfc"), "retail");
    }

    #[test]
    fn effective_game_name_preserves_unl_and_skips_tracks() {
        assert_eq!(
            effective_game_name(
                "14 Juillet (World) (Fr)",
                "14 Juillet (World) (Fr) (Aftermarket) (Unl).gb"
            ),
            "14 Juillet (World) (Fr) (Aftermarket) (Unl)"
        );
        assert_eq!(
            effective_game_name(
                "Crash Bandicoot (USA)",
                "Crash Bandicoot (USA) (Track 01).bin"
            ),
            "Crash Bandicoot (USA)"
        );
    }
}
