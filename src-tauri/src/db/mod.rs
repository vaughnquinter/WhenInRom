pub mod extras;
pub mod roms;
pub mod scan_cache;
pub mod settings;
pub mod systems;

use crate::error::AppResult;
use rusqlite::{params, Connection};
use std::path::Path;

pub type GlobalHashRow = (
    i64,
    i64,
    String,
    String,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<String>,
);

pub struct GlobalIngestRow {
    pub rom_id: i64,
    pub system_id: i64,
    pub system_name: String,
    pub game_name: String,
    pub rom_name: String,
    pub region: String,
    pub classification: String,
    pub size: Option<i64>,
    pub crc: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub serial: Option<String>,
}

pub struct Database {
    pub(crate) conn: Connection,
}

impl Database {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self { conn };
        db.init_schema()?;
        db.run_migrations()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self { conn };
        db.init_schema()?;
        db.run_migrations()?;
        Ok(db)
    }

    fn init_schema(&self) -> AppResult<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS systems (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                version TEXT NOT NULL DEFAULT '',
                dat_path TEXT NOT NULL,
                rom_folder TEXT,
                last_scanned TEXT,
                catalog_id TEXT,
                canonical_key TEXT
            );

            CREATE TABLE IF NOT EXISTS dat_roms (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                game_name TEXT NOT NULL,
                rom_name TEXT NOT NULL,
                region TEXT NOT NULL DEFAULT 'Unknown',
                size INTEGER,
                crc TEXT,
                md5 TEXT,
                sha1 TEXT,
                serial TEXT,
                status TEXT NOT NULL DEFAULT 'missing',
                matched_file_path TEXT,
                matched_file_size INTEGER,
                matched_crc TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_dat_roms_system ON dat_roms(system_id);
            CREATE INDEX IF NOT EXISTS idx_dat_roms_status ON dat_roms(system_id, status);
            CREATE INDEX IF NOT EXISTS idx_dat_roms_crc ON dat_roms(system_id, crc);
            CREATE INDEX IF NOT EXISTS idx_dat_roms_crc_only ON dat_roms(crc);
            CREATE INDEX IF NOT EXISTS idx_dat_roms_sha1 ON dat_roms(sha1);

            CREATE TABLE IF NOT EXISTS scanned_extras (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                file_path TEXT NOT NULL,
                file_name TEXT NOT NULL,
                archive_member TEXT,
                file_size INTEGER NOT NULL,
                crc TEXT,
                sha1 TEXT,
                reason TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_extras_system ON scanned_extras(system_id);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS scan_cache (
                file_path TEXT NOT NULL,
                archive_member TEXT NOT NULL DEFAULT '',
                file_size INTEGER NOT NULL,
                mtime_secs INTEGER NOT NULL,
                cand_size INTEGER NOT NULL,
                crc TEXT,
                md5 TEXT,
                sha1 TEXT,
                headerless_size INTEGER,
                headerless_crc TEXT,
                headerless_md5 TEXT,
                headerless_sha1 TEXT,
                disc_game_id TEXT,
                disc_num INTEGER,
                disc_rev INTEGER,
                disc_title TEXT,
                PRIMARY KEY (file_path, archive_member)
            );

            CREATE INDEX IF NOT EXISTS idx_scan_cache_path ON scan_cache(file_path);

            CREATE TABLE IF NOT EXISTS activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                kind TEXT NOT NULL,
                summary TEXT NOT NULL,
                details TEXT NOT NULL DEFAULT ''
            );",
        )?;

        // Seed default 7-Zip path if present on Windows
        let existing_7z: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'seven_zip_path'",
                [],
                |r| r.get(0),
            )
            .ok();
        if existing_7z.is_none() {
            let default_7z = if Path::new(r"C:\Program Files\7-Zip\7z.exe").exists() {
                r"C:\Program Files\7-Zip\7z.exe"
            } else {
                ""
            };
            self.conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES ('seven_zip_path', ?1)",
                params![default_7z],
            )?;
        }
        Ok(())
    }

    fn run_migrations(&mut self) -> AppResult<()> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            let has_serial = self.column_exists("dat_roms", "serial")?;
            if !has_serial {
                self.conn
                    .execute("ALTER TABLE dat_roms ADD COLUMN serial TEXT", [])?;
            }
            self.conn.execute_batch("PRAGMA user_version = 1;")?;
        }
        if version < 2 {
            if !self.column_exists("systems", "catalog_id")? {
                self.conn
                    .execute("ALTER TABLE systems ADD COLUMN catalog_id TEXT", [])?;
            }
            if !self.column_exists("systems", "canonical_key")? {
                self.conn
                    .execute("ALTER TABLE systems ADD COLUMN canonical_key TEXT", [])?;
            }
            self.prune_empty_unofficial_systems()?;
            self.normalize_and_merge_systems()?;
            self.conn.execute_batch(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_systems_canonical_key ON systems(canonical_key);
                 PRAGMA user_version = 2;",
            )?;
        }
        Ok(())
    }

    fn column_exists(&self, table: &str, column: &str) -> AppResult<bool> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for r in rows {
            if r?.eq_ignore_ascii_case(column) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSettings, ExtraFileView, ParsedDat, ParsedRomEntry};
    use crate::services::scanner::ScannedCandidate;
    use std::collections::{HashMap, HashSet};

    fn sample_entry(game_name: &str, rom_name: &str, region: &str, crc: &str) -> ParsedRomEntry {
        ParsedRomEntry {
            game_name: game_name.to_string(),
            rom_name: rom_name.to_string(),
            region: region.to_string(),
            size: Some(1024),
            crc: Some(crc.to_string()),
            md5: None,
            sha1: None,
            serial: None,
        }
    }

    #[test]
    fn migration_sets_user_version_to_two() {
        let db = Database::open_in_memory().unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 2);
        assert!(db.column_exists("dat_roms", "serial").unwrap());
        assert!(db.column_exists("systems", "catalog_id").unwrap());
        assert!(db.column_exists("systems", "canonical_key").unwrap());
    }

    #[test]
    fn migration_v2_merges_alias_duplicates_and_prunes_empty_unofficial() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let mut db = Database { conn };
        db.init_schema().unwrap();
        // Simulate a v1 database with alias duplicates and an empty Unofficial system
        db.conn
            .execute_batch(
                "INSERT INTO systems (id, name, dat_path, rom_folder) VALUES (1, 'SNES', 'dats/snes.dat', NULL);
                 INSERT INTO systems (id, name, dat_path, rom_folder) VALUES (2, 'Nintendo - Super Nintendo Entertainment System (No-Intro)', 'dats/nintendo_snes.dat', 'C:\\ROMs\\SNES');
                 INSERT INTO systems (id, name, dat_path, rom_folder) VALUES (3, 'Unofficial - Nintendo - Game Boy Advance', 'dats/unofficial_gba.dat', NULL);
                 PRAGMA user_version = 1;",
            )
            .unwrap();

        db.run_migrations().unwrap();

        let systems = db.get_systems().unwrap();
        assert_eq!(systems.len(), 1);
        assert_eq!(
            systems[0].name,
            "Nintendo - Super Nintendo Entertainment System"
        );
        assert_eq!(systems[0].rom_folder.as_deref(), Some("C:\\ROMs\\SNES"));
    }

    #[test]
    fn insert_get_and_replace_system() {
        let mut db = Database::open_in_memory().unwrap();
        let initial = ParsedDat {
            name: "Nintendo - SNES".to_string(),
            description: "No-Intro SNES".to_string(),
            version: "2026-01".to_string(),
            entries: vec![
                sample_entry("Chrono Trigger (USA)", "ct.sfc", "USA", "11111111"),
                sample_entry("Terranigma (Europe)", "terranigma.sfc", "Europe", "22222222"),
                sample_entry("Mother 2 (Japan)", "m2.sfc", "Japan", "33333333"),
                sample_entry("Tetris (World)", "tetris.sfc", "World", "44444444"),
                sample_entry("Monica (Brazil)", "monica.sfc", "Brazil", "55555555"),
            ],
        };

        let sys_id = db.insert_system("dats/snes.dat", &initial).unwrap();
        db.set_system_folder(sys_id, "C:\\NonExistentRomFolderForTest")
            .unwrap();

        let summary = db.get_system(sys_id).unwrap();
        assert_eq!(summary.total_roms, 5);
        assert_eq!(summary.missing_count, 5);
        assert_eq!(summary.have_count, 0);
        assert_eq!(summary.subcategories.len(), 5);

        let all = db.get_systems().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, summary.id);

        let updated = ParsedDat {
            name: "Nintendo - SNES".to_string(),
            description: "Updated SNES".to_string(),
            version: "2026-02".to_string(),
            entries: vec![sample_entry(
                "Chrono Trigger (USA)",
                "ct.sfc",
                "USA",
                "11111111",
            )],
        };
        db.replace_system_dat(sys_id, "dats/snes_v2.dat", &updated)
            .unwrap();

        let refreshed = db.get_system(sys_id).unwrap();
        assert_eq!(refreshed.id, sys_id);
        assert_eq!(refreshed.version, "2026-02");
        assert_eq!(refreshed.total_roms, 1);
        assert_eq!(
            refreshed.rom_folder.as_deref(),
            Some("C:\\NonExistentRomFolderForTest")
        );
    }

    #[test]
    fn get_system_applies_1g1r_consistently_with_get_systems() {
        let mut db = Database::open_in_memory().unwrap();
        let dat = ParsedDat {
            name: "Nintendo - SNES".to_string(),
            description: "SNES".to_string(),
            version: "2026".to_string(),
            entries: vec![
                sample_entry("Chrono Trigger (USA)", "ct_u.sfc", "USA", "11111111"),
                sample_entry("Chrono Trigger (Japan)", "ct_j.sfc", "Japan", "22222222"),
                sample_entry("[BIOS] Satellaview (Japan)", "bios.sfc", "Japan", "33333333"),
            ],
        };
        let sys_id = db.insert_system("dats/snes.dat", &dat).unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.one_g1r_enabled = true;
        db.save_settings(&settings).unwrap();

        let single = db.get_system(sys_id).unwrap();
        let all = db.get_systems().unwrap();
        assert_eq!(single.total_roms, 1);
        assert_eq!(all[0].total_roms, 1);
    }

    #[test]
    fn apply_scan_results_and_missing_roms() {
        let mut db = Database::open_in_memory().unwrap();
        let dat = ParsedDat {
            name: "Nintendo - NES".to_string(),
            description: "No-Intro NES".to_string(),
            version: "2026-01".to_string(),
            entries: vec![
                sample_entry("Super Mario Bros. (USA)", "smb.nes", "USA", "aaaaaaaa"),
                sample_entry("Zelda (USA)", "zelda.nes", "USA", "bbbbbbbb"),
                sample_entry("Metroid (Europe)", "metroid.nes", "Europe", "cccccccc"),
            ],
        };
        let sys_id = db.insert_system("dats/nes.dat", &dat).unwrap();
        let roms = db.get_system_roms_raw(sys_id).unwrap();

        let mario_id = roms.iter().find(|r| r.rom_name == "smb.nes").unwrap().id;
        let zelda_id = roms.iter().find(|r| r.rom_name == "zelda.nes").unwrap().id;

        db.apply_scan_results(
            sys_id,
            "1700000000",
            &[
                (
                    mario_id,
                    "have".to_string(),
                    Some("R:\\NES\\smb.nes".to_string()),
                    Some(1024),
                    Some("aaaaaaaa".to_string()),
                ),
                (
                    zelda_id,
                    "bad_hash".to_string(),
                    Some("R:\\NES\\zelda.nes".to_string()),
                    Some(1024),
                    Some("deadbeef".to_string()),
                ),
            ],
            &[(
                "R:\\NES\\unknown.nes".to_string(),
                "unknown.nes".to_string(),
                None,
                512,
                Some("99999999".to_string()),
                None,
                "Not found in DAT".to_string(),
            )],
        )
        .unwrap();

        let summary = db.get_system(sys_id).unwrap();
        assert_eq!(summary.have_count, 1);
        assert_eq!(summary.bad_hash_count, 1);
        assert_eq!(summary.missing_count, 1);
        assert_eq!(summary.extra_count, 1);

        let empty_hidden = HashSet::new();
        let missing_all = db
            .get_all_missing_roms(None, None, &empty_hidden, None)
            .unwrap();
        assert_eq!(missing_all.len(), 2);

        let missing_usa = db
            .get_all_missing_roms(Some("Zelda"), Some("USA"), &empty_hidden, Some(10))
            .unwrap();
        assert_eq!(missing_usa.len(), 1);
        assert_eq!(missing_usa[0].status, "bad_hash");
    }

    #[test]
    fn get_extras_classifies_duplicates_wrong_system_and_filenames() {
        let mut db = Database::open_in_memory().unwrap();
        let sys1 = db
            .insert_system(
                "dats/sys1.dat",
                &ParsedDat {
                    name: "System One".to_string(),
                    description: "".to_string(),
                    version: "".to_string(),
                    entries: vec![sample_entry("Game A (USA)", "a.bin", "USA", "1111aaaa")],
                },
            )
            .unwrap();
        let _sys2 = db
            .insert_system(
                "dats/sys2.dat",
                &ParsedDat {
                    name: "System Two".to_string(),
                    description: "".to_string(),
                    version: "".to_string(),
                    entries: vec![sample_entry("Game B (USA)", "b.bin", "USA", "2222bbbb")],
                },
            )
            .unwrap();

        let rom_a_id = db.get_system_roms_raw(sys1).unwrap()[0].id;
        db.apply_scan_results(
            sys1,
            "1700000001",
            &[(
                rom_a_id,
                "have".to_string(),
                Some("R:\\Sys1\\a.bin".to_string()),
                Some(1024),
                Some("1111aaaa".to_string()),
            )],
            &[
                (
                    "R:\\Sys1\\a_copy.bin".to_string(),
                    "a_copy.bin".to_string(),
                    None,
                    1024,
                    Some("1111aaaa".to_string()),
                    None,
                    "Not found in DAT".to_string(),
                ),
                (
                    "R:\\Sys1\\b.bin".to_string(),
                    "b.bin".to_string(),
                    None,
                    1024,
                    Some("2222bbbb".to_string()),
                    None,
                    "Not found in DAT".to_string(),
                ),
                (
                    "R:\\Sys1\\disc.chd".to_string(),
                    "disc.chd".to_string(),
                    None,
                    4096,
                    None,
                    None,
                    "Not found in DAT".to_string(),
                ),
                (
                    "R:\\Sys1\\mystery.bin".to_string(),
                    "mystery.bin".to_string(),
                    None,
                    256,
                    Some("dead0000".to_string()),
                    None,
                    "Not found in DAT".to_string(),
                ),
            ],
        )
        .unwrap();

        let extras = db.get_extras(Some(sys1)).unwrap();
        assert_eq!(extras.len(), 4);

        let by_name: HashMap<&str, &ExtraFileView> = extras
            .iter()
            .map(|e| (e.file_name.as_str(), e))
            .collect();
        assert_eq!(by_name["a_copy.bin"].classification, "duplicate");
        assert_eq!(by_name["b.bin"].classification, "wrong_system");
        assert_eq!(
            by_name["b.bin"].matched_system_name.as_deref(),
            Some("System Two")
        );
        assert_eq!(by_name["disc.chd"].classification, "disc_compressed");
        assert_eq!(by_name["mystery.bin"].classification, "unidentified");
    }

    #[test]
    fn settings_round_trip() {
        let mut db = Database::open_in_memory().unwrap();
        let custom = AppSettings {
            seven_zip_path: "C:\\Tools\\7z.exe".to_string(),
            chdman_path: "C:\\Tools\\chdman.exe".to_string(),
            ra_username: "player1".to_string(),
            ra_api_key: "secret".to_string(),
            main_rom_folder: "E:\\ROMs".to_string(),
            hide_empty_consoles: true,
            one_g1r_enabled: true,
            one_g1r_region_order: "Europe,USA,World".to_string(),
            one_g1r_filter_imports: true,
        };
        db.save_settings(&custom).unwrap();
        let loaded = db.get_settings().unwrap();
        assert_eq!(loaded.seven_zip_path, custom.seven_zip_path);
        assert_eq!(loaded.chdman_path, custom.chdman_path);
        assert_eq!(loaded.ra_username, custom.ra_username);
        assert_eq!(loaded.ra_api_key, custom.ra_api_key);
        assert_eq!(loaded.main_rom_folder, custom.main_rom_folder);
        assert!(loaded.hide_empty_consoles);
        assert!(loaded.one_g1r_enabled);
        assert_eq!(loaded.one_g1r_region_order, custom.one_g1r_region_order);
        assert!(loaded.one_g1r_filter_imports);
    }

    #[test]
    fn scan_cache_upsert_and_invalidate() {
        let mut db = Database::open_in_memory().unwrap();
        let cand = ScannedCandidate {
            file_path: "R:\\SNES\\ct.sfc".to_string(),
            file_name: "ct.sfc".to_string(),
            archive_member: None,
            size: 1024,
            crc: Some("11111111".to_string()),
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
        };
        db.upsert_scan_cache(&[("R:\\SNES\\ct.sfc".to_string(), 1024, 123, vec![cand])])
            .unwrap();
        assert_eq!(db.load_scan_cache().unwrap().len(), 1);

        db.invalidate_scan_cache_paths(&["R:\\SNES\\ct.sfc".to_string()])
            .unwrap();
        assert!(db.load_scan_cache().unwrap().is_empty());
    }
}
