use crate::services::classify::classify_rom;
use crate::services::scanner::matcher::normalize_title_key;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

pub struct OneG1RCandidate<'a> {
    pub id: i64,
    pub system_id: i64,
    pub game_name: &'a str,
    pub rom_name: &'a str,
    pub region: &'a str,
    pub status: &'a str,
}

pub fn parse_region_order(raw: &str) -> Vec<String> {
    let parsed: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if parsed.is_empty() {
        vec![
            "usa".to_string(),
            "world".to_string(),
            "europe".to_string(),
            "japan".to_string(),
            "other".to_string(),
        ]
    } else {
        parsed
    }
}

fn extract_part_key(game_name: &str) -> String {
    let lower = game_name.to_lowercase();
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = after[..close].trim();
        if inside.starts_with("disc ")
            || inside.starts_with("disk ")
            || inside.starts_with("side ")
            || inside.starts_with("tape ")
        {
            return inside.to_string();
        }
        rest = &after[close + 1..];
    }
    String::new()
}

fn extract_revision_score(game_name: &str) -> i32 {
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

fn region_priority(region: &str, order: &[String]) -> usize {
    let reg_lower = region.to_lowercase();
    let mut other_idx = order.len();
    for (idx, pref) in order.iter().enumerate() {
        if pref == "other" || pref == "other regions" {
            other_idx = idx;
            continue;
        }
        if reg_lower.contains(pref.as_str()) {
            return idx;
        }
    }
    other_idx
}

pub fn select_1g1r_ids<'a, I>(candidates: I, region_order_raw: &str) -> HashSet<i64>
where
    I: IntoIterator<Item = OneG1RCandidate<'a>>,
{
    let order = parse_region_order(region_order_raw);
    type GroupKey = (i64, String, String);
    type RankTuple = (u8, usize, Reverse<i32>, u8, i64);
    let mut best_by_group: HashMap<GroupKey, (RankTuple, i64)> = HashMap::new();

    for cand in candidates {
        let class = classify_rom(cand.game_name, cand.rom_name);
        if matches!(class.as_str(), "bios" | "prototype" | "hack") {
            continue;
        }

        let title_key = normalize_title_key(cand.game_name);
        let group_title = if title_key.is_empty() {
            cand.game_name.to_lowercase()
        } else {
            title_key
        };
        let part_key = extract_part_key(cand.game_name);

        let class_rank: u8 = if class == "homebrew" { 1 } else { 0 };
        let reg_rank = region_priority(cand.region, &order);
        let rev_score = extract_revision_score(cand.game_name);
        let status_rank: u8 = match cand.status {
            "have" => 0,
            "bad_hash" => 1,
            _ => 2,
        };

        let rank = (class_rank, reg_rank, Reverse(rev_score), status_rank, cand.id);
        let group_key = (cand.system_id, group_title, part_key);

        match best_by_group.get(&group_key) {
            Some((best_rank, _)) if *best_rank <= rank => {}
            _ => {
                best_by_group.insert(group_key, (rank, cand.id));
            }
        }
    }

    best_by_group.into_values().map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_by_region_revision_and_preserves_discs() {
        let rows = vec![
            OneG1RCandidate {
                id: 1,
                system_id: 1,
                game_name: "Final Fantasy VII (Japan) (Disc 1)",
                rom_name: "ff7j1.bin",
                region: "Japan",
                status: "missing",
            },
            OneG1RCandidate {
                id: 2,
                system_id: 1,
                game_name: "Final Fantasy VII (USA) (Disc 1)",
                rom_name: "ff7u1.bin",
                region: "USA",
                status: "missing",
            },
            OneG1RCandidate {
                id: 3,
                system_id: 1,
                game_name: "Final Fantasy VII (USA) (Rev 1) (Disc 1)",
                rom_name: "ff7u1r1.bin",
                region: "USA",
                status: "missing",
            },
            OneG1RCandidate {
                id: 4,
                system_id: 1,
                game_name: "Final Fantasy VII (USA) (Disc 2)",
                rom_name: "ff7u2.bin",
                region: "USA",
                status: "missing",
            },
            OneG1RCandidate {
                id: 5,
                system_id: 1,
                game_name: "[BIOS] PlayStation (USA)",
                rom_name: "scph1001.bin",
                region: "USA",
                status: "missing",
            },
            OneG1RCandidate {
                id: 6,
                system_id: 1,
                game_name: "Secret Game (USA) (Proto)",
                rom_name: "secret.bin",
                region: "USA",
                status: "missing",
            },
        ];

        let winners = select_1g1r_ids(rows, "USA,World,Europe,Japan,Other");
        assert!(winners.contains(&3));
        assert!(winners.contains(&4));
        assert!(!winners.contains(&1));
        assert!(!winners.contains(&2));
        assert!(!winners.contains(&5));
        assert!(!winners.contains(&6));
    }
}
