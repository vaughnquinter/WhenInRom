use crate::models::RomEntryView;
use crate::services::classify::classify_rom;
use crate::services::scanner::{ScanExtraRow, ScanOutput, ScanUpdateRow, ScannedCandidate};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub(crate) fn strip_rom_extensions(name: &str) -> &str {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    if stem.len() > 5 {
        let idx = stem.len() - 5;
        if stem.is_char_boundary(idx) && stem[idx..].eq_ignore_ascii_case(".nkit") {
            return &stem[..idx];
        }
    }
    stem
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

pub fn normalize_title_key(raw: &str) -> String {
    let mut base = raw;
    if let Some(idx) = base.find(" # ") {
        base = &base[..idx];
    }
    if let Some(idx) = base.find(['(', '[']) {
        base = &base[..idx];
    }

    let ascii_lower: String = base
        .trim()
        .chars()
        .map(transliterate_latin_char)
        .flat_map(|c| c.to_lowercase())
        .collect();

    let mut s = ascii_lower;
    for art in [", the", ", an", ", a"] {
        let mid_dash = format!("{} - ", art);
        if s.contains(&mid_dash) {
            s = s.replace(&mid_dash, " - ");
        }
        let mid_colon = format!("{}: ", art);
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

    without_leading
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn push_unique_hint(hints: &mut Vec<&'static str>, val: &'static str) {
    if !hints.contains(&val) {
        hints.push(val);
    }
}

pub(crate) fn extract_region_hints(name: &str) -> Vec<&'static str> {
    let mut hints = Vec::new();
    let mut rest = name;
    while let Some(open_idx) = rest.find('(') {
        let after_open = &rest[open_idx + 1..];
        let Some(close_idx) = after_open.find(')') else {
            break;
        };
        let group = after_open[..close_idx].trim();
        rest = &after_open[close_idx + 1..];

        for raw_tok in group.split(',') {
            let tok = raw_tok.trim();
            if tok.is_empty() {
                continue;
            }
            match tok.to_ascii_lowercase().as_str() {
                "usa" | "u" | "4" => push_unique_hint(&mut hints, "USA"),
                "europe" | "e" | "uk" => push_unique_hint(&mut hints, "Europe"),
                "japan" | "j" => push_unique_hint(&mut hints, "Japan"),
                "world" | "w" => push_unique_hint(&mut hints, "World"),
                "ue" | "eu" => {
                    push_unique_hint(&mut hints, "USA");
                    push_unique_hint(&mut hints, "Europe");
                }
                "ju" | "uj" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "USA");
                }
                "je" | "ej" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "Europe");
                }
                "jue" => {
                    push_unique_hint(&mut hints, "Japan");
                    push_unique_hint(&mut hints, "USA");
                    push_unique_hint(&mut hints, "Europe");
                }
                "canada" => push_unique_hint(&mut hints, "Canada"),
                "australia" | "a" => push_unique_hint(&mut hints, "Australia"),
                "brazil" | "b" => push_unique_hint(&mut hints, "Brazil"),
                "france" | "f" => push_unique_hint(&mut hints, "France"),
                "germany" | "g" => push_unique_hint(&mut hints, "Germany"),
                "spain" | "s" => push_unique_hint(&mut hints, "Spain"),
                "italy" | "i" => push_unique_hint(&mut hints, "Italy"),
                "korea" | "k" => push_unique_hint(&mut hints, "Korea"),
                "asia" => push_unique_hint(&mut hints, "Asia"),
                "china" => push_unique_hint(&mut hints, "China"),
                "taiwan" => push_unique_hint(&mut hints, "Taiwan"),
                _ => {}
            }
        }
    }
    hints
}

pub(crate) fn extract_nintendo_disc_id(serial: &str) -> Option<String> {
    let trimmed = serial.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() >= 3
        && parts[0].eq_ignore_ascii_case("DL")
        && parts[1].eq_ignore_ascii_case("DOL")
        && parts[2].len() == 4
    {
        return Some(parts[2].to_ascii_lowercase());
    }
    if parts.len() >= 2
        && (parts[0].eq_ignore_ascii_case("RVL") || parts[0].eq_ignore_ascii_case("DOL"))
        && parts[1].len() == 4
    {
        return Some(parts[1].to_ascii_lowercase());
    }
    if (trimmed.len() == 4 || trimmed.len() == 6)
        && trimmed.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Some(trimmed[..4].to_ascii_lowercase());
    }
    None
}

fn match_by_disc_header(
    cand: &ScannedCandidate,
    dat_roms: &[RomEntryView],
    by_game_id: &HashMap<String, Vec<usize>>,
    matched_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let gid = cand.disc_game_id.as_deref()?;
    let list = by_game_id.get(&gid.to_lowercase())?;
    let mut pool: Vec<usize> = list
        .iter()
        .copied()
        .filter(|i| !matched_rom_indices.contains(i))
        .collect();
    if pool.is_empty() {
        return None;
    }

    if let Some(dnum) = cand.disc_num {
        let disc_filtered: Vec<usize> = if dnum > 0 {
            let tag = format!("(disc {}", dnum + 1);
            pool.iter()
                .copied()
                .filter(|&i| dat_roms[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| {
                    let g = dat_roms[i].game_name.to_lowercase();
                    !g.contains("(disc ") || g.contains("(disc 1)")
                })
                .collect()
        };
        if !disc_filtered.is_empty() {
            pool = disc_filtered;
        }
    }

    if let Some(rev) = cand.disc_rev {
        let rev_filtered: Vec<usize> = if rev > 0 {
            let tag = format!("(rev {})", rev);
            pool.iter()
                .copied()
                .filter(|&i| dat_roms[i].game_name.to_lowercase().contains(&tag))
                .collect()
        } else {
            pool.iter()
                .copied()
                .filter(|&i| !dat_roms[i].game_name.to_lowercase().contains("(rev "))
                .collect()
        };
        if !rev_filtered.is_empty() {
            pool = rev_filtered;
        }
    }

    pool.first().copied()
}

fn match_title_bucket(
    title_raw: &str,
    hints: &[&'static str],
    dat_roms: &[RomEntryView],
    by_title_key: &HashMap<String, Vec<usize>>,
    matched_rom_indices: &HashSet<usize>,
) -> Option<usize> {
    let title_key = normalize_title_key(title_raw);
    if title_key.len() < 3 {
        return None;
    }
    let bucket = by_title_key.get(&title_key)?;
    let unclaimed: Vec<usize> = bucket
        .iter()
        .copied()
        .filter(|i| !matched_rom_indices.contains(i))
        .collect();
    if unclaimed.is_empty() {
        return None;
    }
    let retail_pool: Vec<usize> = unclaimed
        .iter()
        .copied()
        .filter(|&i| dat_roms[i].classification == "retail")
        .collect();
    let pool = if !retail_pool.is_empty() {
        retail_pool
    } else {
        unclaimed
    };

    if !hints.is_empty() {
        pool.into_iter().find(|&idx| {
            let reg_lower = dat_roms[idx].region.to_lowercase();
            hints
                .iter()
                .any(|h| reg_lower.contains(&h.to_lowercase()))
        })
    } else {
        pool.iter()
            .copied()
            .find(|&idx| {
                let reg_lower = dat_roms[idx].region.to_lowercase();
                reg_lower.contains("usa") || reg_lower.contains("world")
            })
            .or_else(|| pool.first().copied())
    }
}

pub fn find_exact_hash_match<F>(
    cand: &ScannedCandidate,
    by_sha1: &HashMap<String, Vec<usize>>,
    by_md5: &HashMap<String, Vec<usize>>,
    by_crc: &HashMap<String, Vec<usize>>,
    accept: F,
) -> Option<usize>
where
    F: FnMut(usize, Option<Option<i64>>) -> bool,
{
    find_exact_hash_match_with_method(cand, by_sha1, by_md5, by_crc, accept).map(|(idx, _)| idx)
}

pub fn find_exact_hash_match_with_method<F>(
    cand: &ScannedCandidate,
    by_sha1: &HashMap<String, Vec<usize>>,
    by_md5: &HashMap<String, Vec<usize>>,
    by_crc: &HashMap<String, Vec<usize>>,
    mut accept: F,
) -> Option<(usize, &'static str)>
where
    F: FnMut(usize, Option<Option<i64>>) -> bool,
{
    for (sha_opt, method) in [
        (&cand.sha1, "exact_sha1"),
        (&cand.headerless_sha1, "exact_headerless"),
    ] {
        if let Some(sha) = sha_opt {
            if let Some(list) = by_sha1.get(sha) {
                if let Some(&idx) = list.iter().find(|&&i| accept(i, None)) {
                    return Some((idx, method));
                }
            }
        }
    }

    for (md5_opt, method) in [
        (&cand.md5, "exact_md5"),
        (&cand.headerless_md5, "exact_headerless"),
    ] {
        if let Some(md5) = md5_opt {
            if let Some(list) = by_md5.get(md5) {
                if let Some(&idx) = list.iter().find(|&&i| accept(i, None)) {
                    return Some((idx, method));
                }
            }
        }
    }

    for (crc_opt, sz_opt, method) in [
        (&cand.crc, Some(cand.size), "exact_crc"),
        (
            &cand.headerless_crc,
            cand.headerless_size,
            "exact_headerless",
        ),
    ] {
        if let Some(crc) = crc_opt {
            if let Some(list) = by_crc.get(crc) {
                if let Some(&idx) = list.iter().find(|&&i| accept(i, Some(sz_opt))) {
                    return Some((idx, method));
                }
            }
        }
    }

    None
}

pub fn classify_mismatch_reason_parts(
    verified_format: Option<&str>,
    file_name: &str,
    cand_size: i64,
    has_any_hash: bool,
    expected_size: Option<i64>,
    duplicate_hash_hit: bool,
) -> &'static str {
    if duplicate_hash_hit {
        return "duplicate_hash_fallback";
    }
    let fmt = verified_format.unwrap_or("");
    if fmt == "chd" {
        return "chd_container";
    }
    if !has_any_hash {
        let lower = file_name.to_ascii_lowercase();
        if matches!(fmt, "rvz" | "cso")
            || lower.ends_with(".wia")
            || lower.ends_with(".ciso")
            || lower.ends_with(".nkit.iso")
        {
            return "unhashed_format";
        }
        if fmt == "loose" && cand_size > 33_554_432 {
            return "hash_skipped_large";
        }
        return "unhashed_format";
    }
    if let Some(exp_sz) = expected_size {
        let delta = (cand_size - exp_sz).abs();
        if matches!(delta, 16 | 64 | 128 | 512) {
            "header_mismatch"
        } else if cand_size == exp_sz {
            "content_mismatch"
        } else {
            "size_and_hash_mismatch"
        }
    } else {
        "hash_mismatch"
    }
}

pub fn classify_mismatch_reason(
    cand: &ScannedCandidate,
    expected_size: Option<i64>,
    duplicate_hash_hit: bool,
) -> &'static str {
    let has_any_hash = cand.crc.is_some()
        || cand.md5.is_some()
        || cand.sha1.is_some()
        || cand.headerless_crc.is_some()
        || cand.headerless_md5.is_some()
        || cand.headerless_sha1.is_some();
    classify_mismatch_reason_parts(
        cand.verified_format.as_deref(),
        &cand.file_name,
        cand.size,
        has_any_hash,
        expected_size,
        duplicate_hash_hit,
    )
}

pub fn match_candidates(dat_roms: &[RomEntryView], candidates: &[ScannedCandidate]) -> ScanOutput {
    let mut by_sha1: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_md5: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_crc: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_game_id: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_rom_name: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_title_key: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, rom) in dat_roms.iter().enumerate() {
        if let Some(ref s) = rom.sha1 {
            by_sha1.entry(s.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref m) = rom.md5 {
            by_md5.entry(m.to_lowercase()).or_default().push(idx);
        }
        if let Some(ref c) = rom.crc {
            by_crc.entry(c.to_lowercase()).or_default().push(idx);
        }
        if let Some(gid) = rom.serial.as_deref().and_then(extract_nintendo_disc_id) {
            by_game_id.entry(gid).or_default().push(idx);
        }
        by_rom_name
            .entry(rom.rom_name.to_lowercase())
            .or_default()
            .push(idx);

        let rom_stem = strip_rom_extensions(&rom.rom_name).to_lowercase();
        if !rom_stem.is_empty() {
            by_stem.entry(rom_stem).or_default().push(idx);
        }
        let game_lower = rom.game_name.to_lowercase();
        if !game_lower.is_empty() {
            by_stem.entry(game_lower).or_default().push(idx);
        }

        let title_key = normalize_title_key(&rom.game_name);
        if title_key.len() >= 3 {
            by_title_key.entry(title_key).or_default().push(idx);
        }
    }

    let mut matched_rom_indices: HashSet<usize> = HashSet::new();
    let mut updates: Vec<ScanUpdateRow> = Vec::new();
    let mut extras: Vec<ScanExtraRow> = Vec::new();
    let mut unmatched_candidates: Vec<usize> = Vec::new();

    for (cand_idx, cand) in candidates.iter().enumerate() {
        let matched = find_exact_hash_match_with_method(
            cand,
            &by_sha1,
            &by_md5,
            &by_crc,
            |i, crc_sz| {
                if matched_rom_indices.contains(&i) {
                    return false;
                }
                match crc_sz {
                    None => true,
                    Some(sz_opt) => {
                        dat_roms[i].size.is_none()
                            || sz_opt.is_none()
                            || dat_roms[i].size == sz_opt
                    }
                }
            },
        );

        if let Some((idx, method)) = matched {
            matched_rom_indices.insert(idx);
            let rom = &dat_roms[idx];
            let display_path = match &cand.archive_member {
                Some(m) => format!("{} :: {}", cand.file_path, m),
                None => cand.file_path.clone(),
            };
            updates.push(ScanUpdateRow {
                rom_id: rom.id,
                status: "have".to_string(),
                matched_file_path: Some(display_path),
                matched_file_size: Some(cand.size),
                matched_crc: cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                matched_md5: cand.md5.clone().or_else(|| cand.headerless_md5.clone()),
                matched_sha1: cand.sha1.clone().or_else(|| cand.headerless_sha1.clone()),
                verified_format: cand.verified_format.clone(),
                match_method: Some(method.to_string()),
                mismatch_reason: None,
            });
        } else {
            unmatched_candidates.push(cand_idx);
        }
    }

    for cand_idx in unmatched_candidates {
        let cand = &candidates[cand_idx];
        let lookup_name = cand
            .archive_member
            .as_deref()
            .and_then(|m| Path::new(m).file_name().and_then(|s| s.to_str()))
            .unwrap_or(&cand.file_name);
        let lookup_lower = lookup_name.to_lowercase();
        let stem = strip_rom_extensions(lookup_name);
        let stem_lower = stem.to_lowercase();

        let mut matched: Option<(usize, &'static str)> =
            match_by_disc_header(cand, dat_roms, &by_game_id, &matched_rom_indices)
                .map(|i| (i, "disc_header"));

        if matched.is_none() {
            if let Some(list) = by_rom_name.get(&lookup_lower) {
                if let Some(&idx) = list.iter().find(|i| !matched_rom_indices.contains(i)) {
                    matched = Some((idx, "rom_name"));
                }
            }
        }
        if matched.is_none() {
            if let Some(list) = by_stem.get(&stem_lower) {
                if let Some(&idx) = list.iter().find(|i| !matched_rom_indices.contains(i)) {
                    matched = Some((idx, "stem"));
                }
            }
        }

        if matched.is_none() {
            let cand_class = classify_rom(stem, lookup_name);
            if !matches!(
                cand_class.as_str(),
                "bios" | "homebrew" | "prototype" | "hack"
            ) {
                let hints = extract_region_hints(lookup_name);
                matched = match_title_bucket(
                    stem,
                    &hints,
                    dat_roms,
                    &by_title_key,
                    &matched_rom_indices,
                )
                .or_else(|| {
                    cand.disc_title.as_deref().and_then(|dt| {
                        match_title_bucket(
                            dt,
                            &hints,
                            dat_roms,
                            &by_title_key,
                            &matched_rom_indices,
                        )
                    })
                })
                .map(|i| (i, "title_fuzzy"));
            }
        }

        if let Some((idx, match_method)) = matched {
            let duplicate_hash_hit = find_exact_hash_match(
                cand,
                &by_sha1,
                &by_md5,
                &by_crc,
                |i, crc_sz| {
                    if !matched_rom_indices.contains(&i) {
                        return false;
                    }
                    match crc_sz {
                        None => true,
                        Some(sz_opt) => {
                            dat_roms[i].size.is_none()
                                || sz_opt.is_none()
                                || dat_roms[i].size == sz_opt
                        }
                    }
                },
            )
            .is_some();

            matched_rom_indices.insert(idx);
            let rom = &dat_roms[idx];
            let mismatch_reason =
                classify_mismatch_reason(cand, rom.size, duplicate_hash_hit);
            let display_path = match &cand.archive_member {
                Some(m) => format!("{} :: {}", cand.file_path, m),
                None => cand.file_path.clone(),
            };
            updates.push(ScanUpdateRow {
                rom_id: rom.id,
                status: "bad_hash".to_string(),
                matched_file_path: Some(display_path),
                matched_file_size: Some(cand.size),
                matched_crc: cand.crc.clone().or_else(|| cand.headerless_crc.clone()),
                matched_md5: cand.md5.clone().or_else(|| cand.headerless_md5.clone()),
                matched_sha1: cand.sha1.clone().or_else(|| cand.headerless_sha1.clone()),
                verified_format: cand.verified_format.clone(),
                match_method: Some(match_method.to_string()),
                mismatch_reason: Some(mismatch_reason.to_string()),
            });
        } else {
            extras.push((
                cand.file_path.clone(),
                cand.file_name.clone(),
                cand.archive_member.clone(),
                cand.size,
                cand.crc.clone(),
                cand.sha1.clone(),
                "Not found in DAT".to_string(),
            ));
        }
    }

    ScanOutput {
        updates,
        extras,
        new_cache_entries: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_title_keys_consistently() {
        assert_eq!(
            normalize_title_key("Legend of Zelda, The - Ocarina of Time (USA)"),
            normalize_title_key("The Legend of Zelda - Ocarina of Time (Europe)")
        );
        assert_eq!(
            normalize_title_key("Pokémon Red Version (USA)"),
            "pokemonredversion"
        );
    }

    #[test]
    fn match_candidates_handles_exact_and_bad_hash() {
        let dat_roms = vec![
            RomEntryView {
                id: 10,
                game_id: 1,
                system_id: 1,
                system_name: "SNES".to_string(),
                game_name: "Chrono Trigger (USA)".to_string(),
                rom_name: "Chrono Trigger (USA).sfc".to_string(),
                region: "USA".to_string(),
                size: Some(4194304),
                crc: Some("2d206bf7".to_string()),
                md5: None,
                sha1: None,
                serial: None,
                status: "missing".to_string(),
                classification: "retail".to_string(),
                matched_file_path: None,
                matched_file_size: None,
                matched_crc: None,
                matched_md5: None,
                matched_sha1: None,
                verified_format: None,
                match_method: None,
                mismatch_reason: None,
            },
            RomEntryView {
                id: 11,
                game_id: 2,
                system_id: 1,
                system_name: "SNES".to_string(),
                game_name: "EarthBound (USA)".to_string(),
                rom_name: "EarthBound (USA).sfc".to_string(),
                region: "USA".to_string(),
                size: Some(3145728),
                crc: Some("dc9bb451".to_string()),
                md5: None,
                sha1: None,
                serial: None,
                status: "missing".to_string(),
                classification: "retail".to_string(),
                matched_file_path: None,
                matched_file_size: None,
                matched_crc: None,
                matched_md5: None,
                matched_sha1: None,
                verified_format: None,
                match_method: None,
                mismatch_reason: None,
            },
        ];

        let cands = vec![
            ScannedCandidate {
                file_path: "ct.sfc".to_string(),
                file_name: "ct.sfc".to_string(),
                archive_member: None,
                size: 4194304,
                crc: Some("2d206bf7".to_string()),
                md5: None,
                sha1: None,
                headerless_size: None,
                headerless_crc: None,
                headerless_md5: None,
                headerless_sha1: None,
                disc_game_id: None,
                disc_num: None,
                disc_rev: None,
                disc_title: None,
                verified_format: Some("loose".to_string()),
            },
            ScannedCandidate {
                file_path: "EarthBound (USA).sfc".to_string(),
                file_name: "EarthBound (USA).sfc".to_string(),
                archive_member: None,
                size: 3145728,
                crc: Some("deadbeef".to_string()),
                md5: None,
                sha1: None,
                headerless_size: None,
                headerless_crc: None,
                headerless_md5: None,
                headerless_sha1: None,
                disc_game_id: None,
                disc_num: None,
                disc_rev: None,
                disc_title: None,
                verified_format: Some("loose".to_string()),
            },
        ];

        let out = match_candidates(&dat_roms, &cands);
        assert_eq!(out.updates.len(), 2);
        assert_eq!(out.updates[0].rom_id, 10);
        assert_eq!(out.updates[0].status, "have");
        assert_eq!(out.updates[0].match_method.as_deref(), Some("exact_crc"));
        assert!(out.updates[0].mismatch_reason.is_none());
        assert_eq!(out.updates[1].rom_id, 11);
        assert_eq!(out.updates[1].status, "bad_hash");
        assert_eq!(out.updates[1].match_method.as_deref(), Some("rom_name"));
        assert_eq!(
            out.updates[1].mismatch_reason.as_deref(),
            Some("content_mismatch")
        );
        assert!(out.extras.is_empty());
    }

    #[test]
    fn classifies_mismatch_reasons_accurately() {
        let make_rom = |id: i64, game: &str, rom: &str, size: i64, crc: &str, serial: Option<&str>| {
            RomEntryView {
                id,
                game_id: id,
                system_id: 1,
                system_name: "Test".to_string(),
                game_name: game.to_string(),
                rom_name: rom.to_string(),
                region: "USA".to_string(),
                size: Some(size),
                crc: Some(crc.to_string()),
                md5: None,
                sha1: None,
                serial: serial.map(str::to_string),
                status: "missing".to_string(),
                classification: "retail".to_string(),
                matched_file_path: None,
                matched_file_size: None,
                matched_crc: None,
                matched_md5: None,
                matched_sha1: None,
                verified_format: None,
                match_method: None,
                mismatch_reason: None,
            }
        };

        // 1. Header mismatch (+512 B)
        let snes_roms = vec![make_rom(1, "Super Metroid (USA)", "Super Metroid (USA).sfc", 3_145_728, "11111111", None)];
        let headered = vec![ScannedCandidate {
            file_path: "sm.7z".to_string(),
            file_name: "sm.7z".to_string(),
            archive_member: Some("Super Metroid (USA).sfc".to_string()),
            size: 3_145_728 + 512,
            crc: Some("22222222".to_string()),
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("7z".to_string()),
        }];
        let out = match_candidates(&snes_roms, &headered);
        assert_eq!(out.updates[0].mismatch_reason.as_deref(), Some("header_mismatch"));

        // 2. RVZ matched by disc header without hashes -> unhashed_format
        let gc_roms = vec![make_rom(2, "Metroid Prime (USA)", "Metroid Prime (USA).iso", 1_459_978_240, "33333333", Some("DL-DOL-GM8E-USA"))];
        let rvz = vec![ScannedCandidate {
            file_path: "mp.rvz".to_string(),
            file_name: "mp.rvz".to_string(),
            archive_member: None,
            size: 900_000_000,
            crc: None,
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: Some("GM8E".to_string()),
            disc_num: Some(0),
            disc_rev: Some(0),
            disc_title: Some("Metroid Prime".to_string()),
            verified_format: Some("rvz".to_string()),
        }];
        let out = match_candidates(&gc_roms, &rvz);
        assert_eq!(out.updates[0].match_method.as_deref(), Some("disc_header"));
        assert_eq!(out.updates[0].mismatch_reason.as_deref(), Some("unhashed_format"));

        // 3. CHD matched by stem -> chd_container
        let psx_roms = vec![make_rom(3, "Ridge Racer (USA)", "Ridge Racer (USA) (Track 1).bin", 500_000_000, "44444444", None)];
        let chd = vec![ScannedCandidate {
            file_path: "Ridge Racer (USA).chd".to_string(),
            file_name: "Ridge Racer (USA).chd".to_string(),
            archive_member: None,
            size: 300_000_000,
            crc: None,
            md5: None,
            sha1: Some("abcd".repeat(10)),
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("chd".to_string()),
        }];
        let out = match_candidates(&psx_roms, &chd);
        assert_eq!(out.updates[0].match_method.as_deref(), Some("stem"));
        assert_eq!(out.updates[0].mismatch_reason.as_deref(), Some("chd_container"));

        // 4. Large loose file skipped (> 32 MiB) -> hash_skipped_large
        let big = vec![ScannedCandidate {
            file_path: "Ridge Racer (USA) (Track 1).bin".to_string(),
            file_name: "Ridge Racer (USA) (Track 1).bin".to_string(),
            archive_member: None,
            size: 40_000_000,
            crc: None,
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("loose".to_string()),
        }];
        let out = match_candidates(&psx_roms, &big);
        assert_eq!(out.updates[0].mismatch_reason.as_deref(), Some("hash_skipped_large"));

        // 5. Duplicate hash copy falling back onto another ROM by title -> duplicate_hash_fallback
        let dup_roms = vec![
            make_rom(10, "Game Alpha (USA)", "Game Alpha (USA).sfc", 1024, "aaaaaaaa", None),
            make_rom(11, "Game Alpha (USA) (Rev 1)", "Game Alpha (USA) (Rev 1).sfc", 1024, "bbbbbbbb", None),
        ];
        let dup_cands = vec![
            ScannedCandidate {
                file_path: "Game Alpha (USA).sfc".to_string(),
                file_name: "Game Alpha (USA).sfc".to_string(),
                archive_member: None,
                size: 1024,
                crc: Some("aaaaaaaa".to_string()),
                md5: None,
                sha1: None,
                headerless_size: None,
                headerless_crc: None,
                headerless_md5: None,
                headerless_sha1: None,
                disc_game_id: None,
                disc_num: None,
                disc_rev: None,
                disc_title: None,
                verified_format: Some("loose".to_string()),
            },
            ScannedCandidate {
                file_path: "Game Alpha (USA) (Copy).sfc".to_string(),
                file_name: "Game Alpha (USA) (Copy).sfc".to_string(),
                archive_member: None,
                size: 1024,
                crc: Some("aaaaaaaa".to_string()),
                md5: None,
                sha1: None,
                headerless_size: None,
                headerless_crc: None,
                headerless_md5: None,
                headerless_sha1: None,
                disc_game_id: None,
                disc_num: None,
                disc_rev: None,
                disc_title: None,
                verified_format: Some("loose".to_string()),
            },
        ];
        let out = match_candidates(&dup_roms, &dup_cands);
        assert_eq!(out.updates[0].status, "have");
        assert_eq!(out.updates[1].status, "bad_hash");
        assert_eq!(out.updates[1].match_method.as_deref(), Some("title_fuzzy"));
        assert_eq!(
            out.updates[1].mismatch_reason.as_deref(),
            Some("duplicate_hash_fallback")
        );
    }
}
