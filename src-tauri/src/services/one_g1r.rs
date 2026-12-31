use crate::services::classify::classify_rom;
use crate::services::dat_parser::extract_revision_score;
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

pub struct OneG1RGameCandidate<'a> {
    pub id: i64,
    pub system_id: i64,
    pub name: &'a str,
    pub clone_of: Option<&'a str>,
    pub parent_game_id: Option<i64>,
    pub region: &'a str,
    pub languages: &'a str,
    pub classification: &'a str,
    pub revision_score: i32,
    pub disc_number: Option<i32>,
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

fn extract_part_key(game_name: &str, disc_number: Option<i32>) -> String {
    if let Some(d) = disc_number {
        return format!("disc {}", d);
    }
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

fn language_tiebreak(languages: &str) -> u8 {
    let lower = languages.to_lowercase();
    if lower.is_empty() || lower.split(',').any(|l| l.trim() == "en") {
        0
    } else {
        1
    }
}

pub fn select_1g1r_game_ids<'a, I>(candidates: I, region_order_raw: &str) -> HashSet<i64>
where
    I: IntoIterator<Item = OneG1RGameCandidate<'a>>,
{
    let items: Vec<OneG1RGameCandidate<'a>> = candidates.into_iter().collect();
    let order = parse_region_order(region_order_raw);

    // Map (system_id, lowercase_name) -> parent_key so cloneof chains resolve cleanly
    let mut name_to_id: HashMap<(i64, String), i64> = HashMap::new();
    let mut parent_by_id: HashMap<i64, i64> = HashMap::new();
    for g in &items {
        name_to_id.insert((g.system_id, g.name.to_lowercase()), g.id);
        if let Some(pid) = g.parent_game_id {
            parent_by_id.insert(g.id, pid);
        }
    }
    for g in &items {
        if let std::collections::hash_map::Entry::Vacant(e) = parent_by_id.entry(g.id) {
            if let Some(clone_name) = g.clone_of.filter(|s| !s.trim().is_empty()) {
                if let Some(&pid) = name_to_id.get(&(g.system_id, clone_name.to_lowercase())) {
                    if pid != g.id {
                        e.insert(pid);
                    }
                }
            }
        }
    }

    let find_root = |start_id: i64| -> i64 {
        let mut cur = start_id;
        let mut steps = 0usize;
        while let Some(&p) = parent_by_id.get(&cur) {
            if p == cur || steps >= 8 {
                break;
            }
            cur = p;
            steps += 1;
        }
        cur
    };

    let parents_with_children: HashSet<i64> = parent_by_id.values().copied().collect();

    #[derive(Hash, PartialEq, Eq)]
    enum GroupKey {
        ParentClone(i64, i64, String),
        Title(i64, String, String),
    }

    type RankTuple = (u8, usize, u8, Reverse<i32>, u8, i64);
    let mut best_by_group: HashMap<GroupKey, (RankTuple, i64)> = HashMap::new();

    for cand in &items {
        if matches!(cand.classification, "bios" | "prototype" | "hack") {
            continue;
        }

        let part_key = extract_part_key(cand.name, cand.disc_number);
        let root_id = find_root(cand.id);
        let has_clone_relation =
            root_id != cand.id || parents_with_children.contains(&cand.id);

        let group_key = if has_clone_relation {
            GroupKey::ParentClone(cand.system_id, root_id, part_key)
        } else {
            let title_key = normalize_title_key(cand.name);
            let group_title = if title_key.is_empty() {
                cand.name.to_lowercase()
            } else {
                title_key
            };
            GroupKey::Title(cand.system_id, group_title, part_key)
        };

        let class_rank: u8 = if cand.classification == "homebrew" {
            1
        } else {
            0
        };
        let reg_rank = region_priority(cand.region, &order);
        let lang_rank = language_tiebreak(cand.languages);
        let rev_score = cand.revision_score;
        let status_rank: u8 = match cand.status {
            "have" => 0,
            "partial" => 1,
            "bad_hash" => 2,
            _ => 3,
        };

        let rank = (
            class_rank,
            reg_rank,
            lang_rank,
            Reverse(rev_score),
            status_rank,
            cand.id,
        );
        match best_by_group.get(&group_key) {
            Some((best_rank, _)) if *best_rank <= rank => {}
            _ => {
                best_by_group.insert(group_key, (rank, cand.id));
            }
        }
    }

    best_by_group.into_values().map(|(_, id)| id).collect()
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
        let part_key = extract_part_key(cand.game_name, None);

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

    #[test]
    fn groups_parent_clone_games_using_cloneof_graph() {
        let games = vec![
            OneG1RGameCandidate {
                id: 1,
                system_id: 1,
                name: "Rockman X (Japan)",
                clone_of: None,
                parent_game_id: None,
                region: "Japan",
                languages: "Ja",
                classification: "retail",
                revision_score: 0,
                disc_number: None,
                status: "missing",
            },
            OneG1RGameCandidate {
                id: 2,
                system_id: 1,
                name: "Mega Man X (USA)",
                clone_of: Some("Rockman X (Japan)"),
                parent_game_id: Some(1),
                region: "USA",
                languages: "En",
                classification: "retail",
                revision_score: 0,
                disc_number: None,
                status: "missing",
            },
            OneG1RGameCandidate {
                id: 3,
                system_id: 1,
                name: "Mega Man X (Europe)",
                clone_of: Some("Rockman X (Japan)"),
                parent_game_id: Some(1),
                region: "Europe",
                languages: "En",
                classification: "retail",
                revision_score: 0,
                disc_number: None,
                status: "have",
            },
        ];

        let winners = select_1g1r_game_ids(games, "USA,World,Europe,Japan,Other");
        assert_eq!(winners.len(), 1);
        assert!(winners.contains(&2));
    }
}
