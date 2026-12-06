use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::models::{ParsedDat, SystemSubcategory, SystemSummary};
use crate::services::one_g1r::{select_1g1r_ids, OneG1RCandidate};
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use std::path::Path;

impl Database {
    pub fn insert_system(&mut self, dat_path: &str, parsed: &ParsedDat) -> AppResult<i64> {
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
    ) -> AppResult<()> {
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

    pub fn deduplicate_systems(&mut self, populated_system_ids: &HashSet<i64>) -> AppResult<usize> {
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
                .find(|(id, _)| populated_system_ids.contains(id))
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

    pub fn get_systems(&self) -> AppResult<Vec<SystemSummary>> {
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

        let rows = stmt.query_map([], map_system_summary_row)?;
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
            let counts = [
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
                row.get(10)?,
            ];
            Ok((sys_id, build_subcategories(counts)))
        })?;

        for sr in sub_rows {
            let (sys_id, subs) = sr?;
            sub_map.insert(sys_id, subs);
        }

        for sys in &mut out {
            if let Some(subs) = sub_map.remove(&sys.id) {
                sys.subcategories = subs;
            }
        }

        if let Ok(settings) = self.get_settings() {
            if settings.one_g1r_enabled {
                self.apply_1g1r_to_summaries(&mut out, None, &settings.one_g1r_region_order)?;
            }
        }
        Ok(out)
    }

    pub fn get_system(&self, system_id: i64) -> AppResult<SystemSummary> {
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
             WHERE s.id = ?1
             GROUP BY s.id",
        )?;

        let mut rows = stmt.query_map(params![system_id], map_system_summary_row)?;
        let mut summary = match rows.next() {
            Some(r) => r?,
            None => return Err(AppError::NotFound(format!("System {} not found", system_id))),
        };

        let mut sub_stmt = self.conn.prepare(
            "SELECT
                COALESCE(SUM(CASE WHEN region LIKE '%USA%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%USA%' AND status = 'have' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%Europe%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%Europe%' AND status = 'have' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%Japan%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%Japan%' AND status = 'have' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%World%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END), 0)
             FROM dat_roms
             WHERE system_id = ?1",
        )?;
        summary.subcategories = sub_stmt.query_row(params![system_id], |row| {
            let counts = [
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
            ];
            Ok(build_subcategories(counts))
        })?;

        if let Ok(settings) = self.get_settings() {
            if settings.one_g1r_enabled {
                let mut single = [summary];
                self.apply_1g1r_to_summaries(
                    &mut single,
                    Some(system_id),
                    &settings.one_g1r_region_order,
                )?;
                return Ok(single.into_iter().next().unwrap());
            }
        }

        Ok(summary)
    }

    pub(crate) fn apply_1g1r_to_summaries(
        &self,
        systems: &mut [SystemSummary],
        system_id_filter: Option<i64>,
        region_order: &str,
    ) -> AppResult<()> {
        let all_rows = self.load_1g1r_candidate_rows(system_id_filter)?;
        let winners = select_1g1r_ids(
            all_rows
                .iter()
                .map(|(id, sid, g, r, reg, st)| OneG1RCandidate {
                    id: *id,
                    system_id: *sid,
                    game_name: g,
                    rom_name: r,
                    region: reg,
                    status: st,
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
                sys.subcategories = build_subcategories(reg_counts);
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

    pub(crate) fn get_1g1r_winning_ids(
        &self,
        system_id: Option<i64>,
        region_order: &str,
    ) -> AppResult<HashSet<i64>> {
        let all_rows = self.load_1g1r_candidate_rows(system_id)?;
        Ok(select_1g1r_ids(
            all_rows
                .iter()
                .map(|(id, sid, g, r, reg, st)| OneG1RCandidate {
                    id: *id,
                    system_id: *sid,
                    game_name: g,
                    rom_name: r,
                    region: reg,
                    status: st,
                }),
            region_order,
        ))
    }

    fn load_1g1r_candidate_rows(
        &self,
        system_id: Option<i64>,
    ) -> AppResult<Vec<OneG1RCandidateRow>> {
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
        Ok(all_rows)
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

    pub fn rewrite_portable_dat_paths(&mut self, dats_dir: &Path) -> AppResult<()> {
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

    pub fn set_system_folder(&self, system_id: i64, folder_path: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE systems SET rom_folder = ?1 WHERE id = ?2",
            params![folder_path, system_id],
        )?;
        Ok(())
    }

    pub fn delete_system(&self, system_id: i64) -> AppResult<()> {
        self.conn
            .execute("DELETE FROM systems WHERE id = ?1", params![system_id])?;
        Ok(())
    }

    pub fn rewrite_system_folder_paths(
        &mut self,
        system_id: i64,
        old_folder: &str,
        new_folder: &str,
    ) -> AppResult<()> {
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
}

type OneG1RCandidateRow = (i64, i64, String, String, String, String);

fn map_system_summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SystemSummary> {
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
}

fn build_subcategories(counts: [i64; 10]) -> Vec<SystemSubcategory> {
    let labels = [
        ("USA", counts[0], counts[1]),
        ("Europe", counts[2], counts[3]),
        ("Japan", counts[4], counts[5]),
        ("World", counts[6], counts[7]),
        ("Other Regions", counts[8], counts[9]),
    ];
    labels
        .into_iter()
        .filter(|(_, total, _)| *total > 0)
        .map(|(k, total_roms, have_count)| SystemSubcategory {
            key: k.to_string(),
            label: k.to_string(),
            total_roms,
            have_count,
        })
        .collect()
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
