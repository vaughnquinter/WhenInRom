use crate::models::{
    ActivityEntry, AppSettings, ExtraFileView, ParsedDat, RomEntryView, SystemSubcategory,
    SystemSummary,
};
use anyhow::Result;
use rusqlite::{params, Connection};
use std::collections::HashMap;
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

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS systems (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                version TEXT NOT NULL DEFAULT '',
                dat_path TEXT NOT NULL,
                rom_folder TEXT,
                last_scanned TEXT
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

        let _ = self
            .conn
            .execute("ALTER TABLE dat_roms ADD COLUMN serial TEXT", []);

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

    pub fn insert_system(&mut self, dat_path: &str, parsed: &ParsedDat) -> Result<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO systems (name, description, version, dat_path) VALUES (?1, ?2, ?3, ?4)",
            params![parsed.name, parsed.description, parsed.version, dat_path],
        )?;
        let system_id = tx.last_insert_rowid();

        {
            let mut stmt = tx.prepare(
                "INSERT INTO dat_roms (system_id, game_name, rom_name, region, size, crc, md5, sha1, serial, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'missing')",
            )?;
            for entry in &parsed.entries {
                stmt.execute(params![
                    system_id,
                    entry.game_name,
                    entry.rom_name,
                    entry.region,
                    entry.size,
                    entry.crc,
                    entry.md5,
                    entry.sha1,
                    entry.serial,
                ])?;
            }
        }

        tx.commit()?;
        Ok(system_id)
    }

    pub fn replace_system_dat(
        &mut self,
        system_id: i64,
        dat_path: &str,
        parsed: &ParsedDat,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE systems
             SET name = ?1, description = ?2, version = ?3, dat_path = ?4, last_scanned = NULL
             WHERE id = ?5",
            params![
                parsed.name,
                parsed.description,
                parsed.version,
                dat_path,
                system_id
            ],
        )?;
        tx.execute(
            "DELETE FROM dat_roms WHERE system_id = ?1",
            params![system_id],
        )?;
        tx.execute(
            "DELETE FROM scanned_extras WHERE system_id = ?1",
            params![system_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "INSERT INTO dat_roms (system_id, game_name, rom_name, region, size, crc, md5, sha1, serial, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'missing')",
            )?;
            for entry in &parsed.entries {
                stmt.execute(params![
                    system_id,
                    entry.game_name,
                    entry.rom_name,
                    entry.region,
                    entry.size,
                    entry.crc,
                    entry.md5,
                    entry.sha1,
                    entry.serial,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    pub fn backfill_serials(
        &mut self,
        system_id: i64,
        entries: &[crate::models::ParsedRomEntry],
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE dat_roms SET serial = ?1
                 WHERE system_id = ?2 AND rom_name = ?3 AND serial IS NULL",
            )?;
            for entry in entries {
                if let Some(ref serial) = entry.serial {
                    stmt.execute(params![serial, system_id, entry.rom_name])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn deduplicate_systems(&mut self) -> Result<usize> {
        let mut rows_vec: Vec<(i64, String, Option<String>)> = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, name, rom_folder FROM systems ORDER BY id ASC")?;
            let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            for r in rows {
                rows_vec.push(r?);
            }
        }

        let mut groups: HashMap<String, Vec<(i64, Option<String>)>> = HashMap::new();
        for (id, name, folder) in rows_vec {
            groups
                .entry(name.to_lowercase())
                .or_default()
                .push((id, folder));
        }

        let mut to_delete: Vec<i64> = Vec::new();
        for (_name_lower, list) in groups {
            if list.len() <= 1 {
                continue;
            }
            let keep_id = list
                .iter()
                .find(|(_, f)| f.as_deref().map(folder_contains_files).unwrap_or(false))
                .or_else(|| list.iter().find(|(_, f)| f.is_some()))
                .map(|(id, _)| *id)
                .unwrap_or(list[0].0);

            for (id, _) in list {
                if id != keep_id {
                    to_delete.push(id);
                }
            }
        }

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

    pub fn get_systems(&self) -> Result<Vec<SystemSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT
                s.id,
                s.name,
                s.description,
                s.version,
                s.dat_path,
                s.rom_folder,
                s.last_scanned,
                COUNT(r.id) as total_roms,
                COALESCE(SUM(CASE WHEN r.status = 'have' THEN 1 ELSE 0 END), 0) as have_count,
                COALESCE(SUM(CASE WHEN r.status = 'missing' THEN 1 ELSE 0 END), 0) as missing_count,
                COALESCE(SUM(CASE WHEN r.status = 'bad_hash' THEN 1 ELSE 0 END), 0) as bad_hash_count,
                (SELECT COUNT(*) FROM scanned_extras e WHERE e.system_id = s.id) as extra_count
             FROM systems s
             LEFT JOIN dat_roms r ON r.system_id = s.id
             GROUP BY s.id
             ORDER BY s.name ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(SystemSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                version: row.get(3)?,
                dat_path: row.get(4)?,
                rom_folder: row.get(5)?,
                last_scanned: row.get(6)?,
                total_roms: row.get(7)?,
                have_count: row.get(8)?,
                missing_count: row.get(9)?,
                bad_hash_count: row.get(10)?,
                extra_count: row.get(11)?,
                folder_has_files: false,
                subcategories: Vec::new(),
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }

        let mut sub_stmt = self.conn.prepare(
            "SELECT
                system_id,
                SUM(CASE WHEN region LIKE '%USA%' THEN 1 ELSE 0 END) as usa_total,
                SUM(CASE WHEN region LIKE '%USA%' AND status = 'have' THEN 1 ELSE 0 END) as usa_have,
                SUM(CASE WHEN region LIKE '%Europe%' THEN 1 ELSE 0 END) as eur_total,
                SUM(CASE WHEN region LIKE '%Europe%' AND status = 'have' THEN 1 ELSE 0 END) as eur_have,
                SUM(CASE WHEN region LIKE '%Japan%' THEN 1 ELSE 0 END) as jpn_total,
                SUM(CASE WHEN region LIKE '%Japan%' AND status = 'have' THEN 1 ELSE 0 END) as jpn_have,
                SUM(CASE WHEN region LIKE '%World%' THEN 1 ELSE 0 END) as wrd_total,
                SUM(CASE WHEN region LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END) as wrd_have,
                SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' THEN 1 ELSE 0 END) as oth_total,
                SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END) as oth_have
             FROM dat_roms
             GROUP BY system_id",
        )?;

        let mut sub_map: HashMap<i64, Vec<SystemSubcategory>> = HashMap::new();
        let sub_rows = sub_stmt.query_map([], |row| {
            let sys_id: i64 = row.get(0)?;
            let counts: [(&str, &str, i64, i64); 5] = [
                ("USA", "USA", row.get(1)?, row.get(2)?),
                ("Europe", "Europe", row.get(3)?, row.get(4)?),
                ("Japan", "Japan", row.get(5)?, row.get(6)?),
                ("World", "World", row.get(7)?, row.get(8)?),
                ("Other Regions", "Other Regions", row.get(9)?, row.get(10)?),
            ];
            let subs = counts
                .into_iter()
                .filter(|(_, _, total, _)| *total > 0)
                .map(|(key, label, total_roms, have_count)| SystemSubcategory {
                    key: key.to_string(),
                    label: label.to_string(),
                    total_roms,
                    have_count,
                })
                .collect::<Vec<_>>();
            Ok((sys_id, subs))
        })?;

        for sr in sub_rows {
            let (sys_id, subs) = sr?;
            sub_map.insert(sys_id, subs);
        }

        for sys in &mut out {
            if let Some(subs) = sub_map.remove(&sys.id) {
                sys.subcategories = subs;
            }
            sys.folder_has_files = sys
                .rom_folder
                .as_deref()
                .map(folder_contains_files)
                .unwrap_or(false);
        }

        if let Ok(settings) = self.get_settings() {
            if settings.one_g1r_enabled {
                self.apply_1g1r_to_summaries(&mut out, &settings.one_g1r_region_order)?;
            }
        }
        Ok(out)
    }

    fn apply_1g1r_to_summaries(
        &self,
        systems: &mut [SystemSummary],
        region_order: &str,
    ) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT id, system_id, game_name, rom_name, region, status FROM dat_roms",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;
        let mut all_rows = Vec::new();
        for r in rows {
            all_rows.push(r?);
        }

        let winners = crate::one_g1r::select_1g1r_ids(
            all_rows.iter().map(|(id, sid, g, r, reg, st)| {
                crate::one_g1r::OneG1RCandidate {
                    id: *id,
                    system_id: *sid,
                    game_name: g,
                    rom_name: r,
                    region: reg,
                    status: st,
                }
            }),
            region_order,
        );

        // (total, have, missing, bad_hash, [usa_t, usa_h, eur_t, eur_h, jpn_t, jpn_h, wrd_t, wrd_h, oth_t, oth_h])
        let mut stats: HashMap<i64, (i64, i64, i64, i64, [i64; 10])> = HashMap::new();
        for (id, sid, _g, _r, reg, st) in &all_rows {
            if !winners.contains(id) {
                continue;
            }
            let entry = stats.entry(*sid).or_insert((0, 0, 0, 0, [0; 10]));
            entry.0 += 1;
            let is_have = st == "have";
            match st.as_str() {
                "have" => entry.1 += 1,
                "missing" => entry.2 += 1,
                "bad_hash" => entry.3 += 1,
                _ => {}
            }
            let mut matched_known = false;
            if reg.contains("USA") {
                entry.4[0] += 1;
                if is_have {
                    entry.4[1] += 1;
                }
                matched_known = true;
            }
            if reg.contains("Europe") {
                entry.4[2] += 1;
                if is_have {
                    entry.4[3] += 1;
                }
                matched_known = true;
            }
            if reg.contains("Japan") {
                entry.4[4] += 1;
                if is_have {
                    entry.4[5] += 1;
                }
                matched_known = true;
            }
            if reg.contains("World") {
                entry.4[6] += 1;
                if is_have {
                    entry.4[7] += 1;
                }
                matched_known = true;
            }
            if !matched_known {
                entry.4[8] += 1;
                if is_have {
                    entry.4[9] += 1;
                }
            }
        }

        for sys in systems {
            if let Some((total, have, missing, bad, reg_counts)) = stats.remove(&sys.id) {
                sys.total_roms = total;
                sys.have_count = have;
                sys.missing_count = missing;
                sys.bad_hash_count = bad;
                let labels = [
                    ("USA", reg_counts[0], reg_counts[1]),
                    ("Europe", reg_counts[2], reg_counts[3]),
                    ("Japan", reg_counts[4], reg_counts[5]),
                    ("World", reg_counts[6], reg_counts[7]),
                    ("Other Regions", reg_counts[8], reg_counts[9]),
                ];
                sys.subcategories = labels
                    .into_iter()
                    .filter(|(_, t, _)| *t > 0)
                    .map(|(k, t, h)| SystemSubcategory {
                        key: k.to_string(),
                        label: k.to_string(),
                        total_roms: t,
                        have_count: h,
                    })
                    .collect();
            } else {
                sys.total_roms = 0;
                sys.have_count = 0;
                sys.missing_count = 0;
                sys.bad_hash_count = 0;
                sys.subcategories.clear();
            }
        }
        Ok(())
    }

    fn get_1g1r_winning_ids(
        &self,
        system_id: Option<i64>,
        region_order: &str,
    ) -> Result<std::collections::HashSet<i64>> {
        let mut all_rows = Vec::new();
        if let Some(sid) = system_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, game_name, rom_name, region, status
                 FROM dat_roms WHERE system_id = ?1",
            )?;
            let rows = stmt.query_map(params![sid], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?;
            for r in rows {
                all_rows.push(r?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, game_name, rom_name, region, status FROM dat_roms",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?;
            for r in rows {
                all_rows.push(r?);
            }
        }

        Ok(crate::one_g1r::select_1g1r_ids(
            all_rows.iter().map(|(id, sid, g, r, reg, st)| {
                crate::one_g1r::OneG1RCandidate {
                    id: *id,
                    system_id: *sid,
                    game_name: g,
                    rom_name: r,
                    region: reg,
                    status: st,
                }
            }),
            region_order,
        ))
    }

    pub fn find_system_id_by_name(&self, name: &str) -> Option<i64> {
        self.conn
            .query_row(
                "SELECT id FROM systems WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                params![name],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn rewrite_portable_dat_paths(&mut self, dats_dir: &Path) -> Result<()> {
        let mut updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = self.conn.prepare("SELECT id, dat_path FROM systems")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, dat_path) = r?;
                if dat_path.starts_with("dats/") || dat_path.starts_with("built-in://") {
                    continue;
                }
                if let Some(file_name) = Path::new(&dat_path).file_name().and_then(|s| s.to_str())
                {
                    if dats_dir.join(file_name).is_file() {
                        updates.push((id, format!("dats/{}", file_name)));
                    }
                }
            }
        }
        if !updates.is_empty() {
            let tx = self.conn.transaction()?;
            {
                let mut stmt = tx.prepare("UPDATE systems SET dat_path = ?1 WHERE id = ?2")?;
                for (id, rel) in updates {
                    stmt.execute(params![rel, id])?;
                }
            }
            tx.commit()?;
        }
        Ok(())
    }

    pub fn get_system(&self, system_id: i64) -> Result<SystemSummary> {
        let systems = self.get_systems()?;
        systems
            .into_iter()
            .find(|s| s.id == system_id)
            .ok_or_else(|| anyhow::anyhow!("System {} not found", system_id))
    }

    pub fn set_system_folder(&self, system_id: i64, folder_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE systems SET rom_folder = ?1 WHERE id = ?2",
            params![folder_path, system_id],
        )?;
        Ok(())
    }

    pub fn delete_system(&self, system_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM systems WHERE id = ?1", params![system_id])?;
        Ok(())
    }

    pub fn update_matched_rom_paths(&mut self, updates: &[(i64, String)]) -> Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("UPDATE dat_roms SET matched_file_path = ?1 WHERE id = ?2")?;
            for (rom_id, new_path) in updates {
                stmt.execute(params![new_path, rom_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_scanned_extras_by_ids(&mut self, ids: &[i64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM scanned_extras WHERE id = ?1")?;
            for id in ids {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_global_hash_index(&self) -> Result<Vec<GlobalHashRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.size, r.crc, r.md5, r.sha1
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id",
        )?;
        let rows = stmt.query_map([], |row| {
            let raw_game: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let game_name = crate::classify::effective_game_name(&raw_game, &rom_name);
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                game_name,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn mark_roms_have(
        &mut self,
        updates: &[(i64, String, i64, Option<String>)],
    ) -> Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE dat_roms
                 SET status = 'have', matched_file_path = ?1, matched_file_size = ?2, matched_crc = ?3
                 WHERE id = ?4",
            )?;
            for (rom_id, path, size, crc) in updates {
                stmt.execute(params![path, size, crc, rom_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rewrite_system_folder_paths(
        &mut self,
        system_id: i64,
        old_folder: &str,
        new_folder: &str,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE systems SET rom_folder = ?1 WHERE id = ?2",
            params![new_folder, system_id],
        )?;

        let old_norm = old_folder.trim_end_matches(['\\', '/']);
        let new_norm = new_folder.trim_end_matches(['\\', '/']);

        let mut rom_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, matched_file_path FROM dat_roms
                 WHERE system_id = ?1 AND matched_file_path IS NOT NULL",
            )?;
            let rows = stmt.query_map(params![system_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, path) = r?;
                if let Some(updated) = replace_path_prefix(&path, old_norm, new_norm) {
                    rom_updates.push((id, updated));
                }
            }
        }
        {
            let mut stmt = tx.prepare("UPDATE dat_roms SET matched_file_path = ?1 WHERE id = ?2")?;
            for (id, updated) in rom_updates {
                stmt.execute(params![updated, id])?;
            }
        }

        let mut extra_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, file_path FROM scanned_extras WHERE system_id = ?1",
            )?;
            let rows = stmt.query_map(params![system_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, path) = r?;
                if let Some(updated) = replace_path_prefix(&path, old_norm, new_norm) {
                    extra_updates.push((id, updated));
                }
            }
        }
        {
            let mut stmt = tx.prepare("UPDATE scanned_extras SET file_path = ?1 WHERE id = ?2")?;
            for (id, updated) in extra_updates {
                stmt.execute(params![updated, id])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    pub fn get_system_roms_raw(&self, system_id: i64) -> Result<Vec<RomEntryView>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status,
                    r.matched_file_path, r.matched_file_size, r.matched_crc
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id
             WHERE r.system_id = ?1
             ORDER BY r.game_name ASC, r.rom_name ASC",
        )?;

        let rows = stmt.query_map(params![system_id], |row| {
            let raw_game_name: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let classification = crate::classify::classify_rom(&raw_game_name, &rom_name);
            let game_name = crate::classify::effective_game_name(&raw_game_name, &rom_name);
            Ok(RomEntryView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                size: row.get(6)?,
                crc: row.get(7)?,
                md5: row.get(8)?,
                sha1: row.get(9)?,
                serial: row.get(10)?,
                status: row.get(11)?,
                classification,
                matched_file_path: row.get(12)?,
                matched_file_size: row.get(13)?,
                matched_crc: row.get(14)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_system_roms_filtered(
        &self,
        system_id: i64,
        status_filter: Option<&str>,
        search: Option<&str>,
        region: Option<&str>,
        classification_filter: Option<&str>,
        limit: Option<i64>,
    ) -> Result<Vec<RomEntryView>> {
        let mut sql = String::from(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status,
                    r.matched_file_path, r.matched_file_size, r.matched_crc
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id
             WHERE r.system_id = ?1",
        );

        let mut param_vals: Vec<rusqlite::types::Value> = vec![system_id.into()];
        let mut idx = 2;

        if let Some(st) = status_filter {
            if !st.is_empty() && st != "all" {
                sql.push_str(&format!(" AND r.status = ?{}", idx));
                param_vals.push(st.to_string().into());
                idx += 1;
            }
        }
        if let Some(reg) = region {
            append_region_filter(&mut sql, &mut param_vals, &mut idx, reg);
        }
        if let Some(q) = search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                sql.push_str(&format!(
                    " AND (r.game_name LIKE ?{} OR r.rom_name LIKE ?{} OR COALESCE(r.crc, '') LIKE ?{})",
                    idx, idx, idx
                ));
                param_vals.push(format!("%{}%", trimmed).into());
            }
        }

        let settings = self.get_settings().ok();
        let one_g1r_winners = match settings.as_ref().filter(|s| s.one_g1r_enabled) {
            Some(s) => Some(self.get_1g1r_winning_ids(Some(system_id), &s.one_g1r_region_order)?),
            None => None,
        };

        let max_rows = limit.filter(|&l| l > 0).map(|l| l as usize);
        let has_class_filter = classification_filter
            .map(|c| !c.is_empty() && c != "all")
            .unwrap_or(false);
        sql.push_str(" ORDER BY r.game_name ASC, r.rom_name ASC");
        if !has_class_filter && one_g1r_winners.is_none() {
            if let Some(m) = max_rows {
                sql.push_str(&format!(" LIMIT {}", m));
            }
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), |row| {
            let raw_game_name: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let classification = crate::classify::classify_rom(&raw_game_name, &rom_name);
            let game_name = crate::classify::effective_game_name(&raw_game_name, &rom_name);
            Ok(RomEntryView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                size: row.get(6)?,
                crc: row.get(7)?,
                md5: row.get(8)?,
                sha1: row.get(9)?,
                serial: row.get(10)?,
                status: row.get(11)?,
                classification,
                matched_file_path: row.get(12)?,
                matched_file_size: row.get(13)?,
                matched_crc: row.get(14)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            let item = r?;
            if let Some(ref winners) = one_g1r_winners {
                if !winners.contains(&item.id) {
                    continue;
                }
            }
            if crate::classify::matches_classification_filter(
                &item.classification,
                classification_filter,
            ) {
                out.push(item);
                if let Some(m) = max_rows {
                    if out.len() >= m {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn get_all_missing_roms(
        &self,
        search: Option<&str>,
        region: Option<&str>,
        hide_empty_consoles: bool,
        limit: Option<i64>,
    ) -> Result<Vec<RomEntryView>> {
        let hidden_ids: std::collections::HashSet<i64> = if hide_empty_consoles {
            self.get_systems()?
                .into_iter()
                .filter(|s| s.rom_folder.is_some() && !s.folder_has_files && s.have_count == 0)
                .map(|s| s.id)
                .collect()
        } else {
            std::collections::HashSet::new()
        };

        let mut sql = String::from(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status,
                    r.matched_file_path, r.matched_file_size, r.matched_crc
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id
             WHERE r.status IN ('missing', 'bad_hash')",
        );

        let mut param_vals: Vec<rusqlite::types::Value> = Vec::new();
        let mut idx = 1;

        if let Some(reg) = region {
            append_region_filter(&mut sql, &mut param_vals, &mut idx, reg);
        }
        if let Some(q) = search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                sql.push_str(&format!(
                    " AND (r.game_name LIKE ?{} OR r.rom_name LIKE ?{} OR s.name LIKE ?{})",
                    idx, idx, idx
                ));
                param_vals.push(format!("%{}%", trimmed).into());
            }
        }

        let settings = self.get_settings().ok();
        let one_g1r_winners = match settings.as_ref().filter(|s| s.one_g1r_enabled) {
            Some(s) => Some(self.get_1g1r_winning_ids(None, &s.one_g1r_region_order)?),
            None => None,
        };
        let max_rows = limit.filter(|&l| l > 0).map(|l| l as usize);

        sql.push_str(" ORDER BY s.name ASC, r.game_name ASC");
        if one_g1r_winners.is_none() {
            if let Some(m) = max_rows {
                sql.push_str(&format!(" LIMIT {}", m));
            }
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), |row| {
            let raw_game_name: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let classification = crate::classify::classify_rom(&raw_game_name, &rom_name);
            let game_name = crate::classify::effective_game_name(&raw_game_name, &rom_name);
            Ok(RomEntryView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                size: row.get(6)?,
                crc: row.get(7)?,
                md5: row.get(8)?,
                sha1: row.get(9)?,
                serial: row.get(10)?,
                status: row.get(11)?,
                classification,
                matched_file_path: row.get(12)?,
                matched_file_size: row.get(13)?,
                matched_crc: row.get(14)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            let item = r?;
            if hidden_ids.contains(&item.system_id) {
                continue;
            }
            if let Some(ref winners) = one_g1r_winners {
                if !winners.contains(&item.id) {
                    continue;
                }
            }
            out.push(item);
            if let Some(m) = max_rows {
                if out.len() >= m {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub fn apply_scan_results(
        &mut self,
        system_id: i64,
        timestamp: &str,
        updates: &[crate::scanner::ScanUpdateRow],
        extras: &[crate::scanner::ScanExtraRow],
    ) -> Result<()> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "UPDATE dat_roms
             SET status = 'missing', matched_file_path = NULL, matched_file_size = NULL, matched_crc = NULL
             WHERE system_id = ?1",
            params![system_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "UPDATE dat_roms
                 SET status = ?1, matched_file_path = ?2, matched_file_size = ?3, matched_crc = ?4
                 WHERE id = ?5",
            )?;
            for (rom_id, status, path, size, crc) in updates {
                stmt.execute(params![status, path, size, crc, rom_id])?;
            }
        }

        tx.execute(
            "DELETE FROM scanned_extras WHERE system_id = ?1",
            params![system_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "INSERT INTO scanned_extras (system_id, file_path, file_name, archive_member, file_size, crc, sha1, reason)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (file_path, file_name, member, size, crc, sha1, reason) in extras {
                stmt.execute(params![
                    system_id,
                    file_path,
                    file_name,
                    member,
                    size,
                    crc,
                    sha1,
                    reason,
                ])?;
            }
        }

        tx.execute(
            "UPDATE systems SET last_scanned = ?1 WHERE id = ?2",
            params![timestamp, system_id],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn load_scan_cache(&self) -> Result<crate::scanner::ScanCacheMap> {
        let mut stmt = self.conn.prepare(
            "SELECT file_path, archive_member, file_size, mtime_secs, cand_size,
                    crc, md5, sha1, headerless_size, headerless_crc, headerless_md5,
                    headerless_sha1, disc_game_id, disc_num, disc_rev, disc_title
             FROM scan_cache",
        )?;
        let rows = stmt.query_map([], |row| {
            let file_path: String = row.get(0)?;
            let archive_member_raw: String = row.get(1)?;
            let file_size: i64 = row.get(2)?;
            let mtime_secs: i64 = row.get(3)?;
            let cand_size: i64 = row.get(4)?;
            let disc_num_i: Option<i64> = row.get(13)?;
            let disc_rev_i: Option<i64> = row.get(14)?;

            let file_name = Path::new(&file_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();

            let cand = crate::scanner::ScannedCandidate {
                file_path: file_path.clone(),
                file_name,
                archive_member: if archive_member_raw.is_empty() {
                    None
                } else {
                    Some(archive_member_raw)
                },
                size: cand_size,
                crc: row.get(5)?,
                md5: row.get(6)?,
                sha1: row.get(7)?,
                headerless_size: row.get(8)?,
                headerless_crc: row.get(9)?,
                headerless_md5: row.get(10)?,
                headerless_sha1: row.get(11)?,
                disc_game_id: row.get(12)?,
                disc_num: disc_num_i.and_then(|v| u8::try_from(v).ok()),
                disc_rev: disc_rev_i.and_then(|v| u8::try_from(v).ok()),
                disc_title: row.get(15)?,
            };
            Ok((file_path, file_size, mtime_secs, cand))
        })?;

        let mut map: HashMap<String, (i64, i64, Vec<crate::scanner::ScannedCandidate>)> =
            HashMap::new();
        for r in rows {
            let (fp, fsz, mtime, cand) = r?;
            let entry = map.entry(fp).or_insert((fsz, mtime, Vec::new()));
            entry.2.push(cand);
        }
        Ok(map)
    }

    pub fn upsert_scan_cache(
        &mut self,
        entries: &[crate::scanner::ScanCacheEntry],
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut del_stmt = tx.prepare("DELETE FROM scan_cache WHERE file_path = ?1")?;
            let mut ins_stmt = tx.prepare(
                "INSERT INTO scan_cache (
                    file_path, archive_member, file_size, mtime_secs, cand_size,
                    crc, md5, sha1, headerless_size, headerless_crc, headerless_md5,
                    headerless_sha1, disc_game_id, disc_num, disc_rev, disc_title
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            )?;

            for (file_path, file_size, mtime_secs, cands) in entries {
                del_stmt.execute(params![file_path])?;
                for c in cands {
                    ins_stmt.execute(params![
                        file_path,
                        c.archive_member.as_deref().unwrap_or(""),
                        file_size,
                        mtime_secs,
                        c.size,
                        c.crc,
                        c.md5,
                        c.sha1,
                        c.headerless_size,
                        c.headerless_crc,
                        c.headerless_md5,
                        c.headerless_sha1,
                        c.disc_game_id,
                        c.disc_num.map(|v| v as i64),
                        c.disc_rev.map(|v| v as i64),
                        c.disc_title,
                    ])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_extras(&self, system_id: Option<i64>) -> Result<Vec<ExtraFileView>> {
        let (sql, params_vec): (String, Vec<rusqlite::types::Value>) = match system_id {
            Some(id) => (
                "SELECT e.id, e.system_id, s.name, e.file_path, e.file_name, e.archive_member, e.file_size, e.crc, e.sha1, e.reason
                 FROM scanned_extras e
                 JOIN systems s ON s.id = e.system_id
                 WHERE e.system_id = ?1
                 ORDER BY e.file_name ASC".to_string(),
                vec![id.into()],
            ),
            None => (
                "SELECT e.id, e.system_id, s.name, e.file_path, e.file_name, e.archive_member, e.file_size, e.crc, e.sha1, e.reason
                 FROM scanned_extras e
                 JOIN systems s ON s.id = e.system_id
                 ORDER BY s.name ASC, e.file_name ASC".to_string(),
                vec![],
            ),
        };

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params_vec), |row| {
            Ok(ExtraFileView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                file_path: row.get(3)?,
                file_name: row.get(4)?,
                archive_member: row.get(5)?,
                file_size: row.get(6)?,
                crc: row.get(7)?,
                sha1: row.get(8)?,
                reason: row.get(9)?,
                classification: String::new(),
                matched_system_name: None,
                matched_game_name: None,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        if out.is_empty() {
            return Ok(out);
        }

        // Batch-lookup CRCs and SHA1s in chunks to avoid N+1 SQLite queries.
        let mut crcs: Vec<String> = out
            .iter()
            .filter_map(|e| e.crc.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let mut sha1s: Vec<String> = out
            .iter()
            .filter_map(|e| e.sha1.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        // (system_id, system_name, game_name, status)
        type RomMatch = (i64, String, String, String);
        let mut by_crc: HashMap<String, Vec<RomMatch>> = HashMap::new();
        let mut by_sha1: HashMap<String, Vec<RomMatch>> = HashMap::new();

        for chunk in crcs.chunks_mut(400) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{}", i))
                .collect::<Vec<_>>()
                .join(", ");
            let q = format!(
                "SELECT r.crc, r.system_id, s.name, r.game_name, r.status
                 FROM dat_roms r
                 JOIN systems s ON s.id = r.system_id
                 WHERE r.crc IN ({})",
                placeholders
            );
            let mut s = self.conn.prepare(&q)?;
            let p: Vec<rusqlite::types::Value> =
                chunk.iter().map(|c| c.clone().into()).collect();
            let r_rows = s.query_map(rusqlite::params_from_iter(p), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for r in r_rows {
                let (crc, sys_id, sys_name, game_name, status) = r?;
                by_crc
                    .entry(crc)
                    .or_default()
                    .push((sys_id, sys_name, game_name, status));
            }
        }

        for chunk in sha1s.chunks_mut(400) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{}", i))
                .collect::<Vec<_>>()
                .join(", ");
            let q = format!(
                "SELECT r.sha1, r.system_id, s.name, r.game_name, r.status
                 FROM dat_roms r
                 JOIN systems s ON s.id = r.system_id
                 WHERE r.sha1 IN ({})",
                placeholders
            );
            let mut s = self.conn.prepare(&q)?;
            let p: Vec<rusqlite::types::Value> =
                chunk.iter().map(|h| h.clone().into()).collect();
            let r_rows = s.query_map(rusqlite::params_from_iter(p), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for r in r_rows {
                let (sha1, sys_id, sys_name, game_name, status) = r?;
                by_sha1
                    .entry(sha1)
                    .or_default()
                    .push((sys_id, sys_name, game_name, status));
            }
        }

        for ex in &mut out {
            let dup_match = ex
                .crc
                .as_deref()
                .and_then(|c| by_crc.get(c))
                .and_then(|list| {
                    list.iter()
                        .find(|(sid, _, _, st)| *sid == ex.system_id && st == "have")
                        .map(|(_, _, g, _)| g.clone())
                })
                .or_else(|| {
                    ex.sha1
                        .as_deref()
                        .and_then(|h| by_sha1.get(h))
                        .and_then(|list| {
                            list.iter()
                                .find(|(sid, _, _, st)| *sid == ex.system_id && st == "have")
                                .map(|(_, _, g, _)| g.clone())
                        })
                });

            if let Some(dup_game) = dup_match {
                ex.classification = "duplicate".to_string();
                ex.matched_game_name = Some(dup_game);
                continue;
            }

            let cross_match = ex
                .crc
                .as_deref()
                .and_then(|c| by_crc.get(c))
                .and_then(|list| {
                    list.iter()
                        .find(|(sid, _, _, _)| *sid != ex.system_id)
                        .map(|(_, sname, g, _)| (sname.clone(), g.clone()))
                })
                .or_else(|| {
                    ex.sha1
                        .as_deref()
                        .and_then(|h| by_sha1.get(h))
                        .and_then(|list| {
                            list.iter()
                                .find(|(sid, _, _, _)| *sid != ex.system_id)
                                .map(|(_, sname, g, _)| (sname.clone(), g.clone()))
                        })
                });

            if let Some((other_sys, other_game)) = cross_match {
                ex.classification = "wrong_system".to_string();
                ex.matched_system_name = Some(other_sys);
                ex.matched_game_name = Some(other_game);
            } else {
                ex.classification = crate::classify::classify_extra_filename(
                    &ex.file_name,
                    ex.archive_member.as_deref(),
                );
            }
        }
        Ok(out)
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let get_val = |k: &str| -> String {
            self.conn
                .query_row("SELECT value FROM settings WHERE key = ?1", params![k], |r| {
                    r.get(0)
                })
                .unwrap_or_default()
        };
        let region_order = get_val("one_g1r_region_order");
        Ok(AppSettings {
            seven_zip_path: get_val("seven_zip_path"),
            chdman_path: get_val("chdman_path"),
            ra_username: get_val("ra_username"),
            ra_api_key: get_val("ra_api_key"),
            main_rom_folder: get_val("main_rom_folder"),
            hide_empty_consoles: get_val("hide_empty_consoles") == "true",
            one_g1r_enabled: get_val("one_g1r_enabled") == "true",
            one_g1r_region_order: if region_order.trim().is_empty() {
                "USA,World,Europe,Japan,Other".to_string()
            } else {
                region_order
            },
        })
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let hide_str = if settings.hide_empty_consoles {
            "true".to_string()
        } else {
            "false".to_string()
        };
        let one_g1r_str = if settings.one_g1r_enabled {
            "true".to_string()
        } else {
            "false".to_string()
        };
        let pairs = [
            ("seven_zip_path", &settings.seven_zip_path),
            ("chdman_path", &settings.chdman_path),
            ("ra_username", &settings.ra_username),
            ("ra_api_key", &settings.ra_api_key),
            ("main_rom_folder", &settings.main_rom_folder),
            ("hide_empty_consoles", &hide_str),
            ("one_g1r_enabled", &one_g1r_str),
            ("one_g1r_region_order", &settings.one_g1r_region_order),
        ];
        for (k, v) in pairs {
            self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        Ok(())
    }

    pub fn log_activity(
        &self,
        timestamp: &str,
        kind: &str,
        summary: &str,
        details: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO activity_log (timestamp, kind, summary, details) VALUES (?1, ?2, ?3, ?4)",
            params![timestamp, kind, summary, details],
        )?;
        self.conn.execute(
            "DELETE FROM activity_log WHERE id NOT IN (SELECT id FROM activity_log ORDER BY id DESC LIMIT 500)",
            [],
        )?;
        Ok(())
    }

    pub fn get_activity_log(&self, limit: i64) -> Result<Vec<ActivityEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, kind, summary, details FROM activity_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(ActivityEntry {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                kind: row.get(2)?,
                summary: row.get(3)?,
                details: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_activity_log(&self) -> Result<()> {
        self.conn.execute("DELETE FROM activity_log", [])?;
        Ok(())
    }

    pub fn search_all_roms(&self, query: &str, limit: i64) -> Result<Vec<RomEntryView>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let pattern = format!("%{}%", trimmed);
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status,
                    r.matched_file_path, r.matched_file_size, r.matched_crc
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id
             WHERE r.game_name LIKE ?1 OR r.rom_name LIKE ?1 OR r.crc LIKE ?1
             ORDER BY (CASE WHEN r.status = 'have' THEN 0 ELSE 1 END), s.name ASC, r.game_name ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], |row| {
            let raw_game_name: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let classification = crate::classify::classify_rom(&raw_game_name, &rom_name);
            let game_name = crate::classify::effective_game_name(&raw_game_name, &rom_name);
            Ok(RomEntryView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                size: row.get(6)?,
                crc: row.get(7)?,
                md5: row.get(8)?,
                sha1: row.get(9)?,
                serial: row.get(10)?,
                status: row.get(11)?,
                classification,
                matched_file_path: row.get(12)?,
                matched_file_size: row.get(13)?,
                matched_crc: row.get(14)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

fn replace_path_prefix(full_path: &str, old_prefix: &str, new_prefix: &str) -> Option<String> {
    if full_path.len() < old_prefix.len() {
        return None;
    }
    let (head, tail) = full_path.split_at(old_prefix.len());
    if !head.eq_ignore_ascii_case(old_prefix) {
        return None;
    }
    if tail.is_empty()
        || tail.starts_with('\\')
        || tail.starts_with('/')
        || tail.starts_with(" :: ")
    {
        Some(format!("{}{}", new_prefix, tail))
    } else {
        None
    }
}

fn append_region_filter(
    sql: &mut String,
    param_vals: &mut Vec<rusqlite::types::Value>,
    idx: &mut usize,
    reg: &str,
) {
    if reg.is_empty() || reg == "all" {
        return;
    }
    if reg == "Other Regions" {
        sql.push_str(
            " AND r.region NOT LIKE '%USA%' AND r.region NOT LIKE '%Europe%' AND r.region NOT LIKE '%Japan%' AND r.region NOT LIKE '%World%'",
        );
    } else {
        sql.push_str(&format!(" AND r.region LIKE ?{}", *idx));
        param_vals.push(format!("%{}%", reg).into());
        *idx += 1;
    }
}

pub(crate) fn folder_contains_files(folder: &str) -> bool {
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
                return !crate::scanner::is_ignored_dir(&name);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ParsedRomEntry;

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

        let missing_all = db.get_all_missing_roms(None, None, false, None).unwrap();
        assert_eq!(missing_all.len(), 2);

        let missing_usa = db
            .get_all_missing_roms(Some("Zelda"), Some("USA"), false, Some(10))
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
        let db = Database::open_in_memory().unwrap();
        let custom = AppSettings {
            seven_zip_path: "C:\\Tools\\7z.exe".to_string(),
            chdman_path: "C:\\Tools\\chdman.exe".to_string(),
            ra_username: "player1".to_string(),
            ra_api_key: "secret".to_string(),
            main_rom_folder: "E:\\ROMs".to_string(),
            hide_empty_consoles: true,
            one_g1r_enabled: true,
            one_g1r_region_order: "Europe,USA,World".to_string(),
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
    }
}
