pub mod collections;
pub mod emulators;
pub mod extras;
pub mod journal;
pub mod metadata;
pub mod pool;
pub mod ports;
pub mod roms;
pub mod scan_cache;
pub mod settings;
pub mod systems;

pub use pool::DbPool;

use crate::error::AppResult;
use crate::services::classify::classify_rom;
use crate::services::dat_parser::{extract_disc_number, extract_languages, extract_revision_score};
use rusqlite::{params, Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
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

        // Auto-backup v2 database before upgrading to v3
        if db_path.exists() {
            let current_ver: i64 = conn
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap_or(0);
            if current_ver > 0 && current_ver < 3 {
                let bak_path = db_path.with_file_name("wheninrom.db.v2.bak");
                if !bak_path.exists() {
                    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                    let _ = std::fs::copy(db_path, &bak_path);
                }
            }
        }

        let mut db = Self { conn };
        db.init_schema()?;
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_readonly(db_path: &Path) -> AppResult<Self> {
        let conn = Connection::open_with_flags(
            db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.execute_batch(
            "PRAGMA query_only = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(Self { conn })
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
                canonical_key TEXT,
                dat_etag TEXT,
                dat_last_checked TEXT,
                media_slug TEXT,
                ra_console_id INTEGER
            );

            CREATE TABLE IF NOT EXISTS games (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                clone_of TEXT,
                rom_of TEXT,
                parent_game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
                category TEXT NOT NULL DEFAULT '',
                region TEXT NOT NULL DEFAULT 'Unknown',
                languages TEXT NOT NULL DEFAULT '',
                revision_score INTEGER NOT NULL DEFAULT 0,
                disc_number INTEGER,
                classification TEXT NOT NULL DEFAULT 'retail',
                is_1g1r INTEGER NOT NULL DEFAULT 1,
                status TEXT NOT NULL DEFAULT 'missing',
                total_size INTEGER NOT NULL DEFAULT 0,
                matched_size INTEGER NOT NULL DEFAULT 0,
                rom_count INTEGER NOT NULL DEFAULT 0,
                matched_rom_count INTEGER NOT NULL DEFAULT 0,
                ra_game_id INTEGER,
                ra_achievement_count INTEGER,
                ra_status TEXT,
                boxart_status TEXT NOT NULL DEFAULT 'pending',
                is_favorite INTEGER NOT NULL DEFAULT 0,
                play_status TEXT,
                play_time_secs INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                last_played_at TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_games_system ON games(system_id);
            CREATE INDEX IF NOT EXISTS idx_games_1g1r ON games(system_id, is_1g1r);
            CREATE INDEX IF NOT EXISTS idx_games_status ON games(system_id, status);
            CREATE INDEX IF NOT EXISTS idx_games_class ON games(system_id, classification);
            CREATE INDEX IF NOT EXISTS idx_games_name ON games(system_id, name);
            CREATE INDEX IF NOT EXISTS idx_games_parent ON games(parent_game_id);

            CREATE TABLE IF NOT EXISTS roms (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                rom_name TEXT NOT NULL,
                size INTEGER,
                crc TEXT,
                md5 TEXT,
                sha1 TEXT,
                serial TEXT,
                status TEXT NOT NULL DEFAULT 'missing',
                matched_file_path TEXT,
                matched_file_size INTEGER,
                matched_crc TEXT,
                matched_md5 TEXT,
                matched_sha1 TEXT,
                verified_format TEXT,
                match_method TEXT,
                mismatch_reason TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_roms_game ON roms(game_id);
            CREATE INDEX IF NOT EXISTS idx_roms_system ON roms(system_id);
            CREATE INDEX IF NOT EXISTS idx_roms_status ON roms(system_id, status);
            CREATE INDEX IF NOT EXISTS idx_roms_crc ON roms(system_id, crc);
            CREATE INDEX IF NOT EXISTS idx_roms_crc_only ON roms(crc);
            CREATE INDEX IF NOT EXISTS idx_roms_sha1 ON roms(sha1);
            CREATE INDEX IF NOT EXISTS idx_roms_md5 ON roms(md5);
            CREATE INDEX IF NOT EXISTS idx_roms_serial ON roms(serial);

            CREATE VIRTUAL TABLE IF NOT EXISTS games_fts USING fts5(
                game_id UNINDEXED,
                system_id UNINDEXED,
                game_name,
                rom_names,
                crcs,
                serials,
                tokenize = 'unicode61 remove_diacritics 2'
            );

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
                verified_format TEXT,
                PRIMARY KEY (file_path, archive_member)
            );

            CREATE INDEX IF NOT EXISTS idx_scan_cache_path ON scan_cache(file_path);

            CREATE TABLE IF NOT EXISTS activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                kind TEXT NOT NULL,
                summary TEXT NOT NULL,
                details TEXT NOT NULL DEFAULT ''
            );

            -- Safety & transactional undo journal
            CREATE TABLE IF NOT EXISTS file_op_batches (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                action TEXT NOT NULL,
                summary TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'applied'
            );

            CREATE TABLE IF NOT EXISTS file_op_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                batch_id INTEGER NOT NULL REFERENCES file_op_batches(id) ON DELETE CASCADE,
                rom_id INTEGER,
                system_id INTEGER,
                op_type TEXT NOT NULL,
                source_path TEXT NOT NULL,
                target_path TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'applied',
                error TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_file_op_entries_batch ON file_op_entries(batch_id);

            -- Native PC port integration tables
            CREATE TABLE IF NOT EXISTS native_port_sources (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                provider TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                local_path TEXT,
                catalog_url TEXT,
                etag TEXT,
                last_synced TEXT
            );

            CREATE TABLE IF NOT EXISTS native_ports (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                port_key TEXT,
                project_name TEXT NOT NULL,
                kind TEXT NOT NULL,
                system_catalog_id TEXT,
                normalized_title_key TEXT NOT NULL,
                homepage_url TEXT,
                source_providers_json TEXT NOT NULL DEFAULT '[]',
                installed_via TEXT,
                local_launch_path TEXT
            );

            CREATE TABLE IF NOT EXISTS native_port_hashes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                port_id INTEGER NOT NULL REFERENCES native_ports(id) ON DELETE CASCADE,
                sha1 TEXT,
                md5 TEXT,
                crc TEXT,
                n64_id TEXT,
                disc_serial TEXT,
                requirement_label TEXT
            );

            CREATE TABLE IF NOT EXISTS game_native_ports (
                game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                port_id INTEGER NOT NULL REFERENCES native_ports(id) ON DELETE CASCADE,
                status TEXT NOT NULL,
                PRIMARY KEY (game_id, port_id)
            );

            CREATE INDEX IF NOT EXISTS idx_game_native_ports_game ON game_native_ports(game_id);
            CREATE INDEX IF NOT EXISTS idx_native_port_hashes_port ON native_port_hashes(port_id);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_native_port_sources_provider ON native_port_sources(provider);

            -- Phase 2 extension tables
            CREATE TABLE IF NOT EXISTS game_metadata (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                release_year INTEGER,
                genre TEXT,
                developer TEXT,
                publisher TEXT,
                overview TEXT,
                players TEXT,
                rating REAL,
                provider TEXT,
                provider_game_id TEXT,
                screenshots_json TEXT NOT NULL DEFAULT '[]',
                fetched_at TEXT
            );

            CREATE TABLE IF NOT EXISTS collections (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT 'custom',
                query_json TEXT,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS collection_games (
                collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                added_at TEXT NOT NULL,
                PRIMARY KEY (collection_id, game_id)
            );

            CREATE TABLE IF NOT EXISTS emulator_profiles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                exe_path TEXT NOT NULL,
                core_path TEXT,
                args_template TEXT NOT NULL DEFAULT '',
                extract_archives INTEGER NOT NULL DEFAULT 0,
                is_default INTEGER NOT NULL DEFAULT 0,
                last_used_at TEXT
            );

            CREATE TABLE IF NOT EXISTS native_port_launch_overrides (
                port_key TEXT PRIMARY KEY,
                custom_exe_path TEXT NOT NULL,
                custom_args TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS play_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                launch_kind TEXT NOT NULL,
                launcher_name TEXT NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT,
                duration_secs INTEGER NOT NULL DEFAULT 0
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

        let has_legacy_dat_roms = self.table_exists("dat_roms")?;

        if version < 2 {
            if !self.column_exists("systems", "catalog_id")? {
                self.conn
                    .execute("ALTER TABLE systems ADD COLUMN catalog_id TEXT", [])?;
            }
            if !self.column_exists("systems", "canonical_key")? {
                self.conn
                    .execute("ALTER TABLE systems ADD COLUMN canonical_key TEXT", [])?;
            }
            if has_legacy_dat_roms {
                if !self.column_exists("dat_roms", "serial")? {
                    self.conn
                        .execute("ALTER TABLE dat_roms ADD COLUMN serial TEXT", [])?;
                }
                self.prune_empty_unofficial_systems_legacy()?;
            }
        }

        if version < 3 {
            self.migrate_to_v3(has_legacy_dat_roms)?;
        }

        if version < 4 {
            for col in ["matched_sha1", "match_method", "mismatch_reason"] {
                if !self.column_exists("roms", col)? {
                    self.conn
                        .execute(&format!("ALTER TABLE roms ADD COLUMN {col} TEXT"), [])?;
                }
            }
            self.conn.execute_batch("PRAGMA user_version = 4;")?;
        }

        if version < 5 {
            if !self.column_exists("games", "ra_status")? {
                self.conn
                    .execute("ALTER TABLE games ADD COLUMN ra_status TEXT", [])?;
            }
            self.conn.execute_batch(
                "CREATE INDEX IF NOT EXISTS idx_game_native_ports_game ON game_native_ports(game_id);
                 CREATE INDEX IF NOT EXISTS idx_native_port_hashes_port ON native_port_hashes(port_id);
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_native_port_sources_provider ON native_port_sources(provider);",
            )?;
            self.backfill_system_catalog_metadata()?;
            self.seed_default_native_port_sources()?;
            self.conn.execute_batch("PRAGMA user_version = 5;")?;
        }

        if version < 6 {
            self.conn.execute(
                "INSERT OR IGNORE INTO native_port_sources (provider, enabled, catalog_url)
                 VALUES (
                    'awesome_decomp_games',
                    1,
                    'https://raw.githubusercontent.com/SubmitGame/awesome-decomp-games/main/data/games.json'
                 )",
                [],
            )?;
            self.conn.execute(
                "UPDATE native_port_sources
                 SET catalog_url = 'https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/finds.json'
                 WHERE provider = 'decompbuddy'
                   AND (catalog_url IS NULL
                        OR catalog_url = 'https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/plans.json')",
                [],
            )?;
            self.conn.execute(
                "UPDATE native_port_sources
                 SET catalog_url = NULL, enabled = 0
                 WHERE provider = 'recomplauncher'
                   AND catalog_url = 'https://raw.githubusercontent.com/elripalda/RecompLauncher/main/recomplauncher.json'",
                [],
            )?;
            self.conn.execute(
                "UPDATE native_port_sources
                 SET catalog_url = NULL, enabled = 0
                 WHERE provider = 'quiver'
                   AND catalog_url = 'https://raw.githubusercontent.com/QuiverLauncher/quiver-launcher/main/catalog.json'",
                [],
            )?;
            self.conn.execute_batch("PRAGMA user_version = 6;")?;
        }

        if version < 7 {
            if !self.column_exists("native_ports", "port_key")? {
                self.conn
                    .execute("ALTER TABLE native_ports ADD COLUMN port_key TEXT", [])?;
            }
            let tx = self.conn.transaction()?;
            struct NativePortMigrationRow {
                id: i64,
                system_catalog_id: Option<String>,
                normalized_title_key: String,
                project_name: String,
                homepage_url: Option<String>,
            }
            let mut existing_rows: Vec<NativePortMigrationRow> = Vec::new();
            {
                let mut stmt = tx.prepare(
                    "SELECT id, system_catalog_id, normalized_title_key, project_name, homepage_url
                     FROM native_ports
                     ORDER BY (installed_via IS NOT NULL) DESC, id ASC",
                )?;
                let iter = stmt.query_map([], |row| {
                    Ok(NativePortMigrationRow {
                        id: row.get(0)?,
                        system_catalog_id: row.get(1)?,
                        normalized_title_key: row.get(2)?,
                        project_name: row.get(3)?,
                        homepage_url: row.get(4)?,
                    })
                })?;
                for r in iter {
                    existing_rows.push(r?);
                }
            }
            let mut seen_keys: HashSet<String> = HashSet::new();
            for row in existing_rows {
                let key = crate::services::ports::compute_port_key(
                    row.system_catalog_id.as_deref().unwrap_or(""),
                    &row.normalized_title_key,
                    &row.project_name,
                    row.homepage_url.as_deref(),
                );
                if seen_keys.insert(key.clone()) {
                    tx.execute(
                        "UPDATE native_ports SET port_key = ?1 WHERE id = ?2",
                        params![key, row.id],
                    )?;
                } else {
                    tx.execute("DELETE FROM native_ports WHERE id = ?1", params![row.id])?;
                }
            }
            tx.execute_batch(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_native_ports_key ON native_ports(port_key);
                 PRAGMA user_version = 7;",
            )?;
            tx.commit()?;
        }

        if version < 8 {
            for (col, ddl) in [
                ("is_favorite", "INTEGER NOT NULL DEFAULT 0"),
                ("play_status", "TEXT"),
                ("play_time_secs", "INTEGER NOT NULL DEFAULT 0"),
                ("play_count", "INTEGER NOT NULL DEFAULT 0"),
                ("last_played_at", "TEXT"),
            ] {
                if !self.column_exists("games", col)? {
                    self.conn
                        .execute(&format!("ALTER TABLE games ADD COLUMN {col} {ddl}"), [])?;
                }
            }
            for (col, ddl) in [
                ("provider", "TEXT"),
                ("provider_game_id", "TEXT"),
                ("screenshots_json", "TEXT NOT NULL DEFAULT '[]'"),
                ("fetched_at", "TEXT"),
            ] {
                if !self.column_exists("game_metadata", col)? {
                    self.conn.execute(
                        &format!("ALTER TABLE game_metadata ADD COLUMN {col} {ddl}"),
                        [],
                    )?;
                }
            }
            for (col, ddl) in [
                ("extract_archives", "INTEGER NOT NULL DEFAULT 0"),
                ("last_used_at", "TEXT"),
            ] {
                if !self.column_exists("emulator_profiles", col)? {
                    self.conn.execute(
                        &format!("ALTER TABLE emulator_profiles ADD COLUMN {col} {ddl}"),
                        [],
                    )?;
                }
            }
            self.conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS native_port_launch_overrides (
                    port_key TEXT PRIMARY KEY,
                    custom_exe_path TEXT NOT NULL,
                    custom_args TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS play_sessions (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                    launch_kind TEXT NOT NULL,
                    launcher_name TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    duration_secs INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_play_sessions_game ON play_sessions(game_id);
                CREATE INDEX IF NOT EXISTS idx_games_favorite ON games(is_favorite);
                CREATE INDEX IF NOT EXISTS idx_games_play_status ON games(play_status);
                PRAGMA user_version = 8;",
            )?;
        }

        if !self.column_exists("scan_cache", "verified_format")? {
            self.conn
                .execute("ALTER TABLE scan_cache ADD COLUMN verified_format TEXT", [])?;
        }

        Ok(())
    }

    fn backfill_system_catalog_metadata(&self) -> AppResult<()> {
        let mut updates: Vec<(i64, &'static str, Option<i64>)> = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT id, catalog_id FROM systems
                 WHERE catalog_id IS NOT NULL AND (media_slug IS NULL OR ra_console_id IS NULL)",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, cat_id) = r?;
                if let Some(entry) = crate::services::catalog::find_catalog_by_id(&cat_id) {
                    updates.push((id, entry.media_slug, entry.ra_console_id));
                }
            }
        }
        for (id, media_slug, ra_console_id) in updates {
            self.conn.execute(
                "UPDATE systems
                 SET media_slug = COALESCE(media_slug, ?1),
                     ra_console_id = COALESCE(ra_console_id, ?2)
                 WHERE id = ?3",
                params![media_slug, ra_console_id, id],
            )?;
        }
        Ok(())
    }

    fn seed_default_native_port_sources(&self) -> AppResult<()> {
        let defaults: [(&str, i64, Option<&str>); 5] = [
            (
                "awesome_decomp_games",
                1,
                Some("https://raw.githubusercontent.com/SubmitGame/awesome-decomp-games/main/data/games.json"),
            ),
            (
                "decompbuddy",
                1,
                Some("https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/finds.json"),
            ),
            ("fallback_catalog", 1, None),
            ("recomplauncher", 0, None),
            ("quiver", 0, None),
        ];
        for (provider, enabled, catalog_url) in defaults {
            self.conn.execute(
                "INSERT OR IGNORE INTO native_port_sources (provider, enabled, catalog_url)
                 VALUES (?1, ?2, ?3)",
                params![provider, enabled, catalog_url],
            )?;
        }
        Ok(())
    }

    fn migrate_to_v3(&mut self, has_legacy_dat_roms: bool) -> AppResult<()> {
        for (col, ty) in [
            ("dat_etag", "TEXT"),
            ("dat_last_checked", "TEXT"),
            ("media_slug", "TEXT"),
            ("ra_console_id", "INTEGER"),
        ] {
            if !self.column_exists("systems", col)? {
                self.conn
                    .execute(&format!("ALTER TABLE systems ADD COLUMN {col} {ty}"), [])?;
            }
        }

        if has_legacy_dat_roms {
            let tx = self.conn.transaction()?;
            struct LegacyRomRow {
                id: i64,
                system_id: i64,
                game_name: String,
                rom_name: String,
                region: String,
                size: Option<i64>,
                crc: Option<String>,
                md5: Option<String>,
                sha1: Option<String>,
                serial: Option<String>,
                status: String,
                matched_file_path: Option<String>,
                matched_file_size: Option<i64>,
                matched_crc: Option<String>,
            }
            let mut rows = Vec::new();
            {
                let mut stmt = tx.prepare(
                    "SELECT id, system_id, game_name, rom_name, region, size, crc, md5, sha1, serial,
                            status, matched_file_path, matched_file_size, matched_crc
                     FROM dat_roms
                     ORDER BY system_id ASC, game_name ASC, id ASC",
                )?;
                let iter = stmt.query_map([], |row| {
                    Ok(LegacyRomRow {
                        id: row.get(0)?,
                        system_id: row.get(1)?,
                        game_name: row.get(2)?,
                        rom_name: row.get(3)?,
                        region: row.get(4)?,
                        size: row.get(5)?,
                        crc: row.get(6)?,
                        md5: row.get(7)?,
                        sha1: row.get(8)?,
                        serial: row.get(9)?,
                        status: row.get(10)?,
                        matched_file_path: row.get(11)?,
                        matched_file_size: row.get(12)?,
                        matched_crc: row.get(13)?,
                    })
                })?;
                for r in iter {
                    rows.push(r?);
                }
            }

            let mut game_ids: HashMap<(i64, String), i64> = HashMap::new();
            let mut system_ids_seen: HashSet<i64> = HashSet::new();
            {
                let mut ins_game = tx.prepare(
                    "INSERT INTO games (
                        system_id, name, description, region, languages, revision_score,
                        disc_number, classification, is_1g1r, status
                     ) VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, ?7, 1, 'missing')",
                )?;
                let mut ins_rom = tx.prepare(
                    "INSERT INTO roms (
                        id, game_id, system_id, rom_name, size, crc, md5, sha1, serial,
                        status, matched_file_path, matched_file_size, matched_crc, verified_format
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                )?;

                for r in rows {
                    system_ids_seen.insert(r.system_id);
                    let key = (r.system_id, r.game_name.clone());
                    let game_id = if let Some(&gid) = game_ids.get(&key) {
                        gid
                    } else {
                        let langs = extract_languages(&r.game_name);
                        let rev = extract_revision_score(&r.game_name);
                        let disc = extract_disc_number(&r.game_name);
                        let class = classify_rom(&r.game_name, &r.rom_name);
                        ins_game.execute(params![
                            r.system_id,
                            r.game_name,
                            r.region,
                            langs,
                            rev,
                            disc,
                            class,
                        ])?;
                        let gid = tx.last_insert_rowid();
                        game_ids.insert(key, gid);
                        gid
                    };
                    let fmt = r
                        .matched_file_path
                        .as_deref()
                        .map(infer_verified_format_from_path);
                    ins_rom.execute(params![
                        r.id,
                        game_id,
                        r.system_id,
                        r.rom_name,
                        r.size,
                        r.crc,
                        r.md5,
                        r.sha1,
                        r.serial,
                        r.status,
                        r.matched_file_path,
                        r.matched_file_size,
                        r.matched_crc,
                        fmt,
                    ])?;
                }
            }

            tx.execute_batch("DROP TABLE dat_roms;")?;
            tx.commit()?;

            for sid in system_ids_seen {
                self.recompute_game_rollups(sid)?;
                self.rebuild_games_fts_for_system(sid)?;
            }
            self.recompute_1g1r(None)?;
        }

        // Normalize / deduplicate systems and enforce unique canonical key
        self.normalize_and_merge_systems()?;
        self.conn.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_systems_canonical_key ON systems(canonical_key);
             PRAGMA user_version = 3;",
        )?;
        Ok(())
    }

    fn prune_empty_unofficial_systems_legacy(&mut self) -> AppResult<usize> {
        let mut candidates: Vec<(i64, String, String, Option<String>, i64)> = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT
                    s.id,
                    s.name,
                    s.dat_path,
                    s.rom_folder,
                    COALESCE((SELECT SUM(CASE WHEN r.status = 'have' THEN 1 ELSE 0 END) FROM dat_roms r WHERE r.system_id = s.id), 0)
                 FROM systems s",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?;
            for r in rows {
                candidates.push(r?);
            }
        }

        let to_delete: Vec<i64> = candidates
            .into_iter()
            .filter(|(_id, name, dat_path, rom_folder, have_count)| {
                crate::services::catalog::is_unofficial_dat(name, dat_path)
                    && rom_folder.as_deref().map(str::trim).unwrap_or("").is_empty()
                    && *have_count == 0
            })
            .map(|(id, _, _, _, _)| id)
            .collect();

        let deleted = to_delete.len();
        if deleted > 0 {
            let tx = self.conn.transaction()?;
            for id in to_delete {
                tx.execute("DELETE FROM systems WHERE id = ?1", params![id])?;
            }
            tx.commit()?;
        }
        Ok(deleted)
    }

    pub(crate) fn table_exists(&self, table: &str) -> AppResult<bool> {
        let exists: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )?;
        Ok(exists > 0)
    }

    pub(crate) fn column_exists(&self, table: &str, column: &str) -> AppResult<bool> {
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

pub fn infer_verified_format_from_path(raw: &str) -> String {
    let disk_path = raw.split(" :: ").next().unwrap_or(raw).trim();
    let ext = Path::new(disk_path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "zip" => "zip".to_string(),
        "7z" => "7z".to_string(),
        "chd" => "chd".to_string(),
        "rvz" | "wia" => "rvz".to_string(),
        "cso" | "zso" => "cso".to_string(),
        _ => "loose".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSettings, ExtraFileView, ParsedDat, ParsedGame, ParsedRomEntry};
    use crate::services::scanner::ScannedCandidate;
    use std::collections::HashMap;

    fn sample_game(game_name: &str, rom_name: &str, region: &str, crc: &str) -> ParsedGame {
        ParsedGame {
            name: game_name.to_string(),
            description: game_name.to_string(),
            clone_of: None,
            rom_of: None,
            category: String::new(),
            region: region.to_string(),
            languages: extract_languages(game_name),
            revision_score: extract_revision_score(game_name),
            disc_number: extract_disc_number(game_name),
            roms: vec![ParsedRomEntry {
                game_name: game_name.to_string(),
                rom_name: rom_name.to_string(),
                region: region.to_string(),
                size: Some(1024),
                crc: Some(crc.to_string()),
                md5: None,
                sha1: None,
                serial: None,
            }],
        }
    }

    #[test]
    fn fresh_db_sets_user_version_to_eight_with_fts5() {
        let db = Database::open_in_memory().unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 8);
        assert!(db.table_exists("games").unwrap());
        assert!(db.table_exists("roms").unwrap());
        assert!(db.table_exists("games_fts").unwrap());
        assert!(db.table_exists("file_op_batches").unwrap());
        assert!(db.table_exists("native_ports").unwrap());
        assert!(db.column_exists("native_ports", "port_key").unwrap());
        assert!(db.column_exists("games", "is_favorite").unwrap());
        assert!(db.column_exists("games", "play_status").unwrap());
        assert!(db.column_exists("games", "play_time_secs").unwrap());
        assert!(db.column_exists("game_metadata", "screenshots_json").unwrap());
        assert!(db.table_exists("native_port_launch_overrides").unwrap());
        assert!(db.table_exists("play_sessions").unwrap());
        assert!(!db.table_exists("dat_roms").unwrap());
        assert!(db.column_exists("roms", "matched_sha1").unwrap());
        assert!(db.column_exists("roms", "match_method").unwrap());
        assert!(db.column_exists("roms", "mismatch_reason").unwrap());
        assert!(db.column_exists("games", "ra_status").unwrap());
    }

    #[test]
    fn migrates_v4_db_to_v5_adds_ra_status_and_backfills_catalog_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wheninrom_v4.db");
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE systems (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    version TEXT NOT NULL DEFAULT '',
                    dat_path TEXT NOT NULL,
                    rom_folder TEXT,
                    last_scanned TEXT,
                    catalog_id TEXT,
                    canonical_key TEXT,
                    dat_etag TEXT,
                    dat_last_checked TEXT,
                    media_slug TEXT,
                    ra_console_id INTEGER
                 );
                 CREATE TABLE games (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    clone_of TEXT,
                    rom_of TEXT,
                    parent_game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
                    category TEXT NOT NULL DEFAULT '',
                    region TEXT NOT NULL DEFAULT 'Unknown',
                    languages TEXT NOT NULL DEFAULT '',
                    revision_score INTEGER NOT NULL DEFAULT 0,
                    disc_number INTEGER,
                    classification TEXT NOT NULL DEFAULT 'retail',
                    is_1g1r INTEGER NOT NULL DEFAULT 1,
                    status TEXT NOT NULL DEFAULT 'missing',
                    total_size INTEGER NOT NULL DEFAULT 0,
                    matched_size INTEGER NOT NULL DEFAULT 0,
                    rom_count INTEGER NOT NULL DEFAULT 0,
                    matched_rom_count INTEGER NOT NULL DEFAULT 0,
                    ra_game_id INTEGER,
                    ra_achievement_count INTEGER,
                    boxart_status TEXT NOT NULL DEFAULT 'pending'
                 );
                 INSERT INTO systems (name, dat_path, catalog_id, canonical_key)
                 VALUES ('Nintendo - Nintendo 64', 'dats/n64.dat', 'n64', 'catalog:n64');
                 PRAGMA user_version = 4;",
            )
            .unwrap();
        }

        let db = Database::open(&db_path).unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 8);
        assert!(db.column_exists("games", "ra_status").unwrap());
        let (slug, ra_id): (Option<String>, Option<i64>) = db
            .conn
            .query_row(
                "SELECT media_slug, ra_console_id FROM systems WHERE catalog_id = 'n64'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(slug.as_deref(), Some("Nintendo - Nintendo 64"));
        assert_eq!(ra_id, Some(2));
        let source_count: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM native_port_sources", [], |r| r.get(0))
            .unwrap();
        assert!(source_count >= 5);
    }

    #[test]
    fn migrates_v5_db_to_v6_updates_native_port_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wheninrom_v5.db");
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE native_port_sources (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    provider TEXT NOT NULL,
                    enabled INTEGER NOT NULL DEFAULT 1,
                    local_path TEXT,
                    catalog_url TEXT,
                    etag TEXT,
                    last_synced TEXT
                 );
                 CREATE UNIQUE INDEX idx_native_port_sources_provider ON native_port_sources(provider);
                 INSERT INTO native_port_sources (provider, enabled, catalog_url) VALUES
                    ('recomplauncher', 1, 'https://raw.githubusercontent.com/elripalda/RecompLauncher/main/recomplauncher.json'),
                    ('quiver', 1, 'https://raw.githubusercontent.com/QuiverLauncher/quiver-launcher/main/catalog.json'),
                    ('decompbuddy', 1, 'https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/plans.json'),
                    ('fallback_catalog', 1, NULL);
                 PRAGMA user_version = 5;",
            )
            .unwrap();
        }

        let db = Database::open(&db_path).unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 8);

        let get_src = |provider: &str| -> (i64, Option<String>) {
            db.conn
                .query_row(
                    "SELECT enabled, catalog_url FROM native_port_sources WHERE provider = ?1",
                    params![provider],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap()
        };

        assert_eq!(
            get_src("awesome_decomp_games"),
            (
                1,
                Some("https://raw.githubusercontent.com/SubmitGame/awesome-decomp-games/main/data/games.json".to_string())
            )
        );
        assert_eq!(
            get_src("decompbuddy"),
            (
                1,
                Some("https://raw.githubusercontent.com/TanookiStudios/decomp-buddy/main/finds.json".to_string())
            )
        );
        assert_eq!(get_src("recomplauncher"), (0, None));
        assert_eq!(get_src("quiver"), (0, None));
        assert_eq!(get_src("fallback_catalog"), (1, None));
    }

    #[test]
    fn mark_roms_matched_refreshes_native_port_status() {
        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/gba.dat",
                &ParsedDat {
                    name: "Nintendo - Game Boy Advance".to_string(),
                    description: "GBA".to_string(),
                    version: "1.0".to_string(),
                    games: vec![sample_game(
                        "Legend of Zelda, The - The Minish Cap (USA)",
                        "Legend of Zelda, The - The Minish Cap (USA).gba",
                        "USA",
                        "abcebbb1",
                    )],
                },
            )
            .unwrap();
        db.conn
            .execute(
                "UPDATE systems SET catalog_id = 'gba' WHERE id = ?1",
                params![sys_id],
            )
            .unwrap();

        let (game_id, rom_id): (i64, i64) = db
            .conn
            .query_row(
                "SELECT game_id, id FROM roms WHERE system_id = ?1 LIMIT 1",
                params![sys_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();

        db.replace_native_ports_and_rematch(&[crate::services::ports::MergedNativePort {
            project_name: "MinishCapRecomp".to_string(),
            kind: "recomp".to_string(),
            system_catalog_id: "gba".to_string(),
            normalized_title_key: crate::services::ports::normalize_port_title_key(
                "The Legend of Zelda: The Minish Cap",
            ),
            homepage_url: Some("https://github.com/mstan/MinishCapRecomp".to_string()),
            source_providers: vec!["awesome_decomp_games".to_string()],
            installed_via: None,
            local_launch_path: None,
            hashes: Vec::new(),
        }])
        .unwrap();

        let before_status: String = db
            .conn
            .query_row(
                "SELECT status FROM game_native_ports WHERE game_id = ?1",
                params![game_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(before_status, "rom_missing");

        db.mark_roms_matched(&[crate::db::roms::MatchedRomUpdate {
            rom_id,
            status: "have".to_string(),
            matched_file_path: "C:\\ROMs\\GBA\\MinishCap.gba".to_string(),
            matched_file_size: 16_777_216,
            matched_crc: Some("abcebbb1".to_string()),
            matched_md5: None,
            matched_sha1: None,
            match_method: Some("exact_crc".to_string()),
            mismatch_reason: None,
        }])
        .unwrap();

        let after_status: String = db
            .conn
            .query_row(
                "SELECT status FROM game_native_ports WHERE game_id = ?1",
                params![game_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after_status, "rom_verified_ready");
    }

    #[test]
    fn migrates_v3_db_to_v4_adds_mismatch_columns() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wheninrom_v3.db");
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE systems (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    version TEXT NOT NULL DEFAULT '',
                    dat_path TEXT NOT NULL,
                    rom_folder TEXT,
                    last_scanned TEXT,
                    catalog_id TEXT,
                    canonical_key TEXT,
                    dat_etag TEXT,
                    dat_last_checked TEXT,
                    media_slug TEXT,
                    ra_console_id INTEGER
                 );
                 CREATE TABLE games (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    clone_of TEXT,
                    rom_of TEXT,
                    parent_game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
                    category TEXT NOT NULL DEFAULT '',
                    region TEXT NOT NULL DEFAULT 'Unknown',
                    languages TEXT NOT NULL DEFAULT '',
                    revision_score INTEGER NOT NULL DEFAULT 0,
                    disc_number INTEGER,
                    classification TEXT NOT NULL DEFAULT 'retail',
                    is_1g1r INTEGER NOT NULL DEFAULT 1,
                    status TEXT NOT NULL DEFAULT 'missing',
                    total_size INTEGER NOT NULL DEFAULT 0,
                    matched_size INTEGER NOT NULL DEFAULT 0,
                    rom_count INTEGER NOT NULL DEFAULT 0,
                    matched_rom_count INTEGER NOT NULL DEFAULT 0,
                    ra_game_id INTEGER,
                    ra_achievement_count INTEGER,
                    boxart_status TEXT NOT NULL DEFAULT 'pending'
                 );
                 CREATE TABLE roms (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                    system_id INTEGER NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
                    rom_name TEXT NOT NULL,
                    size INTEGER,
                    crc TEXT,
                    md5 TEXT,
                    sha1 TEXT,
                    serial TEXT,
                    status TEXT NOT NULL DEFAULT 'missing',
                    matched_file_path TEXT,
                    matched_file_size INTEGER,
                    matched_crc TEXT,
                    matched_md5 TEXT,
                    verified_format TEXT
                 );
                 PRAGMA user_version = 3;",
            )
            .unwrap();
        }

        let db = Database::open(&db_path).unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 8);
        assert!(db.column_exists("roms", "matched_sha1").unwrap());
        assert!(db.column_exists("roms", "match_method").unwrap());
        assert!(db.column_exists("roms", "mismatch_reason").unwrap());
    }

    #[test]
    fn migrates_v2_db_file_to_v3_and_creates_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wheninrom.db");

        // Create a realistic v2 DB file
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE systems (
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
                 CREATE TABLE dat_roms (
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
                 INSERT INTO systems (id, name, dat_path, rom_folder) VALUES (1, 'Sony - PlayStation', 'dats/psx.dat', 'C:\\ROMs\\PSX');
                 INSERT INTO dat_roms (id, system_id, game_name, rom_name, region, size, crc, status, matched_file_path, matched_file_size, matched_crc)
                   VALUES (10, 1, 'Multi Track Game (USA)', 'Track 1.bin', 'USA', 1000, '11111111', 'have', 'C:\\ROMs\\PSX\\Track 1.bin', 1000, '11111111');
                 INSERT INTO dat_roms (id, system_id, game_name, rom_name, region, size, crc, status)
                   VALUES (11, 1, 'Multi Track Game (USA)', 'Track 2.bin', 'USA', 2000, '22222222', 'missing');
                 PRAGMA user_version = 2;",
            )
            .unwrap();
        }

        let db = Database::open(&db_path).unwrap();
        assert!(tmp.path().join("wheninrom.db.v2.bak").exists());

        let page = db
            .get_system_games(1, None, Some("Multi Track"), None, None, None, None, None, None, None, None, 0, 50)
            .unwrap();
        assert_eq!(page.total_count, 1);
        assert_eq!(page.items[0].status, "partial");
        assert_eq!(page.items[0].rom_count, 2);
        assert_eq!(page.items[0].matched_rom_count, 1);
        assert_eq!(page.items[0].total_size, 3000);
        assert_eq!(page.items[0].matched_size, 1000);
    }

    #[test]
    fn insert_get_replace_and_materialized_1g1r() {
        let mut db = Database::open_in_memory().unwrap();
        let dat = ParsedDat {
            name: "Nintendo - SNES".to_string(),
            description: "SNES".to_string(),
            version: "2026".to_string(),
            games: vec![
                sample_game("Chrono Trigger (USA)", "ct_u.sfc", "USA", "11111111"),
                sample_game("Chrono Trigger (Japan)", "ct_j.sfc", "Japan", "22222222"),
                sample_game("[BIOS] Satellaview (Japan)", "bios.sfc", "Japan", "33333333"),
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

        let page = db
            .get_system_games(sys_id, None, Some("Chrono"), None, None, None, None, None, None, None, None, 0, 50)
            .unwrap();
        assert_eq!(page.total_count, 1);
        assert_eq!(page.items[0].name, "Chrono Trigger (USA)");

        let fts_hits = db.search_all_roms("Chrono", 10).unwrap();
        assert_eq!(fts_hits.len(), 2);
        assert!(fts_hits.iter().any(|r| r.game_name == "Chrono Trigger (USA)"));
    }

    #[test]
    fn apply_scan_results_and_missing_roms() {
        let mut db = Database::open_in_memory().unwrap();
        let dat = ParsedDat {
            name: "Nintendo - NES".to_string(),
            description: "No-Intro NES".to_string(),
            version: "2026-01".to_string(),
            games: vec![
                sample_game("Super Mario Bros. (USA)", "smb.nes", "USA", "aaaaaaaa"),
                sample_game("Zelda (USA)", "zelda.nes", "USA", "bbbbbbbb"),
                sample_game("Metroid (Europe)", "metroid.nes", "Europe", "cccccccc"),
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
                crate::services::scanner::ScanUpdateRow {
                    rom_id: mario_id,
                    status: "have".to_string(),
                    matched_file_path: Some("R:\\NES\\smb.nes".to_string()),
                    matched_file_size: Some(1024),
                    matched_crc: Some("aaaaaaaa".to_string()),
                    matched_md5: None,
                    matched_sha1: Some("1111111111111111111111111111111111111111".to_string()),
                    verified_format: Some("loose".to_string()),
                    match_method: Some("exact_crc".to_string()),
                    mismatch_reason: None,
                },
                crate::services::scanner::ScanUpdateRow {
                    rom_id: zelda_id,
                    status: "bad_hash".to_string(),
                    matched_file_path: Some("R:\\NES\\zelda.nes".to_string()),
                    matched_file_size: Some(1024),
                    matched_crc: Some("deadbeef".to_string()),
                    matched_md5: None,
                    matched_sha1: Some("2222222222222222222222222222222222222222".to_string()),
                    verified_format: Some("loose".to_string()),
                    match_method: Some("rom_name".to_string()),
                    mismatch_reason: Some("content_mismatch".to_string()),
                },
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
        assert_eq!(
            missing_usa[0].matched_sha1.as_deref(),
            Some("2222222222222222222222222222222222222222")
        );
        assert_eq!(missing_usa[0].match_method.as_deref(), Some("rom_name"));
        assert_eq!(
            missing_usa[0].mismatch_reason.as_deref(),
            Some("content_mismatch")
        );

        let games_page = db
            .get_system_games(sys_id, Some("bad_hash"), None, None, None, None, None, None, None, None, None, 0, 10)
            .unwrap();
        assert_eq!(games_page.items.len(), 1);
        assert_eq!(
            games_page.items[0].primary_mismatch_reason.as_deref(),
            Some("content_mismatch")
        );
        assert_eq!(
            games_page.items[0].primary_match_method.as_deref(),
            Some("rom_name")
        );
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
                    games: vec![sample_game("Game A (USA)", "a.bin", "USA", "1111aaaa")],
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
                    games: vec![sample_game("Game B (USA)", "b.bin", "USA", "2222bbbb")],
                },
            )
            .unwrap();

        let rom_a_id = db.get_system_roms_raw(sys1).unwrap()[0].id;
        db.apply_scan_results(
            sys1,
            "1700000001",
            &[crate::services::scanner::ScanUpdateRow {
                rom_id: rom_a_id,
                status: "have".to_string(),
                matched_file_path: Some("R:\\Sys1\\a.bin".to_string()),
                matched_file_size: Some(1024),
                matched_crc: Some("1111aaaa".to_string()),
                matched_md5: None,
                matched_sha1: None,
                verified_format: Some("loose".to_string()),
                match_method: Some("exact_crc".to_string()),
                mismatch_reason: None,
            }],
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
            dolphin_tool_path: "C:\\Tools\\DolphinTool.exe".to_string(),
            ra_username: "player1".to_string(),
            ra_api_key: "secret".to_string(),
            screenscraper_username: "ss_user".to_string(),
            screenscraper_password: "ss_pw".to_string(),
            screenscraper_dev_id: "ss_dev".to_string(),
            screenscraper_dev_password: "ss_dev_pw".to_string(),
            igdb_client_id: "igdb_id".to_string(),
            igdb_client_secret: "igdb_secret".to_string(),
            main_rom_folder: "E:\\ROMs".to_string(),
            library_mode: "external".to_string(),
            hide_empty_consoles: true,
            one_g1r_enabled: true,
            one_g1r_region_order: "Europe,USA,World".to_string(),
            one_g1r_filter_imports: true,
            inbox_folder: "E:\\Inbox".to_string(),
            inbox_mode: "notify".to_string(),
            theme: "light".to_string(),
            density: "compact".to_string(),
            dat_update_frequency: "weekly".to_string(),
            auto_fetch_boxart: true,
            auto_check_app_updates: false,
        };
        db.save_settings(&custom).unwrap();
        let loaded = db.get_settings().unwrap();
        assert_eq!(loaded.seven_zip_path, custom.seven_zip_path);
        assert_eq!(loaded.chdman_path, custom.chdman_path);
        assert_eq!(loaded.ra_username, custom.ra_username);
        assert_eq!(loaded.ra_api_key, custom.ra_api_key);
        assert_eq!(loaded.main_rom_folder, custom.main_rom_folder);
        assert_eq!(loaded.library_mode, "external");
        assert!(loaded.hide_empty_consoles);
        assert!(loaded.one_g1r_enabled);
        assert_eq!(loaded.one_g1r_region_order, custom.one_g1r_region_order);
        assert!(loaded.one_g1r_filter_imports);
    }

    #[test]
    fn migrates_v6_db_to_v7_backfills_port_key_and_deduplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wheninrom_v6.db");
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE native_ports (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    project_name TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    system_catalog_id TEXT,
                    normalized_title_key TEXT NOT NULL,
                    homepage_url TEXT,
                    source_providers_json TEXT NOT NULL DEFAULT '[]',
                    installed_via TEXT,
                    local_launch_path TEXT
                 );
                 INSERT INTO native_ports (id, project_name, kind, system_catalog_id, normalized_title_key, homepage_url, installed_via, local_launch_path) VALUES
                    (1, 'Zelda 64 Recompiled', 'recomp', 'n64', 'legendofzeldamajorasmask', 'http://www.github.com/Zelda64Recomp/Zelda64Recomp.git/', NULL, NULL),
                    (2, 'Zelda 64: Recompiled', 'recomp', 'n64', 'legendofzeldamajorasmask', 'https://github.com/zelda64recomp/zelda64recomp', 'recomplauncher', 'C:\\\\Games\\\\zelda.exe'),
                    (3, 'Offline Port', 'decomp', 'gba', 'minishcap', NULL, NULL, NULL);
                 PRAGMA user_version = 6;",
            )
            .unwrap();
        }

        let db = Database::open(&db_path).unwrap();
        let ver: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 8);
        assert!(db.column_exists("native_ports", "port_key").unwrap());

        let count: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM native_ports", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);

        let (kept_id, kept_key, kept_via): (i64, String, Option<String>) = db
            .conn
            .query_row(
                "SELECT id, port_key, installed_via FROM native_ports WHERE system_catalog_id = 'n64'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(kept_id, 2);
        assert_eq!(kept_via.as_deref(), Some("recomplauncher"));
        assert_eq!(
            kept_key,
            "n64::url::github.com/zelda64recomp/zelda64recomp"
        );

        let dup_res = db.conn.execute(
            "INSERT INTO native_ports (port_key, project_name, kind, system_catalog_id, normalized_title_key)
             VALUES (?1, 'Dup', 'recomp', 'n64', 'legendofzeldamajorasmask')",
            params![kept_key],
        );
        assert!(dup_res.is_err());
    }

    #[test]
    fn replace_native_ports_upserts_preserving_port_ids() {
        let mut db = Database::open_in_memory().unwrap();
        let make_port = |name: &str, sys: &str, title: &str, url: &str| {
            crate::services::ports::MergedNativePort {
                project_name: name.to_string(),
                kind: "recomp".to_string(),
                system_catalog_id: sys.to_string(),
                normalized_title_key: crate::services::ports::normalize_port_title_key(title),
                homepage_url: Some(url.to_string()),
                source_providers: vec!["fallback_catalog".to_string()],
                installed_via: None,
                local_launch_path: None,
                hashes: Vec::new(),
            }
        };

        let first = vec![
            make_port(
                "Port Alpha",
                "n64",
                "Alpha Game",
                "https://github.com/example/alpha",
            ),
            make_port(
                "Port Beta",
                "gba",
                "Beta Game",
                "https://github.com/example/beta",
            ),
        ];
        db.replace_native_ports_and_rematch(&first).unwrap();

        let alpha_id_before: i64 = db
            .conn
            .query_row(
                "SELECT id FROM native_ports WHERE project_name = 'Port Alpha'",
                [],
                |r| r.get(0),
            )
            .unwrap();

        let mut alpha_updated = make_port(
            "Port Alpha v2",
            "n64",
            "Alpha Game",
            "https://github.com/example/alpha",
        );
        alpha_updated.installed_via = Some("recomplauncher".to_string());
        let second = vec![
            alpha_updated,
            make_port(
                "Port Gamma",
                "psx",
                "Gamma Game",
                "https://github.com/example/gamma",
            ),
        ];
        db.replace_native_ports_and_rematch(&second).unwrap();

        let (alpha_id_after, alpha_name, alpha_via): (i64, String, Option<String>) = db
            .conn
            .query_row(
                "SELECT id, project_name, installed_via FROM native_ports WHERE system_catalog_id = 'n64'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(alpha_id_after, alpha_id_before);
        assert_eq!(alpha_name, "Port Alpha v2");
        assert_eq!(alpha_via.as_deref(), Some("recomplauncher"));

        let beta_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM native_ports WHERE system_catalog_id = 'gba'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(beta_count, 0);

        let gamma_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM native_ports WHERE system_catalog_id = 'psx'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(gamma_count, 1);
    }

    #[test]
    fn replace_system_dat_preserves_metadata_collections_boxart_and_rematches_ports() {
        let mut db = Database::open_in_memory().unwrap();
        let dat_v1 = ParsedDat {
            name: "Nintendo - Game Boy Advance".to_string(),
            description: "GBA".to_string(),
            version: "1.0".to_string(),
            games: vec![sample_game(
                "Legend of Zelda, The - The Minish Cap (USA)",
                "minish.gba",
                "USA",
                "abcebbb1",
            )],
        };
        let sys_id = db.insert_system("dats/gba.dat", &dat_v1).unwrap();
        let game_id_v1: i64 = db
            .conn
            .query_row(
                "SELECT id FROM games WHERE system_id = ?1 LIMIT 1",
                params![sys_id],
                |r| r.get(0),
            )
            .unwrap();

        db.conn
            .execute(
                "UPDATE games SET boxart_status = 'cached' WHERE id = ?1",
                params![game_id_v1],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO game_metadata (game_id, release_year, genre, developer, publisher, overview, players, rating)
                 VALUES (?1, 2004, 'Action-Adventure', 'Capcom', 'Nintendo', 'Great game', '1', 9.2)",
                params![game_id_v1],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO collections (name, kind, created_at) VALUES ('Favorites', 'favorites', '1700000000')",
                [],
            )
            .unwrap();
        let col_id = db.conn.last_insert_rowid();
        db.conn
            .execute(
                "INSERT INTO collection_games (collection_id, game_id, added_at) VALUES (?1, ?2, '1700000001')",
                params![col_id, game_id_v1],
            )
            .unwrap();
        db.replace_native_ports_and_rematch(&[crate::services::ports::MergedNativePort {
            project_name: "MinishCapRecomp".to_string(),
            kind: "recomp".to_string(),
            system_catalog_id: "gba".to_string(),
            normalized_title_key: crate::services::ports::normalize_port_title_key(
                "The Legend of Zelda: The Minish Cap",
            ),
            homepage_url: Some("https://github.com/mstan/MinishCapRecomp".to_string()),
            source_providers: vec!["awesome_decomp_games".to_string()],
            installed_via: None,
            local_launch_path: None,
            hashes: Vec::new(),
        }])
        .unwrap();

        let dat_v2 = ParsedDat {
            name: "Nintendo - Game Boy Advance".to_string(),
            description: "GBA v2".to_string(),
            version: "2.0".to_string(),
            games: vec![
                sample_game(
                    "Legend of Zelda, The - The Minish Cap (USA)",
                    "minish.gba",
                    "USA",
                    "abcebbb1",
                ),
                sample_game("Metroid Fusion (USA)", "fusion.gba", "USA", "12345678"),
            ],
        };
        db.replace_system_dat(sys_id, "dats/gba.dat", &dat_v2).unwrap();

        let (game_id_v2, boxart): (i64, String) = db
            .conn
            .query_row(
                "SELECT id, boxart_status FROM games
                 WHERE system_id = ?1 AND name = 'Legend of Zelda, The - The Minish Cap (USA)'",
                params![sys_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(boxart, "cached");

        let (year, dev): (i64, String) = db
            .conn
            .query_row(
                "SELECT release_year, developer FROM game_metadata WHERE game_id = ?1",
                params![game_id_v2],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(year, 2004);
        assert_eq!(dev, "Capcom");

        let col_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
                params![col_id, game_id_v2],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(col_count, 1);

        let port_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM game_native_ports WHERE game_id = ?1",
                params![game_id_v2],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(port_count, 1);
    }

    #[test]
    fn rematch_game_native_ports_for_system_only_touches_target_system() {
        let mut db = Database::open_in_memory().unwrap();
        let gba_id = db
            .insert_system(
                "dats/gba.dat",
                &ParsedDat {
                    name: "Nintendo - Game Boy Advance".to_string(),
                    description: "GBA".to_string(),
                    version: "1.0".to_string(),
                    games: vec![sample_game(
                        "Legend of Zelda, The - The Minish Cap (USA)",
                        "minish.gba",
                        "USA",
                        "abcebbb1",
                    )],
                },
            )
            .unwrap();
        let n64_id = db
            .insert_system(
                "dats/n64.dat",
                &ParsedDat {
                    name: "Nintendo - Nintendo 64".to_string(),
                    description: "N64".to_string(),
                    version: "1.0".to_string(),
                    games: vec![sample_game(
                        "Super Mario 64 (USA)",
                        "sm64.z64",
                        "USA",
                        "3ce60709",
                    )],
                },
            )
            .unwrap();

        db.replace_native_ports_and_rematch(&[
            crate::services::ports::MergedNativePort {
                project_name: "MinishCapRecomp".to_string(),
                kind: "recomp".to_string(),
                system_catalog_id: "gba".to_string(),
                normalized_title_key: crate::services::ports::normalize_port_title_key(
                    "The Legend of Zelda: The Minish Cap",
                ),
                homepage_url: Some("https://github.com/mstan/MinishCapRecomp".to_string()),
                source_providers: vec!["awesome_decomp_games".to_string()],
                installed_via: None,
                local_launch_path: None,
                hashes: Vec::new(),
            },
            crate::services::ports::MergedNativePort {
                project_name: "sm64".to_string(),
                kind: "decomp".to_string(),
                system_catalog_id: "n64".to_string(),
                normalized_title_key: crate::services::ports::normalize_port_title_key(
                    "Super Mario 64",
                ),
                homepage_url: Some("https://github.com/n64decomp/sm64".to_string()),
                source_providers: vec!["fallback_catalog".to_string()],
                installed_via: None,
                local_launch_path: None,
                hashes: Vec::new(),
            },
        ])
        .unwrap();

        let gba_rom_id = db.get_system_roms_raw(gba_id).unwrap()[0].id;
        let n64_game_id: i64 = db
            .conn
            .query_row(
                "SELECT id FROM games WHERE system_id = ?1 LIMIT 1",
                params![n64_id],
                |r| r.get(0),
            )
            .unwrap();

        db.mark_roms_have(&[(
            gba_rom_id,
            "C:\\ROMs\\GBA\\minish.gba".to_string(),
            1024,
            Some("abcebbb1".to_string()),
        )])
        .unwrap();

        let gba_status: String = db
            .conn
            .query_row(
                "SELECT gnp.status FROM game_native_ports gnp
                 JOIN games g ON g.id = gnp.game_id
                 WHERE g.system_id = ?1 LIMIT 1",
                params![gba_id],
                |r| r.get(0),
            )
            .unwrap();
        let n64_status: String = db
            .conn
            .query_row(
                "SELECT status FROM game_native_ports WHERE game_id = ?1 LIMIT 1",
                params![n64_game_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(gba_status, "rom_verified_ready");
        assert_eq!(n64_status, "rom_missing");
    }

    #[test]
    fn relocate_portable_root_rewrites_managed_paths_and_leaves_external_untouched() {
        let mut db = Database::open_in_memory().unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.main_rom_folder = r"D:\WhenInRom\ROMs".to_string();
        settings.library_mode = "managed".to_string();
        settings.chdman_path = r"D:\WhenInRom\data\tools\chdman.exe".to_string();
        settings.inbox_folder = r"G:\Downloads".to_string();
        db.save_settings(&settings).unwrap();

        let sys_managed = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![sample_game(
                        "Chrono Trigger (USA)",
                        "Chrono Trigger (USA).sfc",
                        "USA",
                        "11111111",
                    )],
                },
            )
            .unwrap();
        db.set_system_folder(sys_managed, r"D:\WhenInRom\ROMs\Nintendo - SNES")
            .unwrap();
        let rom_id = db.get_system_roms_raw(sys_managed).unwrap()[0].id;
        db.apply_scan_results(
            sys_managed,
            "1700000000",
            &[],
            &[(
                r"D:\WhenInRom\ROMs\Nintendo - SNES\extra.bin".to_string(),
                "extra.bin".to_string(),
                None,
                12,
                None,
                None,
                "Unidentified".to_string(),
            )],
        )
        .unwrap();
        db.mark_roms_have(&[(
            rom_id,
            r"D:\WhenInRom\ROMs\Nintendo - SNES\Combo.zip :: Chrono Trigger (USA).sfc".to_string(),
            10,
            Some("11111111".to_string()),
        )])
        .unwrap();

        let sys_ext = db
            .insert_system(
                "dats/nes.dat",
                &ParsedDat {
                    name: "Nintendo - NES".to_string(),
                    description: "NES".to_string(),
                    version: "2026".to_string(),
                    games: vec![sample_game("Mario", "Mario.nes", "USA", "22222222")],
                },
            )
            .unwrap();
        db.set_system_folder(sys_ext, r"G:\External\NES").unwrap();

        let bid = db
            .create_file_op_batch("1700000000", "ingest", "test", "applied")
            .unwrap();
        db.insert_file_op_entry(
            bid,
            Some(rom_id),
            Some(sys_managed),
            "move",
            r"G:\Downloads\ct.zip",
            r"D:\WhenInRom\ROMs\Nintendo - SNES\ct.zip",
            "applied",
            None,
        )
        .unwrap();

        db.upsert_scan_cache(&[(
            r"D:\WhenInRom\ROMs\Nintendo - SNES\ct.sfc".to_string(),
            10,
            100,
            vec![ScannedCandidate {
                file_path: r"D:\WhenInRom\ROMs\Nintendo - SNES\ct.sfc".to_string(),
                file_name: "ct.sfc".to_string(),
                archive_member: None,
                size: 10,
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
                verified_format: Some("loose".to_string()),
            }],
        )])
        .unwrap();

        db.conn
            .execute(
                "INSERT INTO emulator_profiles (system_id, name, exe_path, core_path, is_default)
                 VALUES (?1, 'RetroArch', 'D:\\WhenInRom\\tools\\retroarch.exe', 'D:\\WhenInRom\\tools\\cores\\snes9x.dll', 1)",
                params![sys_managed],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO emulator_profiles (system_id, name, exe_path, core_path, is_default)
                 VALUES (?1, 'Mesen', 'G:\\External\\Mesen.exe', NULL, 0)",
                params![sys_ext],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO native_port_sources (provider, enabled, local_path)
                 VALUES ('custom_managed', 1, 'D:\\WhenInRom\\ports'), ('custom_ext', 1, 'G:\\External\\ports')",
                [],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO native_ports (port_key, project_name, kind, system_catalog_id, normalized_title_key, local_launch_path)
                 VALUES
                    ('snes::title::ct::managed', 'CT Managed', 'recomp', 'snes', 'ct', 'D:\\WhenInRom\\ports\\ct.exe'),
                    ('nes::title::mario::ext', 'Mario Ext', 'recomp', 'nes', 'mario', 'G:\\External\\ports\\mario.exe')",
                [],
            )
            .unwrap();

        let updated = db
            .relocate_portable_root(r"D:\WhenInRom", r"E:\USB\WhenInRom")
            .unwrap();
        assert_eq!(updated, 10);

        let after_settings = db.get_settings().unwrap();
        assert_eq!(after_settings.main_rom_folder, r"E:\USB\WhenInRom\ROMs");
        assert_eq!(
            after_settings.chdman_path,
            r"E:\USB\WhenInRom\data\tools\chdman.exe"
        );
        assert_eq!(after_settings.inbox_folder, r"G:\Downloads");

        assert_eq!(
            db.get_system(sys_managed).unwrap().rom_folder.as_deref(),
            Some(r"E:\USB\WhenInRom\ROMs\Nintendo - SNES")
        );
        assert_eq!(
            db.get_system(sys_ext).unwrap().rom_folder.as_deref(),
            Some(r"G:\External\NES")
        );
        assert_eq!(
            db.get_system_roms_raw(sys_managed).unwrap()[0]
                .matched_file_path
                .as_deref(),
            Some(r"E:\USB\WhenInRom\ROMs\Nintendo - SNES\Combo.zip :: Chrono Trigger (USA).sfc")
        );
        assert_eq!(
            db.get_extras(Some(sys_managed)).unwrap()[0].file_path,
            r"E:\USB\WhenInRom\ROMs\Nintendo - SNES\extra.bin"
        );
        assert_eq!(
            db.list_scan_cache_paths().unwrap(),
            vec![r"E:\USB\WhenInRom\ROMs\Nintendo - SNES\ct.sfc".to_string()]
        );
        let (_, entries) = db.get_batch_entries_for_undo(bid).unwrap();
        assert_eq!(entries[0].source_path, r"G:\Downloads\ct.zip");
        assert_eq!(
            entries[0].target_path,
            r"E:\USB\WhenInRom\ROMs\Nintendo - SNES\ct.zip"
        );

        let (managed_exe, managed_core): (String, Option<String>) = db
            .conn
            .query_row(
                "SELECT exe_path, core_path FROM emulator_profiles WHERE name = 'RetroArch'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(managed_exe, r"E:\USB\WhenInRom\tools\retroarch.exe");
        assert_eq!(
            managed_core.as_deref(),
            Some(r"E:\USB\WhenInRom\tools\cores\snes9x.dll")
        );

        let ext_exe: String = db
            .conn
            .query_row(
                "SELECT exe_path FROM emulator_profiles WHERE name = 'Mesen'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ext_exe, r"G:\External\Mesen.exe");

        let managed_src: String = db
            .conn
            .query_row(
                "SELECT local_path FROM native_port_sources WHERE provider = 'custom_managed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let ext_src: String = db
            .conn
            .query_row(
                "SELECT local_path FROM native_port_sources WHERE provider = 'custom_ext'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(managed_src, r"E:\USB\WhenInRom\ports");
        assert_eq!(ext_src, r"G:\External\ports");

        let managed_launch: String = db
            .conn
            .query_row(
                "SELECT local_launch_path FROM native_ports WHERE port_key = 'snes::title::ct::managed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let ext_launch: String = db
            .conn
            .query_row(
                "SELECT local_launch_path FROM native_ports WHERE port_key = 'nes::title::mario::ext'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(managed_launch, r"E:\USB\WhenInRom\ports\ct.exe");
        assert_eq!(ext_launch, r"G:\External\ports\mario.exe");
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
            verified_format: Some("loose".to_string()),
        };
        db.upsert_scan_cache(&[("R:\\SNES\\ct.sfc".to_string(), 1024, 123, vec![cand])])
            .unwrap();
        assert_eq!(db.load_scan_cache().unwrap().len(), 1);

        db.invalidate_scan_cache_paths(&["R:\\SNES\\ct.sfc".to_string()])
            .unwrap();
        assert!(db.load_scan_cache().unwrap().is_empty());
    }

    #[test]
    fn db_pool_supports_concurrent_wal_reads() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("wal_test.db");
        let pool = DbPool::open(&db_path).unwrap();
        assert_eq!(pool.reader_count(), 4);

        pool.write(|db| {
            let dat = ParsedDat {
                name: "Nintendo - NES".to_string(),
                description: "NES".to_string(),
                version: "2026".to_string(),
                games: vec![sample_game("Super Mario Bros. (USA)", "smb.nes", "USA", "aaaaaaaa")],
            };
            db.insert_system("dats/nes.dat", &dat)?;
            Ok(())
        })
        .unwrap();

        let results: Vec<usize> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    let p = pool.clone();
                    s.spawn(move || p.read(|db| db.get_systems()).unwrap().len())
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(results, vec![1, 1, 1, 1]);
    }

    #[test]
    fn phase2_collections_favorites_and_smart_views() {
        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/snes.dat",
                &ParsedDat {
                    name: "Nintendo - SNES".to_string(),
                    description: "SNES".to_string(),
                    version: "2026".to_string(),
                    games: vec![
                        sample_game("Chrono Trigger (USA)", "ct.sfc", "USA", "11111111"),
                        sample_game("Super Metroid (USA)", "sm.sfc", "USA", "22222222"),
                    ],
                },
            )
            .unwrap();
        let page = db
            .get_system_games(sys_id, None, None, None, None, None, None, None, None, None, None, 0, 50)
            .unwrap();
        let ct_id = page.items.iter().find(|g| g.name.contains("Chrono")).unwrap().id;
        let sm_id = page.items.iter().find(|g| g.name.contains("Metroid")).unwrap().id;

        db.set_game_favorite(ct_id, true).unwrap();
        db.set_game_play_status(sm_id, Some("play_next")).unwrap();
        let counts = db.get_library_counts().unwrap();
        assert_eq!(counts.favorites, 1);
        assert_eq!(counts.play_next, 1);

        let col = db.create_collection("RPGs", "custom", None).unwrap();
        db.add_games_to_collection(col.id, &[ct_id]).unwrap();
        let custom_page = db
            .get_collection_games(None, Some(col.id), None, None, None, 0, 50)
            .unwrap();
        assert_eq!(custom_page.total_count, 1);
        assert_eq!(custom_page.items[0].id, ct_id);

        let smart_q = serde_json::json!({ "favoriteOnly": true }).to_string();
        let smart = db
            .create_collection("Favs Smart", "smart", Some(&smart_q))
            .unwrap();
        assert_eq!(smart.game_count, 1);
        let smart_page = db
            .get_collection_games(None, Some(smart.id), None, None, None, 0, 50)
            .unwrap();
        assert_eq!(smart_page.total_count, 1);
        assert_eq!(smart_page.items[0].id, ct_id);

        db.remove_games_from_collection(col.id, &[ct_id]).unwrap();
        assert_eq!(
            db.get_collection_games(None, Some(col.id), None, None, None, 0, 50)
                .unwrap()
                .total_count,
            0
        );
    }

    #[test]
    fn phase2_emulator_profiles_port_overrides_and_play_sessions() {
        let mut db = Database::open_in_memory().unwrap();
        let sys_id = db
            .insert_system(
                "dats/n64.dat",
                &ParsedDat {
                    name: "Nintendo - Nintendo 64".to_string(),
                    description: "N64".to_string(),
                    version: "2026".to_string(),
                    games: vec![sample_game("Super Mario 64 (USA)", "sm64.z64", "USA", "3ce60709")],
                },
            )
            .unwrap();
        let game_id = db
            .get_system_games(sys_id, None, None, None, None, None, None, None, None, None, None, 0, 10)
            .unwrap()
            .items[0]
            .id;

        let p1 = db
            .save_emulator_profile(&crate::services::launcher::EmulatorProfileInput {
                id: None,
                system_id: sys_id,
                name: "RetroArch".to_string(),
                exe_path: "C:\\RA\\retroarch.exe".to_string(),
                core_path: Some("C:\\RA\\cores\\mupen.dll".to_string()),
                args_template: "-L \"{core}\" \"{rom}\"".to_string(),
                extract_archives: false,
                is_default: false,
            })
            .unwrap();
        assert!(p1.is_default);

        let p2 = db
            .save_emulator_profile(&crate::services::launcher::EmulatorProfileInput {
                id: None,
                system_id: sys_id,
                name: "ares".to_string(),
                exe_path: "C:\\ares\\ares.exe".to_string(),
                core_path: None,
                args_template: "\"{rom}\"".to_string(),
                extract_archives: false,
                is_default: true,
            })
            .unwrap();
        assert_eq!(
            db.get_default_emulator_profile(sys_id).unwrap().unwrap().id,
            p2.id
        );

        let port_key = "n64::url::github.com/n64decomp/sm64";
        db.set_native_port_launch_override(port_key, Some("C:\\Ports\\sm64.exe"), None, "1700000000")
            .unwrap();
        db.replace_native_ports_and_rematch(&[crate::services::ports::MergedNativePort {
            project_name: "sm64".to_string(),
            kind: "decomp".to_string(),
            system_catalog_id: "n64".to_string(),
            normalized_title_key: crate::services::ports::normalize_port_title_key("Super Mario 64"),
            homepage_url: Some("https://github.com/n64decomp/sm64".to_string()),
            source_providers: vec!["fallback_catalog".to_string()],
            installed_via: None,
            local_launch_path: None,
            hashes: Vec::new(),
        }])
        .unwrap();
        let ports = db.get_game_native_ports(game_id).unwrap();
        assert_eq!(ports[0].custom_exe_path.as_deref(), Some("C:\\Ports\\sm64.exe"));

        let sid = db
            .start_play_session(game_id, "emulator", "ares", "1700000100")
            .unwrap();
        let (total_time, play_count) = db
            .finish_play_session(sid, game_id, "1700000700", 600)
            .unwrap();
        assert_eq!(total_time, 600);
        assert_eq!(play_count, 1);
        assert_eq!(db.get_game_play_sessions(game_id, 10).unwrap().len(), 1);
    }
}
