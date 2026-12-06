use crate::db::Database;
use crate::error::lock_mutex;
use crate::models::SystemSummary;
use crate::services::catalog::match_folder_to_catalog;
use crate::services::scanner::filters::is_ignored_dir;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub fn folder_contains_files(folder: &str) -> bool {
    let p = Path::new(folder);
    if !p.exists() || !p.is_dir() {
        return false;
    }
    walkdir::WalkDir::new(p)
        .max_depth(3)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                return !is_ignored_dir(&name);
            }
            true
        })
        .filter_map(|e| e.ok())
        .any(|e| {
            if !e.file_type().is_file() {
                return false;
            }
            let ext = e
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            !matches!(
                ext.as_str(),
                "xml"
                    | "txt"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
                    | "mp4"
                    | "db"
                    | "ini"
                    | "cfg"
                    | "gsx"
                    | "pal"
                    | "sav"
                    | "srm"
                    | "state"
                    | "ss0"
                    | "ss1"
                    | "me"
                    | "deb"
            )
        })
}

pub fn populate_folder_status(systems: &mut [SystemSummary]) {
    for sys in systems {
        populate_single_folder_status(sys);
    }
}

pub fn populate_single_folder_status(system: &mut SystemSummary) {
    system.folder_has_files = system
        .rom_folder
        .as_deref()
        .map(folder_contains_files)
        .unwrap_or(false);
}

pub fn collect_populated_system_ids(systems: &[SystemSummary]) -> HashSet<i64> {
    systems
        .iter()
        .filter(|s| {
            s.rom_folder
                .as_deref()
                .map(folder_contains_files)
                .unwrap_or(false)
        })
        .map(|s| s.id)
        .collect()
}

pub fn collect_candidate_rom_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        if match_folder_to_catalog(name).is_some() {
            out.push((name.to_string(), p));
        } else {
            // Check 2nd level (e.g. Manufacturer/Console)
            let mut found_nested = false;
            if let Ok(sub_entries) = std::fs::read_dir(&p) {
                for sub in sub_entries.flatten() {
                    let sp = sub.path();
                    if !sp.is_dir() {
                        continue;
                    }
                    let Some(sub_name) = sp.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if sub_name.starts_with('.') || sub_name.starts_with('_') {
                        continue;
                    }
                    let combined = format!("{} - {}", name, sub_name);
                    if match_folder_to_catalog(&combined).is_some() {
                        out.push((combined, sp));
                        found_nested = true;
                    } else if match_folder_to_catalog(sub_name).is_some() {
                        out.push((sub_name.to_string(), sp));
                        found_nested = true;
                    }
                }
            }
            if !found_nested {
                out.push((name.to_string(), p));
            }
        }
    }
    out
}

pub fn scan_populated_alias_folders(main_folder: &str) -> HashMap<String, PathBuf> {
    let mut populated_by_system: HashMap<String, PathBuf> = HashMap::new();
    if main_folder.trim().is_empty() {
        return populated_by_system;
    }
    let root = PathBuf::from(main_folder);
    if !root.exists() || !root.is_dir() {
        return populated_by_system;
    }

    for (name, p) in collect_candidate_rom_dirs(&root) {
        let Some(cat) = match_folder_to_catalog(&name) else {
            continue;
        };
        let has_files = p.to_str().map(folder_contains_files).unwrap_or(false);
        if has_files {
            populated_by_system
                .entry(cat.system_name.to_lowercase())
                .or_insert(p);
        }
    }
    populated_by_system
}

pub fn reconcile_alias_folders_unlocked(db_arc: &Arc<Mutex<Database>>) -> bool {
    let (main_folder, mut systems) = {
        let Ok(db) = lock_mutex(db_arc) else {
            return false;
        };
        let main_folder = match db.get_settings() {
            Ok(s) if !s.main_rom_folder.trim().is_empty() => s.main_rom_folder,
            _ => return false,
        };
        let Ok(systems) = db.get_systems() else {
            return false;
        };
        (main_folder, systems)
    };

    populate_folder_status(&mut systems);
    let populated = scan_populated_alias_folders(&main_folder);
    if populated.is_empty() {
        return false;
    }

    let updates: Vec<(i64, String)> = systems
        .into_iter()
        .filter_map(|sys| {
            if sys.rom_folder.is_none() || !sys.folder_has_files {
                populated
                    .get(&sys.name.to_lowercase())
                    .map(|better_path| (sys.id, better_path.display().to_string()))
            } else {
                None
            }
        })
        .collect();

    if updates.is_empty() {
        return false;
    }

    let Ok(db) = lock_mutex(db_arc) else {
        return false;
    };
    let mut changed = false;
    for (id, folder_path) in updates {
        if db.set_system_folder(id, &folder_path).is_ok() {
            changed = true;
        }
    }
    changed
}
