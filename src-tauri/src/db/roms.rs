use crate::db::{infer_verified_format_from_path, Database, GlobalHashRow, GlobalIngestRow};
use crate::error::{AppError, AppResult};
use crate::models::{GameDetailView, GameEntryView, GamePageResult, ParsedRomEntry, RomEntryView};
use crate::services::classify::{classify_rom, effective_game_name};
use crate::services::scanner::{ScanExtraRow, ScanUpdateRow};
use rusqlite::params;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct MatchedRomUpdate {
    pub rom_id: i64,
    pub status: String,
    pub matched_file_path: String,
    pub matched_file_size: i64,
    pub matched_crc: Option<String>,
    pub matched_md5: Option<String>,
    pub matched_sha1: Option<String>,
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VerifiedRomUpdate {
    pub rom_id: i64,
    pub status: String,
    pub matched_file_size: i64,
    pub matched_crc: Option<String>,
    pub matched_md5: Option<String>,
    pub matched_sha1: Option<String>,
    pub match_method: Option<String>,
    pub mismatch_reason: Option<String>,
}

impl Database {
    pub fn backfill_serials(&mut self, system_id: i64, entries: &[&ParsedRomEntry]) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE roms SET serial = ?1
                 WHERE system_id = ?2 AND rom_name = ?3 AND serial IS NULL",
            )?;
            for entry in entries {
                if let Some(ref serial) = entry.serial {
                    stmt.execute(params![serial, system_id, entry.rom_name])?;
                }
            }
        }
        tx.commit()?;
        self.rebuild_games_fts_for_system(system_id)?;
        Ok(())
    }

    pub fn update_matched_rom_paths(&mut self, updates: &[(i64, String)]) -> AppResult<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE roms SET matched_file_path = ?1, verified_format = ?2 WHERE id = ?3",
            )?;
            for (rom_id, new_path) in updates {
                let fmt = infer_verified_format_from_path(new_path);
                stmt.execute(params![new_path, fmt, rom_id])?;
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
                .prepare("SELECT id FROM roms WHERE system_id = ?1 AND status != 'missing'")?;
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
                "UPDATE roms
                 SET status = 'missing', matched_file_path = NULL, matched_file_size = NULL,
                     matched_crc = NULL, matched_md5 = NULL, matched_sha1 = NULL,
                     verified_format = NULL, match_method = NULL, mismatch_reason = NULL
                 WHERE id = ?1",
            )?;
            for id in to_clear {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        self.recompute_game_rollups(system_id)?;
        self.recompute_1g1r(Some(system_id))?;
        self.rematch_native_ports_for_system_if_populated(system_id);
        Ok(())
    }

    pub fn get_global_hash_index(&self) -> AppResult<Vec<GlobalHashRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.system_id, s.name, g.name, r.rom_name, r.size, r.crc, r.md5, r.sha1
             FROM roms r
             JOIN games g ON g.id = r.game_id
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
            "SELECT r.id, r.system_id, s.name, g.name, r.rom_name, g.region, g.classification,
                    r.size, r.crc, r.md5, r.sha1, r.serial
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id",
        )?;
        let rows = stmt.query_map([], |row| {
            let raw_game: String = row.get(3)?;
            let rom_name: String = row.get(4)?;
            let game_name = effective_game_name(&raw_game, &rom_name);
            Ok(GlobalIngestRow {
                rom_id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                game_name,
                rom_name,
                region: row.get(5)?,
                classification: row.get(6)?,
                size: row.get(7)?,
                crc: row.get(8)?,
                md5: row.get(9)?,
                sha1: row.get(10)?,
                serial: row.get(11)?,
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
        let mut touched_systems: HashSet<i64> = HashSet::new();
        let tx = self.conn.transaction()?;
        {
            let mut sel = tx.prepare("SELECT system_id FROM roms WHERE id = ?1")?;
            let mut stmt = tx.prepare(
                "UPDATE roms
                 SET status = 'have', matched_file_path = ?1, matched_file_size = ?2,
                     matched_crc = ?3, matched_sha1 = NULL, verified_format = ?4,
                     match_method = 'exact_hash', mismatch_reason = NULL
                 WHERE id = ?5",
            )?;
            for (rom_id, path, size, crc) in updates {
                let fmt = infer_verified_format_from_path(path);
                stmt.execute(params![path, size, crc, fmt, rom_id])?;
                if let Ok(sid) = sel.query_row(params![rom_id], |r| r.get::<_, i64>(0)) {
                    touched_systems.insert(sid);
                }
            }
        }
        tx.commit()?;
        for sid in touched_systems {
            self.recompute_game_rollups(sid)?;
            self.recompute_1g1r(Some(sid))?;
            self.rematch_native_ports_for_system_if_populated(sid);
        }
        Ok(())
    }

    pub fn mark_roms_matched(&mut self, updates: &[MatchedRomUpdate]) -> AppResult<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let mut touched_systems: HashSet<i64> = HashSet::new();
        let tx = self.conn.transaction()?;
        {
            let mut sel = tx.prepare("SELECT system_id FROM roms WHERE id = ?1")?;
            let mut stmt = tx.prepare(
                "UPDATE roms
                 SET status = ?1, matched_file_path = ?2, matched_file_size = ?3,
                     matched_crc = ?4, matched_md5 = ?5, matched_sha1 = ?6,
                     verified_format = ?7, match_method = ?8, mismatch_reason = ?9
                 WHERE id = ?10",
            )?;
            for u in updates {
                let fmt = infer_verified_format_from_path(&u.matched_file_path);
                stmt.execute(params![
                    u.status,
                    u.matched_file_path,
                    u.matched_file_size,
                    u.matched_crc,
                    u.matched_md5,
                    u.matched_sha1,
                    fmt,
                    u.match_method,
                    u.mismatch_reason,
                    u.rom_id,
                ])?;
                if let Ok(sid) = sel.query_row(params![u.rom_id], |r| r.get::<_, i64>(0)) {
                    touched_systems.insert(sid);
                }
            }
        }
        tx.commit()?;
        for sid in touched_systems {
            self.recompute_game_rollups(sid)?;
            self.recompute_1g1r(Some(sid))?;
            self.rematch_native_ports_for_system_if_populated(sid);
        }
        Ok(())
    }

    pub fn update_verified_roms(&mut self, updates: &[VerifiedRomUpdate]) -> AppResult<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let mut touched_systems: HashSet<i64> = HashSet::new();
        let tx = self.conn.transaction()?;
        {
            let mut sel = tx.prepare("SELECT system_id FROM roms WHERE id = ?1")?;
            let mut stmt = tx.prepare(
                "UPDATE roms
                 SET status = ?1, matched_file_size = ?2,
                     matched_crc = ?3, matched_md5 = ?4, matched_sha1 = ?5,
                     match_method = COALESCE(?6, match_method), mismatch_reason = ?7
                 WHERE id = ?8",
            )?;
            for u in updates {
                stmt.execute(params![
                    u.status,
                    u.matched_file_size,
                    u.matched_crc,
                    u.matched_md5,
                    u.matched_sha1,
                    u.match_method,
                    u.mismatch_reason,
                    u.rom_id,
                ])?;
                if let Ok(sid) = sel.query_row(params![u.rom_id], |r| r.get::<_, i64>(0)) {
                    touched_systems.insert(sid);
                }
            }
        }
        tx.commit()?;
        for sid in touched_systems {
            self.recompute_game_rollups(sid)?;
            self.recompute_1g1r(Some(sid))?;
            self.rematch_native_ports_for_system_if_populated(sid);
        }
        Ok(())
    }

    pub fn get_system_roms_raw(&self, system_id: i64) -> AppResult<Vec<RomEntryView>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE r.system_id = ?1
             ORDER BY g.name ASC, r.rom_name ASC",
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
        let one_g1r = self
            .get_settings()
            .map(|s| s.one_g1r_enabled)
            .unwrap_or(false);

        let mut sql = String::from(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE r.system_id = ?1",
        );

        let mut param_vals: Vec<rusqlite::types::Value> = vec![system_id.into()];
        let mut idx = 2;

        if one_g1r {
            sql.push_str(" AND g.is_1g1r = 1");
        }
        if let Some(st) = status_filter {
            if !st.is_empty() && st != "all" {
                sql.push_str(&format!(" AND r.status = ?{}", idx));
                param_vals.push(st.to_string().into());
                idx += 1;
            }
        }
        if let Some(cls) = classification_filter {
            if !cls.is_empty() && cls != "all" {
                sql.push_str(&format!(" AND g.classification = ?{}", idx));
                param_vals.push(cls.to_string().into());
                idx += 1;
            }
        }
        if let Some(reg) = region {
            append_region_filter(&mut sql, &mut param_vals, &mut idx, reg, "g.region");
        }
        if let Some(q) = search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                if let Some(fts_query) = build_fts_query(trimmed) {
                    sql.push_str(&format!(
                        " AND g.id IN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?{} AND system_id = ?{})",
                        idx,
                        idx + 1
                    ));
                    param_vals.push(fts_query.into());
                    param_vals.push(system_id.into());
                } else {
                    sql.push_str(&format!(
                        " AND (g.name LIKE ?{} OR r.rom_name LIKE ?{} OR COALESCE(r.crc, '') LIKE ?{})",
                        idx, idx, idx
                    ));
                    param_vals.push(format!("%{}%", trimmed).into());
                }
            }
        }

        sql.push_str(" ORDER BY g.name ASC, r.rom_name ASC");
        if let Some(m) = limit.filter(|&l| l > 0) {
            sql.push_str(&format!(" LIMIT {}", m));
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), map_rom_entry_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_system_games(
        &self,
        system_id: i64,
        status_filter: Option<&str>,
        search: Option<&str>,
        region: Option<&str>,
        classification_filter: Option<&str>,
        ra_filter: Option<&str>,
        port_filter: Option<&str>,
        favorite_only: Option<bool>,
        play_status: Option<&str>,
        sort_by: Option<&str>,
        sort_dir: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> AppResult<GamePageResult> {
        let one_g1r = self
            .get_settings()
            .map(|s| s.one_g1r_enabled)
            .unwrap_or(false);

        let mut where_sql = String::from(" WHERE g.system_id = ?1");
        let mut param_vals: Vec<rusqlite::types::Value> = vec![system_id.into()];
        let mut idx = 2;

        if one_g1r {
            where_sql.push_str(" AND g.is_1g1r = 1");
        }
        if favorite_only == Some(true) {
            where_sql.push_str(" AND g.is_favorite = 1");
        }
        if let Some(ps) = play_status {
            if !ps.is_empty() && ps != "all" {
                where_sql.push_str(&format!(" AND g.play_status = ?{}", idx));
                param_vals.push(ps.to_string().into());
                idx += 1;
            }
        }
        if let Some(st) = status_filter {
            if !st.is_empty() && st != "all" {
                where_sql.push_str(&format!(" AND g.status = ?{}", idx));
                param_vals.push(st.to_string().into());
                idx += 1;
            }
        }
        if let Some(cls) = classification_filter {
            if !cls.is_empty() && cls != "all" {
                where_sql.push_str(&format!(" AND g.classification = ?{}", idx));
                param_vals.push(cls.to_string().into());
                idx += 1;
            }
        }
        if let Some(reg) = region {
            append_region_filter(&mut where_sql, &mut param_vals, &mut idx, reg, "g.region");
        }
        if let Some(ra) = ra_filter {
            match ra {
                "supported" => {
                    where_sql.push_str(" AND g.ra_status = 'supported'");
                }
                "wrong_revision" => {
                    where_sql.push_str(" AND g.ra_status = 'wrong_revision'");
                }
                "any" => {
                    where_sql.push_str(" AND g.ra_game_id IS NOT NULL");
                }
                _ => {}
            }
        }
        if let Some(port) = port_filter {
            match port {
                "any" => {
                    where_sql.push_str(
                        " AND EXISTS (SELECT 1 FROM game_native_ports gnp WHERE gnp.game_id = g.id)",
                    );
                }
                "installed_ready" | "rom_verified_ready" | "wrong_revision" | "rom_missing" => {
                    where_sql.push_str(&format!(
                        " AND EXISTS (SELECT 1 FROM game_native_ports gnp WHERE gnp.game_id = g.id AND gnp.status = ?{})",
                        idx
                    ));
                    param_vals.push(port.to_string().into());
                    idx += 1;
                }
                _ => {}
            }
        }
        if let Some(q) = search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                if let Some(fts_query) = build_fts_query(trimmed) {
                    where_sql.push_str(&format!(
                        " AND g.id IN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?{} AND system_id = ?{})",
                        idx,
                        idx + 1
                    ));
                    param_vals.push(fts_query.into());
                    param_vals.push(system_id.into());
                    idx += 2;
                } else {
                    where_sql.push_str(&format!(" AND g.name LIKE ?{}", idx));
                    param_vals.push(format!("%{}%", trimmed).into());
                    idx += 1;
                }
            }
        }

        let count_sql = format!("SELECT COUNT(*) FROM games g{}", where_sql);
        let total_count: i64 = self.conn.query_row(
            &count_sql,
            rusqlite::params_from_iter(param_vals.clone()),
            |row| row.get(0),
        )?;

        let dir_sql = if matches!(sort_dir, Some("desc") | Some("DESC")) {
            "DESC"
        } else {
            "ASC"
        };
        let order_col = match sort_by.unwrap_or("name") {
            "region" => "g.region",
            "status" => "g.status",
            "size" => "g.total_size",
            "format" => "(SELECT r.verified_format FROM roms r WHERE r.game_id = g.id AND r.verified_format IS NOT NULL LIMIT 1)",
            "ra" => "COALESCE(g.ra_achievement_count, 0)",
            "port" => "(SELECT gnp.status FROM game_native_ports gnp WHERE gnp.game_id = g.id LIMIT 1)",
            "play_time" => "g.play_time_secs",
            "last_played" => "COALESCE(g.last_played_at, '')",
            "rating" => "COALESCE(m.rating, 0)",
            "year" => "COALESCE(m.release_year, 0)",
            _ => "g.name",
        };

        let page_limit = limit.clamp(1, 1000);
        let page_offset = offset.max(0);
        let data_sql = format!(
            "SELECT {}
             FROM games g
             JOIN systems s ON s.id = g.system_id
             LEFT JOIN game_metadata m ON m.game_id = g.id
             {}
             ORDER BY {} {}, g.name ASC
             LIMIT ?{} OFFSET ?{}",
            GAME_ENTRY_SELECT_COLS,
            where_sql,
            order_col,
            dir_sql,
            idx,
            idx + 1
        );
        param_vals.push(page_limit.into());
        param_vals.push(page_offset.into());

        let mut stmt = self.conn.prepare(&data_sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(param_vals), map_game_entry_row)?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        let has_more = page_offset + (items.len() as i64) < total_count;
        Ok(GamePageResult {
            items,
            total_count,
            has_more,
        })
    }

    pub fn get_game_detail(&self, game_id: i64) -> AppResult<GameDetailView> {
        let sql = format!(
            "SELECT {}
             FROM games g
             JOIN systems s ON s.id = g.system_id
             LEFT JOIN game_metadata m ON m.game_id = g.id
             WHERE g.id = ?1",
            GAME_ENTRY_SELECT_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let game = stmt
            .query_row(params![game_id], map_game_entry_row)
            .map_err(|_| AppError::NotFound(format!("Game {} not found", game_id)))?;

        let mut rom_stmt = self.conn.prepare(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE r.game_id = ?1
             ORDER BY r.rom_name ASC",
        )?;
        let mut roms = Vec::new();
        for r in rom_stmt.query_map(params![game_id], map_rom_entry_row)? {
            roms.push(r?);
        }

        let family_root = game.parent_game_id.unwrap_or(game.id);
        let clone_sql = format!(
            "SELECT {}
             FROM games g
             JOIN systems s ON s.id = g.system_id
             LEFT JOIN game_metadata m ON m.game_id = g.id
             WHERE g.system_id = ?1 AND (g.id = ?2 OR g.parent_game_id = ?2)
             ORDER BY g.is_1g1r DESC, g.name ASC",
            GAME_ENTRY_SELECT_COLS
        );
        let mut clone_stmt = self.conn.prepare(&clone_sql)?;
        let mut clones = Vec::new();
        for r in clone_stmt.query_map(params![game.system_id, family_root], map_game_entry_row)? {
            let item = r?;
            if item.id != game.id {
                clones.push(item);
            }
        }

        let native_ports = self.get_game_native_ports(game_id).unwrap_or_default();
        let metadata = self.get_game_metadata(game_id).unwrap_or(None);
        let collection_ids = self.get_game_collection_ids(game_id).unwrap_or_default();
        let emulator_profiles = self
            .list_emulator_profiles(Some(game.system_id))
            .unwrap_or_default();
        Ok(GameDetailView {
            game,
            roms,
            clones,
            native_ports,
            metadata,
            collection_ids,
            emulator_profiles,
        })
    }

    pub fn get_all_missing_roms(
        &self,
        search: Option<&str>,
        region: Option<&str>,
        hidden_system_ids: &HashSet<i64>,
        limit: Option<i64>,
    ) -> AppResult<Vec<RomEntryView>> {
        let one_g1r = self
            .get_settings()
            .map(|s| s.one_g1r_enabled)
            .unwrap_or(false);

        let mut sql = String::from(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE r.status IN ('missing', 'bad_hash')",
        );

        let mut param_vals: Vec<rusqlite::types::Value> = Vec::new();
        let mut idx = 1;

        if one_g1r {
            sql.push_str(" AND g.is_1g1r = 1");
        }
        if let Some(reg) = region {
            append_region_filter(&mut sql, &mut param_vals, &mut idx, reg, "g.region");
        }
        if let Some(q) = search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                sql.push_str(&format!(
                    " AND (g.name LIKE ?{} OR r.rom_name LIKE ?{} OR s.name LIKE ?{})",
                    idx, idx, idx
                ));
                param_vals.push(format!("%{}%", trimmed).into());
            }
        }

        let max_rows = limit.filter(|&l| l > 0).map(|l| l as usize);
        sql.push_str(" ORDER BY s.name ASC, g.name ASC");
        if hidden_system_ids.is_empty() {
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
            "UPDATE roms
             SET status = 'missing', matched_file_path = NULL, matched_file_size = NULL,
                 matched_crc = NULL, matched_md5 = NULL, matched_sha1 = NULL,
                 verified_format = NULL, match_method = NULL, mismatch_reason = NULL
             WHERE system_id = ?1",
            params![system_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "UPDATE roms
                 SET status = ?1, matched_file_path = ?2, matched_file_size = ?3,
                     matched_crc = ?4, matched_md5 = ?5, matched_sha1 = ?6,
                     verified_format = ?7, match_method = ?8, mismatch_reason = ?9
                 WHERE id = ?10",
            )?;
            for u in updates {
                stmt.execute(params![
                    u.status,
                    u.matched_file_path,
                    u.matched_file_size,
                    u.matched_crc,
                    u.matched_md5,
                    u.matched_sha1,
                    u.verified_format,
                    u.match_method,
                    u.mismatch_reason,
                    u.rom_id,
                ])?;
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
        self.recompute_game_rollups(system_id)?;
        self.recompute_1g1r(Some(system_id))?;
        self.rematch_native_ports_for_system_if_populated(system_id);
        Ok(())
    }

    pub(crate) fn rematch_native_ports_for_system_if_populated(&mut self, system_id: i64) {
        let has_ports: bool = self
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM native_ports)", [], |r| r.get(0))
            .unwrap_or(false);
        if has_ports {
            let _ = self.rematch_game_native_ports_for_system(system_id);
        }
    }

    pub fn search_all_roms(&self, query: &str, limit: i64) -> AppResult<Vec<RomEntryView>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(fts_query) = build_fts_query(trimmed) {
            let mut stmt = self.conn.prepare(
                "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                        r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                        r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                        r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
                 FROM games_fts f
                 JOIN games g ON g.id = f.game_id
                 JOIN roms r ON r.game_id = g.id
                 JOIN systems s ON s.id = g.system_id
                 WHERE games_fts MATCH ?1
                 ORDER BY (CASE WHEN r.status = 'have' THEN 0 ELSE 1 END), s.name ASC, g.name ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![fts_query, limit], map_rom_entry_row)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            return Ok(out);
        }

        let pattern = format!("%{}%", trimmed);
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE g.name LIKE ?1 OR r.rom_name LIKE ?1 OR COALESCE(r.crc, '') LIKE ?1
             ORDER BY (CASE WHEN r.status = 'have' THEN 0 ELSE 1 END), s.name ASC, g.name ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], map_rom_entry_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_roms_for_game_ids(&self, game_ids: &[i64]) -> AppResult<Vec<RomEntryView>> {
        if game_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = (1..=game_ids.len())
            .map(|i| format!("?{}", i))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT r.id, r.game_id, r.system_id, s.name, g.name, r.rom_name, g.region,
                    r.size, r.crc, r.md5, r.sha1, r.serial, r.status, g.classification,
                    r.matched_file_path, r.matched_file_size, r.matched_crc, r.matched_md5,
                    r.verified_format, r.matched_sha1, r.match_method, r.mismatch_reason
             FROM roms r
             JOIN games g ON g.id = r.game_id
             JOIN systems s ON s.id = r.system_id
             WHERE r.game_id IN ({placeholders})
             ORDER BY g.name ASC, r.rom_name ASC"
        );
        let p: Vec<rusqlite::types::Value> = game_ids.iter().map(|id| (*id).into()).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(p), map_rom_entry_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_games_for_boxart(
        &self,
        system_id: i64,
        retry_missing: bool,
        owned_only: bool,
    ) -> AppResult<Vec<(i64, String)>> {
        let mut sql = String::from("SELECT id, name FROM games WHERE system_id = ?1");
        if owned_only {
            sql.push_str(" AND status IN ('have', 'partial')");
        }
        if retry_missing {
            sql.push_str(" AND boxart_status IN ('pending', 'missing')");
        } else {
            sql.push_str(" AND boxart_status = 'pending'");
        }
        sql.push_str(" ORDER BY name ASC");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![system_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_games_boxart_status(&mut self, updates: &[(i64, &str)]) -> AppResult<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("UPDATE games SET boxart_status = ?1 WHERE id = ?2")?;
            for (game_id, status) in updates {
                stmt.execute(params![status, game_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn reset_boxart_status(&mut self, system_id: Option<i64>) -> AppResult<()> {
        if let Some(sid) = system_id {
            self.conn.execute(
                "UPDATE games SET boxart_status = 'pending' WHERE system_id = ?1",
                params![sid],
            )?;
        } else {
            self.conn
                .execute("UPDATE games SET boxart_status = 'pending'", [])?;
        }
        Ok(())
    }

    pub fn get_boxart_counts(&self) -> AppResult<(i64, i64, i64)> {
        let row = self.conn.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN boxart_status = 'cached' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN boxart_status = 'missing' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN boxart_status = 'pending' THEN 1 ELSE 0 END), 0)
             FROM games",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        Ok(row)
    }

    pub fn list_games_for_ra_sync(
        &self,
        system_id: i64,
    ) -> AppResult<Vec<crate::services::retroachievements::RaLocalGameInput>> {
        let mut game_map: std::collections::BTreeMap<
            i64,
            crate::services::retroachievements::RaLocalGameInput,
        > = std::collections::BTreeMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.parent_game_id, g.name, r.md5, r.matched_md5
             FROM games g
             LEFT JOIN roms r ON r.game_id = g.id
             WHERE g.system_id = ?1",
        )?;
        let rows = stmt.query_map(params![system_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        for row in rows {
            let (gid, parent_id, name, md5, matched_md5) = row?;
            let entry = game_map.entry(gid).or_insert_with(|| {
                crate::services::retroachievements::RaLocalGameInput {
                    game_id: gid,
                    parent_game_id: parent_id,
                    name,
                    md5_candidates: Vec::new(),
                }
            });
            if let Some(m) = md5.filter(|s| !s.trim().is_empty()) {
                entry.md5_candidates.push(m);
            }
            if let Some(m) = matched_md5.filter(|s| !s.trim().is_empty()) {
                entry.md5_candidates.push(m);
            }
        }
        Ok(game_map.into_values().collect())
    }

    pub fn apply_ra_matches(
        &mut self,
        system_id: i64,
        updates: &[crate::services::retroachievements::RaGameMatchUpdate],
    ) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE games SET ra_game_id = NULL, ra_achievement_count = NULL, ra_status = NULL WHERE system_id = ?1",
            params![system_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "UPDATE games
                 SET ra_game_id = ?1, ra_achievement_count = ?2, ra_status = ?3
                 WHERE id = ?4",
            )?;
            for u in updates {
                stmt.execute(params![
                    u.ra_game_id,
                    u.num_achievements,
                    u.status,
                    u.game_id
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

pub fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

fn map_rom_entry_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RomEntryView> {
    let raw_game_name: String = row.get(4)?;
    let rom_name: String = row.get(5)?;
    let classification: String = row
        .get::<_, Option<String>>(13)?
        .unwrap_or_else(|| classify_rom(&raw_game_name, &rom_name));
    let game_name = effective_game_name(&raw_game_name, &rom_name);
    Ok(RomEntryView {
        id: row.get(0)?,
        game_id: row.get(1)?,
        system_id: row.get(2)?,
        system_name: row.get(3)?,
        game_name,
        rom_name,
        region: row.get(6)?,
        size: row.get(7)?,
        crc: row.get(8)?,
        md5: row.get(9)?,
        sha1: row.get(10)?,
        serial: row.get(11)?,
        status: row.get(12)?,
        classification,
        matched_file_path: row.get(14)?,
        matched_file_size: row.get(15)?,
        matched_crc: row.get(16)?,
        matched_md5: row.get(17)?,
        verified_format: row.get(18)?,
        matched_sha1: row.get(19)?,
        match_method: row.get(20)?,
        mismatch_reason: row.get(21)?,
    })
}

pub(crate) const GAME_ENTRY_SELECT_COLS: &str = "
    g.id, g.system_id, s.name, g.name, g.description, g.clone_of, g.parent_game_id,
    g.category, g.region, g.languages, g.revision_score, g.disc_number,
    g.classification, g.is_1g1r, g.status, g.total_size, g.matched_size,
    g.rom_count, g.matched_rom_count,
    (SELECT r.verified_format FROM roms r WHERE r.game_id = g.id AND r.verified_format IS NOT NULL LIMIT 1),
    (SELECT r.crc FROM roms r WHERE r.game_id = g.id AND r.crc IS NOT NULL LIMIT 1),
    (SELECT r.matched_file_path FROM roms r WHERE r.game_id = g.id AND r.matched_file_path IS NOT NULL LIMIT 1),
    g.ra_game_id, g.ra_achievement_count, g.ra_status, g.boxart_status, s.media_slug,
    (SELECT gnp.status FROM game_native_ports gnp WHERE gnp.game_id = g.id
     ORDER BY CASE gnp.status
        WHEN 'installed_ready' THEN 0
        WHEN 'rom_verified_ready' THEN 1
        WHEN 'wrong_revision' THEN 2
        ELSE 3
     END LIMIT 1),
    (SELECT r.mismatch_reason FROM roms r WHERE r.game_id = g.id AND r.status = 'bad_hash' AND r.mismatch_reason IS NOT NULL LIMIT 1),
    (SELECT r.match_method FROM roms r WHERE r.game_id = g.id AND r.status = 'bad_hash' AND r.match_method IS NOT NULL LIMIT 1),
    g.is_favorite, g.play_status, g.play_time_secs, g.play_count, g.last_played_at,
    m.release_year, m.genre, m.rating";

pub(crate) fn map_game_entry_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameEntryView> {
    Ok(GameEntryView {
        id: row.get(0)?,
        system_id: row.get(1)?,
        system_name: row.get(2)?,
        name: row.get(3)?,
        description: row.get(4)?,
        clone_of: row.get(5)?,
        parent_game_id: row.get(6)?,
        category: row.get(7)?,
        region: row.get(8)?,
        languages: row.get(9)?,
        revision_score: row.get(10)?,
        disc_number: row.get(11)?,
        classification: row.get(12)?,
        is_1g1r: row.get::<_, i64>(13)? != 0,
        status: row.get(14)?,
        total_size: row.get(15)?,
        matched_size: row.get(16)?,
        rom_count: row.get(17)?,
        matched_rom_count: row.get(18)?,
        primary_format: row.get(19)?,
        primary_crc: row.get(20)?,
        primary_matched_path: row.get(21)?,
        ra_game_id: row.get(22)?,
        ra_achievement_count: row.get(23)?,
        ra_status: row.get(24)?,
        boxart_status: row.get(25)?,
        boxart_path: row.get::<_, Option<String>>(26)?,
        pc_port_status: row.get(27)?,
        primary_mismatch_reason: row.get(28)?,
        primary_match_method: row.get(29)?,
        is_favorite: row.get::<_, i64>(30)? != 0,
        play_status: row.get(31)?,
        play_time_secs: row.get(32)?,
        play_count: row.get(33)?,
        last_played_at: row.get(34)?,
        release_year: row.get(35)?,
        genre: row.get(36)?,
        rating: row.get(37)?,
    })
}

pub(crate) fn append_region_filter(
    sql: &mut String,
    param_vals: &mut Vec<rusqlite::types::Value>,
    idx: &mut usize,
    reg: &str,
    col: &str,
) {
    if reg.is_empty() || reg == "all" {
        return;
    }
    if reg == "Other Regions" {
        sql.push_str(&format!(
            " AND {col} NOT LIKE '%USA%' AND {col} NOT LIKE '%Europe%' AND {col} NOT LIKE '%Japan%' AND {col} NOT LIKE '%World%'"
        ));
    } else {
        sql.push_str(&format!(" AND {col} LIKE ?{}", *idx));
        param_vals.push(format!("%{}%", reg).into());
        *idx += 1;
    }
}
