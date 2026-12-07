use crate::db::{Database, GlobalHashRow, GlobalIngestRow};
use crate::error::AppResult;
use crate::models::{ParsedRomEntry, RomEntryView};
use crate::services::classify::{
    classify_rom, effective_game_name, matches_classification_filter,
};
use crate::services::scanner::{ScanExtraRow, ScanUpdateRow};
use rusqlite::params;
use std::collections::HashSet;

impl Database {
    pub fn backfill_serials(&mut self, system_id: i64, entries: &[ParsedRomEntry]) -> AppResult<()> {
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

    pub fn update_matched_rom_paths(&mut self, updates: &[(i64, String)]) -> AppResult<()> {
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

    pub fn clear_uncopied_rom_matches(
        &mut self,
        system_id: i64,
        kept_rom_ids: &HashSet<i64>,
    ) -> AppResult<()> {
        let mut all_ids: Vec<i64> = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id FROM dat_roms WHERE system_id = ?1 AND status != 'missing'")?;
            let rows = stmt.query_map(params![system_id], |r| r.get::<_, i64>(0))?;
            for r in rows {
                all_ids.push(r?);
            }
        }
        let to_clear: Vec<i64> = all_ids
            .into_iter()
            .filter(|id| !kept_rom_ids.contains(id))
            .collect();
        if to_clear.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE dat_roms
                 SET status = 'missing', matched_file_path = NULL, matched_file_size = NULL, matched_crc = NULL
                 WHERE id = ?1",
            )?;
            for id in to_clear {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_global_hash_index(&self) -> AppResult<Vec<GlobalHashRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.size, r.crc, r.md5, r.sha1
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id",
        )?;
        let rows = stmt.query_map([], |row| {
            let raw_game: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let game_name = effective_game_name(&raw_game, &rom_name);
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

    pub fn get_global_ingest_index(&self) -> AppResult<Vec<GlobalIngestRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id",
        )?;
        let rows = stmt.query_map([], |row| {
            let raw_game: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let game_name = effective_game_name(&raw_game, &rom_name);
            let classification = classify_rom(&game_name, &rom_name);
            Ok(GlobalIngestRow {
                rom_id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                classification,
                size: row.get(6)?,
                crc: row.get(7)?,
                md5: row.get(8)?,
                sha1: row.get(9)?,
                serial: row.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn mark_roms_have(&mut self, updates: &[(i64, String, i64, Option<String>)]) -> AppResult<()> {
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

    pub fn mark_roms_matched(
        &mut self,
        updates: &[(i64, String, String, i64, Option<String>)],
    ) -> AppResult<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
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
        tx.commit()?;
        Ok(())
    }

    pub fn get_system_roms_raw(&self, system_id: i64) -> AppResult<Vec<RomEntryView>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, r.game_name, r.rom_name, r.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status,
                    r.matched_file_path, r.matched_file_size, r.matched_crc
             FROM dat_roms r
             JOIN systems s ON s.id = r.system_id
             WHERE r.system_id = ?1
             ORDER BY r.game_name ASC, r.rom_name ASC",
        )?;

        let rows = stmt.query_map(params![system_id], map_rom_entry_row)?;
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
    ) -> AppResult<Vec<RomEntryView>> {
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
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), map_rom_entry_row)?;

        let mut out = Vec::new();
        for r in rows {
            let item = r?;
            if let Some(ref winners) = one_g1r_winners {
                if !winners.contains(&item.id) {
                    continue;
                }
            }
            if matches_classification_filter(&item.classification, classification_filter) {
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
        hidden_system_ids: &HashSet<i64>,
        limit: Option<i64>,
    ) -> AppResult<Vec<RomEntryView>> {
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
        if one_g1r_winners.is_none() && hidden_system_ids.is_empty() {
            if let Some(m) = max_rows {
                sql.push_str(&format!(" LIMIT {}", m));
            }
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), map_rom_entry_row)?;

        let mut out = Vec::new();
        for r in rows {
            let item = r?;
            if hidden_system_ids.contains(&item.system_id) {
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
        updates: &[ScanUpdateRow],
        extras: &[ScanExtraRow],
    ) -> AppResult<()> {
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

    pub fn search_all_roms(&self, query: &str, limit: i64) -> AppResult<Vec<RomEntryView>> {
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
        let rows = stmt.query_map(params![pattern, limit], map_rom_entry_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

fn map_rom_entry_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RomEntryView> {
    let raw_game_name: String = row.get(3)?;
    let rom_name: String = row.get(4)?;
    let classification = classify_rom(&raw_game_name, &rom_name);
    let game_name = effective_game_name(&raw_game_name, &rom_name);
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
