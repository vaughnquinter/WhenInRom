use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::models::{ParsedDat, SystemSubcategory, SystemSummary};
use crate::services::catalog::resolve_canonical_system;
use crate::services::classify::classify_rom;
use crate::services::one_g1r::{select_1g1r_game_ids, OneG1RGameCandidate};
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use std::path::Path;

struct RawSystemMergeRow {
    id: i64,
    name: String,
    dat_path: String,
    rom_folder: Option<String>,
    last_scanned: Option<String>,
    have_count: i64,
}

struct MergedSystemUpdate {
    id: i64,
    name: String,
    catalog_id: Option<String>,
    canonical_key: String,
    rom_folder: Option<String>,
    last_scanned: Option<String>,
}

impl Database {
    pub fn insert_system(&mut self, dat_path: &str, parsed: &ParsedDat) -> AppResult<i64> {
        let canon = resolve_canonical_system(&parsed.name);
        let cat = canon
            .catalog_id
            .and_then(crate::services::catalog::find_catalog_by_id);
        let media_slug = cat.map(|c| c.media_slug);
        let ra_console_id = cat.and_then(|c| c.ra_console_id);
        let region_order = self
            .get_settings()
            .map(|s| s.one_g1r_region_order)
            .unwrap_or_else(|_| "USA,World,Europe,Japan,Other".to_string());

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO systems (name, description, version, dat_path, catalog_id, canonical_key, media_slug, ra_console_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                canon.display_name,
                parsed.description,
                parsed.version,
                dat_path,
                canon.catalog_id,
                canon.canonical_key,
                media_slug,
                ra_console_id,
            ],
        )?;
        let system_id = tx.last_insert_rowid();

        let _ = insert_games_and_roms_tx(&tx, system_id, parsed)?;
        tx.commit()?;

        self.recompute_1g1r_with_order(Some(system_id), &region_order)?;
        self.rebuild_games_fts_for_system(system_id)?;
        Ok(system_id)
    }

    pub fn replace_system_dat(
        &mut self,
        system_id: i64,
        dat_path: &str,
        parsed: &ParsedDat,
    ) -> AppResult<()> {
        let canon = resolve_canonical_system(&parsed.name);
        let cat = canon
            .catalog_id
            .and_then(crate::services::catalog::find_catalog_by_id);
        let media_slug = cat.map(|c| c.media_slug);
        let ra_console_id = cat.and_then(|c| c.ra_console_id);
        let region_order = self
            .get_settings()
            .map(|s| s.one_g1r_region_order)
            .unwrap_or_else(|_| "USA,World,Europe,Japan,Other".to_string());

        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE systems
             SET name = ?1, description = ?2, version = ?3, dat_path = ?4, catalog_id = ?5,
                 canonical_key = ?6, media_slug = COALESCE(?7, media_slug),
                 ra_console_id = COALESCE(?8, ra_console_id), last_scanned = NULL
             WHERE id = ?9",
            params![
                canon.display_name,
                parsed.description,
                parsed.version,
                dat_path,
                canon.catalog_id,
                canon.canonical_key,
                media_slug,
                ra_console_id,
                system_id
            ],
        )?;

        // Snapshot Phase 2 & media state keyed by lowercase game name before cascading delete.
        struct SavedGameState {
            name_lower: String,
            boxart_status: String,
            is_favorite: i64,
            play_status: Option<String>,
            play_time_secs: i64,
            play_count: i64,
            last_played_at: Option<String>,
        }
        let mut saved_game_states: Vec<SavedGameState> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT LOWER(name), boxart_status, is_favorite, play_status,
                        play_time_secs, play_count, last_played_at
                 FROM games
                 WHERE system_id = ?1
                   AND (boxart_status != 'pending'
                        OR is_favorite != 0
                        OR play_status IS NOT NULL
                        OR play_time_secs > 0
                        OR play_count > 0
                        OR last_played_at IS NOT NULL)",
            )?;
            let rows = stmt.query_map(params![system_id], |r| {
                Ok(SavedGameState {
                    name_lower: r.get(0)?,
                    boxart_status: r.get(1)?,
                    is_favorite: r.get(2)?,
                    play_status: r.get(3)?,
                    play_time_secs: r.get(4)?,
                    play_count: r.get(5)?,
                    last_played_at: r.get(6)?,
                })
            })?;
            for r in rows {
                saved_game_states.push(r?);
            }
        }

        struct SavedMetadata {
            name_lower: String,
            release_year: Option<i64>,
            genre: Option<String>,
            developer: Option<String>,
            publisher: Option<String>,
            overview: Option<String>,
            players: Option<String>,
            rating: Option<f64>,
            provider: Option<String>,
            provider_game_id: Option<String>,
            screenshots_json: String,
            fetched_at: Option<String>,
        }
        let mut saved_metadata: Vec<SavedMetadata> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT LOWER(g.name), m.release_year, m.genre, m.developer, m.publisher,
                        m.overview, m.players, m.rating, m.provider, m.provider_game_id,
                        m.screenshots_json, m.fetched_at
                 FROM game_metadata m
                 JOIN games g ON g.id = m.game_id
                 WHERE g.system_id = ?1",
            )?;
            let rows = stmt.query_map(params![system_id], |r| {
                Ok(SavedMetadata {
                    name_lower: r.get(0)?,
                    release_year: r.get(1)?,
                    genre: r.get(2)?,
                    developer: r.get(3)?,
                    publisher: r.get(4)?,
                    overview: r.get(5)?,
                    players: r.get(6)?,
                    rating: r.get(7)?,
                    provider: r.get(8)?,
                    provider_game_id: r.get(9)?,
                    screenshots_json: r.get(10)?,
                    fetched_at: r.get(11)?,
                })
            })?;
            for r in rows {
                saved_metadata.push(r?);
            }
        }

        let mut saved_collections: Vec<(String, i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT LOWER(g.name), cg.collection_id, cg.added_at
                 FROM collection_games cg
                 JOIN games g ON g.id = cg.game_id
                 WHERE g.system_id = ?1",
            )?;
            let rows = stmt.query_map(params![system_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in rows {
                saved_collections.push(r?);
            }
        }

        struct SavedPlaySession {
            name_lower: String,
            launch_kind: String,
            launcher_name: String,
            started_at: String,
            ended_at: Option<String>,
            duration_secs: i64,
        }
        let mut saved_sessions: Vec<SavedPlaySession> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT LOWER(g.name), ps.launch_kind, ps.launcher_name,
                        ps.started_at, ps.ended_at, ps.duration_secs
                 FROM play_sessions ps
                 JOIN games g ON g.id = ps.game_id
                 WHERE g.system_id = ?1
                 ORDER BY ps.id ASC",
            )?;
            let rows = stmt.query_map(params![system_id], |r| {
                Ok(SavedPlaySession {
                    name_lower: r.get(0)?,
                    launch_kind: r.get(1)?,
                    launcher_name: r.get(2)?,
                    started_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    duration_secs: r.get(5)?,
                })
            })?;
            for r in rows {
                saved_sessions.push(r?);
            }
        }

        tx.execute(
            "DELETE FROM games_fts WHERE system_id = ?1",
            params![system_id],
        )?;
        tx.execute("DELETE FROM games WHERE system_id = ?1", params![system_id])?;
        tx.execute(
            "DELETE FROM scanned_extras WHERE system_id = ?1",
            params![system_id],
        )?;

        let new_game_ids = insert_games_and_roms_tx(&tx, system_id, parsed)?;

        if !saved_game_states.is_empty() {
            let mut stmt = tx.prepare(
                "UPDATE games
                 SET boxart_status = ?1,
                     is_favorite = ?2,
                     play_status = ?3,
                     play_time_secs = ?4,
                     play_count = ?5,
                     last_played_at = ?6
                 WHERE id = ?7",
            )?;
            for s in saved_game_states {
                if let Some(&new_id) = new_game_ids.get(&s.name_lower) {
                    stmt.execute(params![
                        s.boxart_status,
                        s.is_favorite,
                        s.play_status,
                        s.play_time_secs,
                        s.play_count,
                        s.last_played_at,
                        new_id,
                    ])?;
                }
            }
        }
        if !saved_metadata.is_empty() {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO game_metadata (
                    game_id, release_year, genre, developer, publisher, overview, players, rating,
                    provider, provider_game_id, screenshots_json, fetched_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for m in saved_metadata {
                if let Some(&new_id) = new_game_ids.get(&m.name_lower) {
                    stmt.execute(params![
                        new_id,
                        m.release_year,
                        m.genre,
                        m.developer,
                        m.publisher,
                        m.overview,
                        m.players,
                        m.rating,
                        m.provider,
                        m.provider_game_id,
                        m.screenshots_json,
                        m.fetched_at,
                    ])?;
                }
            }
        }
        if !saved_collections.is_empty() {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id, added_at)
                 VALUES (?1, ?2, ?3)",
            )?;
            for (name_lower, col_id, added_at) in saved_collections {
                if let Some(&new_id) = new_game_ids.get(&name_lower) {
                    stmt.execute(params![col_id, new_id, added_at])?;
                }
            }
        }
        if !saved_sessions.is_empty() {
            let mut stmt = tx.prepare(
                "INSERT INTO play_sessions (
                    game_id, launch_kind, launcher_name, started_at, ended_at, duration_secs
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for ps in saved_sessions {
                if let Some(&new_id) = new_game_ids.get(&ps.name_lower) {
                    stmt.execute(params![
                        new_id,
                        ps.launch_kind,
                        ps.launcher_name,
                        ps.started_at,
                        ps.ended_at,
                        ps.duration_secs,
                    ])?;
                }
            }
        }

        tx.commit()?;

        self.recompute_1g1r_with_order(Some(system_id), &region_order)?;
        self.rebuild_games_fts_for_system(system_id)?;
        self.rematch_native_ports_for_system_if_populated(system_id);
        Ok(())
    }

    pub fn recompute_game_rollups(&mut self, system_id: i64) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games
             SET
                rom_count = COALESCE((SELECT COUNT(*) FROM roms r WHERE r.game_id = games.id), 0),
                matched_rom_count = COALESCE((SELECT SUM(CASE WHEN r.status = 'have' THEN 1 ELSE 0 END) FROM roms r WHERE r.game_id = games.id), 0),
                total_size = COALESCE((SELECT SUM(COALESCE(r.size, 0)) FROM roms r WHERE r.game_id = games.id), 0),
                matched_size = COALESCE((SELECT SUM(CASE WHEN r.status IN ('have', 'bad_hash') THEN COALESCE(r.matched_file_size, r.size, 0) ELSE 0 END) FROM roms r WHERE r.game_id = games.id), 0),
                status = CASE
                    WHEN (SELECT COUNT(*) FROM roms r WHERE r.game_id = games.id) = 0 THEN 'missing'
                    WHEN (SELECT SUM(CASE WHEN r.status = 'have' THEN 1 ELSE 0 END) FROM roms r WHERE r.game_id = games.id)
                         = (SELECT COUNT(*) FROM roms r WHERE r.game_id = games.id) THEN 'have'
                    WHEN (SELECT SUM(CASE WHEN r.status = 'have' THEN 1 ELSE 0 END) FROM roms r WHERE r.game_id = games.id) > 0 THEN 'partial'
                    WHEN (SELECT SUM(CASE WHEN r.status = 'bad_hash' THEN 1 ELSE 0 END) FROM roms r WHERE r.game_id = games.id) > 0 THEN 'bad_hash'
                    ELSE 'missing'
                END
             WHERE system_id = ?1",
            params![system_id],
        )?;
        Ok(())
    }

    pub fn recompute_1g1r(&mut self, system_id: Option<i64>) -> AppResult<()> {
        let region_order = self
            .get_settings()
            .map(|s| s.one_g1r_region_order)
            .unwrap_or_else(|_| "USA,World,Europe,Japan,Other".to_string());
        self.recompute_1g1r_with_order(system_id, &region_order)
    }

    pub fn recompute_1g1r_with_order(
        &mut self,
        system_id: Option<i64>,
        region_order: &str,
    ) -> AppResult<()> {
        struct GameRow {
            id: i64,
            system_id: i64,
            name: String,
            clone_of: Option<String>,
            parent_game_id: Option<i64>,
            region: String,
            languages: String,
            classification: String,
            revision_score: i32,
            disc_number: Option<i32>,
            status: String,
        }

        let mut rows_vec: Vec<GameRow> = Vec::new();
        if let Some(sid) = system_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, name, clone_of, parent_game_id, region, languages,
                        classification, revision_score, disc_number, status
                 FROM games WHERE system_id = ?1",
            )?;
            let iter = stmt.query_map(params![sid], |row| {
                Ok(GameRow {
                    id: row.get(0)?,
                    system_id: row.get(1)?,
                    name: row.get(2)?,
                    clone_of: row.get(3)?,
                    parent_game_id: row.get(4)?,
                    region: row.get(5)?,
                    languages: row.get(6)?,
                    classification: row.get(7)?,
                    revision_score: row.get(8)?,
                    disc_number: row.get(9)?,
                    status: row.get(10)?,
                })
            })?;
            for r in iter {
                rows_vec.push(r?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, name, clone_of, parent_game_id, region, languages,
                        classification, revision_score, disc_number, status
                 FROM games",
            )?;
            let iter = stmt.query_map([], |row| {
                Ok(GameRow {
                    id: row.get(0)?,
                    system_id: row.get(1)?,
                    name: row.get(2)?,
                    clone_of: row.get(3)?,
                    parent_game_id: row.get(4)?,
                    region: row.get(5)?,
                    languages: row.get(6)?,
                    classification: row.get(7)?,
                    revision_score: row.get(8)?,
                    disc_number: row.get(9)?,
                    status: row.get(10)?,
                })
            })?;
            for r in iter {
                rows_vec.push(r?);
            }
        }

        let winners = select_1g1r_game_ids(
            rows_vec.iter().map(|g| OneG1RGameCandidate {
                id: g.id,
                system_id: g.system_id,
                name: &g.name,
                clone_of: g.clone_of.as_deref(),
                parent_game_id: g.parent_game_id,
                region: &g.region,
                languages: &g.languages,
                classification: &g.classification,
                revision_score: g.revision_score,
                disc_number: g.disc_number,
                status: &g.status,
            }),
            region_order,
        );

        let tx = self.conn.transaction()?;
        if let Some(sid) = system_id {
            tx.execute(
                "UPDATE games SET is_1g1r = 0 WHERE system_id = ?1",
                params![sid],
            )?;
        } else {
            tx.execute("UPDATE games SET is_1g1r = 0", [])?;
        }
        {
            let mut stmt = tx.prepare("UPDATE games SET is_1g1r = 1 WHERE id = ?1")?;
            for id in winners {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rebuild_games_fts_for_system(&mut self, system_id: i64) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM games_fts WHERE system_id = ?1",
            params![system_id],
        )?;
        tx.execute(
            "INSERT INTO games_fts (game_id, system_id, game_name, rom_names, crcs, serials)
             SELECT
                g.id,
                g.system_id,
                g.name,
                COALESCE(GROUP_CONCAT(r.rom_name, ' '), ''),
                COALESCE(GROUP_CONCAT(COALESCE(r.crc, ''), ' '), ''),
                COALESCE(GROUP_CONCAT(COALESCE(r.serial, ''), ' '), '')
             FROM games g
             LEFT JOIN roms r ON r.game_id = g.id
             WHERE g.system_id = ?1
             GROUP BY g.id",
            params![system_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn normalize_and_merge_systems(&mut self) -> AppResult<usize> {
        let empty_set = HashSet::new();
        self.deduplicate_systems(&empty_set)
    }

    pub fn deduplicate_systems(&mut self, populated_system_ids: &HashSet<i64>) -> AppResult<usize> {
        let mut rows_vec: Vec<RawSystemMergeRow> = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT
                    s.id,
                    s.name,
                    s.dat_path,
                    s.rom_folder,
                    s.last_scanned,
                    COALESCE((SELECT SUM(CASE WHEN g.status = 'have' THEN 1 ELSE 0 END) FROM games g WHERE g.system_id = s.id), 0)
                 FROM systems s
                 ORDER BY s.id ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(RawSystemMergeRow {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    dat_path: row.get(2)?,
                    rom_folder: row.get(3)?,
                    last_scanned: row.get(4)?,
                    have_count: row.get(5)?,
                })
            })?;
            for r in rows {
                rows_vec.push(r?);
            }
        }

        let mut groups: HashMap<String, Vec<RawSystemMergeRow>> = HashMap::new();
        for row in rows_vec {
            let canon = resolve_canonical_system(&row.name);
            groups.entry(canon.canonical_key).or_default().push(row);
        }

        let mut to_delete: Vec<i64> = Vec::new();
        let mut to_update: Vec<MergedSystemUpdate> = Vec::new();

        for (canonical_key, list) in groups {
            let survivor = list
                .iter()
                .max_by_key(|r| {
                    (
                        populated_system_ids.contains(&r.id),
                        r.rom_folder
                            .as_deref()
                            .map(|s| !s.trim().is_empty())
                            .unwrap_or(false),
                        r.have_count > 0,
                        !r.dat_path.starts_with("built-in://"),
                        std::cmp::Reverse(r.id),
                    )
                })
                .ok_or_else(|| AppError::Internal("Empty system dedup group".to_string()))?;

            let keep_id = survivor.id;
            let canon = resolve_canonical_system(&survivor.name);
            let merged_folder = survivor
                .rom_folder
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    list.iter()
                        .find_map(|r| r.rom_folder.clone().filter(|s| !s.trim().is_empty()))
                });
            let merged_last_scanned = survivor
                .last_scanned
                .clone()
                .or_else(|| list.iter().find_map(|r| r.last_scanned.clone()));

            to_update.push(MergedSystemUpdate {
                id: keep_id,
                name: canon.display_name,
                catalog_id: canon.catalog_id.map(str::to_string),
                canonical_key,
                rom_folder: merged_folder,
                last_scanned: merged_last_scanned,
            });

            for r in &list {
                if r.id != keep_id {
                    to_delete.push(r.id);
                }
            }
        }

        let deleted = to_delete.len();
        let tx = self.conn.transaction()?;
        for id in to_delete {
            tx.execute("DELETE FROM games_fts WHERE system_id = ?1", params![id])?;
            tx.execute("DELETE FROM systems WHERE id = ?1", params![id])?;
        }
        for upd in to_update {
            tx.execute(
                "UPDATE systems
                 SET name = ?1, catalog_id = ?2, canonical_key = ?3, rom_folder = ?4, last_scanned = ?5
                 WHERE id = ?6",
                params![
                    upd.name,
                    upd.catalog_id,
                    upd.canonical_key,
                    upd.rom_folder,
                    upd.last_scanned,
                    upd.id
                ],
            )?;
        }
        tx.commit()?;
        Ok(deleted)
    }

    pub fn get_systems(&self) -> AppResult<Vec<SystemSummary>> {
        let one_g1r = self
            .get_settings()
            .map(|s| s.one_g1r_enabled)
            .unwrap_or(false);
        let join_cond = if one_g1r {
            "g.system_id = s.id AND g.is_1g1r = 1"
        } else {
            "g.system_id = s.id"
        };
        let sub_where = if one_g1r { "WHERE is_1g1r = 1" } else { "" };

        let sql = format!(
            "SELECT
                s.id,
                s.name,
                s.description,
                s.version,
                s.dat_path,
                s.rom_folder,
                s.last_scanned,
                s.catalog_id,
                s.dat_last_checked,
                s.media_slug,
                s.ra_console_id,
                COUNT(g.id) as total_games,
                COALESCE(SUM(CASE WHEN g.status = 'have' THEN 1 ELSE 0 END), 0) as have_count,
                COALESCE(SUM(CASE WHEN g.status = 'partial' THEN 1 ELSE 0 END), 0) as partial_count,
                COALESCE(SUM(CASE WHEN g.status = 'missing' THEN 1 ELSE 0 END), 0) as missing_count,
                COALESCE(SUM(CASE WHEN g.status = 'bad_hash' THEN 1 ELSE 0 END), 0) as bad_hash_count,
                (SELECT COUNT(*) FROM scanned_extras e WHERE e.system_id = s.id) as extra_count,
                COALESCE(SUM(g.total_size), 0) as total_size,
                COALESCE(SUM(g.matched_size), 0) as matched_size
             FROM systems s
             LEFT JOIN games g ON {join_cond}
             GROUP BY s.id
             ORDER BY s.name ASC"
        );

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_system_summary_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }

        let sub_sql = format!(
            "SELECT
                system_id,
                SUM(CASE WHEN region LIKE '%USA%' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%USA%' AND status = 'have' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%Europe%' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%Europe%' AND status = 'have' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%Japan%' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%Japan%' AND status = 'have' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%World%' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' THEN 1 ELSE 0 END),
                SUM(CASE WHEN region NOT LIKE '%USA%' AND region NOT LIKE '%Europe%' AND region NOT LIKE '%Japan%' AND region NOT LIKE '%World%' AND status = 'have' THEN 1 ELSE 0 END)
             FROM games
             {sub_where}
             GROUP BY system_id"
        );

        let mut sub_stmt = self.conn.prepare(&sub_sql)?;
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
        Ok(out)
    }

    pub fn get_system(&self, system_id: i64) -> AppResult<SystemSummary> {
        let one_g1r = self
            .get_settings()
            .map(|s| s.one_g1r_enabled)
            .unwrap_or(false);
        let join_cond = if one_g1r {
            "g.system_id = s.id AND g.is_1g1r = 1"
        } else {
            "g.system_id = s.id"
        };
        let sub_filter = if one_g1r { "AND is_1g1r = 1" } else { "" };

        let sql = format!(
            "SELECT
                s.id,
                s.name,
                s.description,
                s.version,
                s.dat_path,
                s.rom_folder,
                s.last_scanned,
                s.catalog_id,
                s.dat_last_checked,
                s.media_slug,
                s.ra_console_id,
                COUNT(g.id) as total_games,
                COALESCE(SUM(CASE WHEN g.status = 'have' THEN 1 ELSE 0 END), 0) as have_count,
                COALESCE(SUM(CASE WHEN g.status = 'partial' THEN 1 ELSE 0 END), 0) as partial_count,
                COALESCE(SUM(CASE WHEN g.status = 'missing' THEN 1 ELSE 0 END), 0) as missing_count,
                COALESCE(SUM(CASE WHEN g.status = 'bad_hash' THEN 1 ELSE 0 END), 0) as bad_hash_count,
                (SELECT COUNT(*) FROM scanned_extras e WHERE e.system_id = s.id) as extra_count,
                COALESCE(SUM(g.total_size), 0) as total_size,
                COALESCE(SUM(g.matched_size), 0) as matched_size
             FROM systems s
             LEFT JOIN games g ON {join_cond}
             WHERE s.id = ?1
             GROUP BY s.id"
        );

        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query_map(params![system_id], map_system_summary_row)?;
        let mut summary = match rows.next() {
            Some(r) => r?,
            None => return Err(AppError::NotFound(format!("System {} not found", system_id))),
        };

        let sub_sql = format!(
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
             FROM games
             WHERE system_id = ?1 {sub_filter}"
        );
        let mut sub_stmt = self.conn.prepare(&sub_sql)?;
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

        Ok(summary)
    }

    pub fn update_system_dat_etag(
        &self,
        system_id: i64,
        etag: Option<&str>,
        last_checked: &str,
    ) -> AppResult<()> {
        self.conn.execute(
            "UPDATE systems SET dat_etag = ?1, dat_last_checked = ?2 WHERE id = ?3",
            params![etag, last_checked, system_id],
        )?;
        Ok(())
    }

    pub fn get_system_dat_etag(&self, system_id: i64) -> Option<String> {
        self.conn
            .query_row(
                "SELECT dat_etag FROM systems WHERE id = ?1",
                params![system_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .ok()
            .flatten()
    }

    #[allow(clippy::type_complexity)]
    pub fn list_catalog_systems_for_dat_check(
        &self,
    ) -> AppResult<Vec<(i64, String, Option<String>, Option<String>, Option<String>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, catalog_id, dat_etag, dat_last_checked
             FROM systems
             ORDER BY name ASC",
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
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_linked_system_folders(&self) -> AppResult<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT rom_folder FROM systems WHERE rom_folder IS NOT NULL AND TRIM(rom_folder) != ''",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn find_system_id_by_name(&self, name: &str) -> Option<i64> {
        let canon = resolve_canonical_system(name);
        self.conn
            .query_row(
                "SELECT id FROM systems
                 WHERE canonical_key = ?1
                    OR (?2 IS NOT NULL AND catalog_id = ?2)
                    OR LOWER(name) = LOWER(?3)
                 LIMIT 1",
                params![canon.canonical_key, canon.catalog_id, canon.display_name],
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
        self.conn.execute(
            "DELETE FROM games_fts WHERE system_id = ?1",
            params![system_id],
        )?;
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
                "SELECT id, matched_file_path FROM roms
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
            let mut stmt = tx.prepare("UPDATE roms SET matched_file_path = ?1 WHERE id = ?2")?;
            for (id, updated) in rom_updates {
                stmt.execute(params![updated, id])?;
            }
        }

        let mut extra_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt =
                tx.prepare("SELECT id, file_path FROM scanned_extras WHERE system_id = ?1")?;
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

    pub fn relocate_portable_root(&mut self, old_root: &str, new_root: &str) -> AppResult<usize> {
        let old_norm = old_root.trim().trim_end_matches(['\\', '/']);
        let new_norm = new_root.trim().trim_end_matches(['\\', '/']);
        if old_norm.is_empty()
            || new_norm.is_empty()
            || old_norm.eq_ignore_ascii_case(new_norm)
        {
            return Ok(0);
        }

        let tx = self.conn.transaction()?;
        let mut updated = 0usize;

        for key in [
            "main_rom_folder",
            "inbox_folder",
            "seven_zip_path",
            "chdman_path",
            "dolphin_tool_path",
        ] {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT value FROM settings WHERE key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .ok();
            if let Some(val) = existing {
                if let Some(rewritten) = replace_path_prefix(&val, old_norm, new_norm) {
                    tx.execute(
                        "UPDATE settings SET value = ?1 WHERE key = ?2",
                        params![rewritten, key],
                    )?;
                    updated += 1;
                }
            }
        }

        let mut sys_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt =
                tx.prepare("SELECT id, rom_folder FROM systems WHERE rom_folder IS NOT NULL")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    sys_updates.push((id, rewritten));
                }
            }
        }
        if !sys_updates.is_empty() {
            let mut stmt = tx.prepare("UPDATE systems SET rom_folder = ?1 WHERE id = ?2")?;
            for (id, rewritten) in sys_updates {
                stmt.execute(params![rewritten, id])?;
                updated += 1;
            }
        }

        let mut rom_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, matched_file_path FROM roms WHERE matched_file_path IS NOT NULL",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    rom_updates.push((id, rewritten));
                }
            }
        }
        if !rom_updates.is_empty() {
            let mut stmt = tx.prepare("UPDATE roms SET matched_file_path = ?1 WHERE id = ?2")?;
            for (id, rewritten) in rom_updates {
                stmt.execute(params![rewritten, id])?;
                updated += 1;
            }
        }

        let mut extra_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare("SELECT id, file_path FROM scanned_extras")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    extra_updates.push((id, rewritten));
                }
            }
        }
        if !extra_updates.is_empty() {
            let mut stmt = tx.prepare("UPDATE scanned_extras SET file_path = ?1 WHERE id = ?2")?;
            for (id, rewritten) in extra_updates {
                stmt.execute(params![rewritten, id])?;
                updated += 1;
            }
        }

        let mut cache_updates: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = tx.prepare("SELECT file_path FROM scan_cache")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            for r in rows {
                let path = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    cache_updates.push((path, rewritten));
                }
            }
        }
        if !cache_updates.is_empty() {
            let mut stmt =
                tx.prepare("UPDATE OR REPLACE scan_cache SET file_path = ?1 WHERE file_path = ?2")?;
            for (old_path, rewritten) in cache_updates {
                stmt.execute(params![rewritten, old_path])?;
                updated += 1;
            }
        }

        let mut entry_updates: Vec<(i64, String, String)> = Vec::new();
        {
            let mut stmt =
                tx.prepare("SELECT id, source_path, target_path FROM file_op_entries")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in rows {
                let (id, src, dst) = r?;
                let new_src = replace_path_prefix(&src, old_norm, new_norm);
                let new_dst = replace_path_prefix(&dst, old_norm, new_norm);
                if new_src.is_some() || new_dst.is_some() {
                    entry_updates.push((id, new_src.unwrap_or(src), new_dst.unwrap_or(dst)));
                }
            }
        }
        if !entry_updates.is_empty() {
            let mut stmt = tx.prepare(
                "UPDATE file_op_entries SET source_path = ?1, target_path = ?2 WHERE id = ?3",
            )?;
            for (id, src, dst) in entry_updates {
                stmt.execute(params![src, dst, id])?;
                updated += 1;
            }
        }

        let mut emu_updates: Vec<(i64, String, Option<String>)> = Vec::new();
        {
            let mut stmt =
                tx.prepare("SELECT id, exe_path, core_path FROM emulator_profiles")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?;
            for r in rows {
                let (id, exe, core) = r?;
                let new_exe = replace_path_prefix(&exe, old_norm, new_norm);
                let new_core = core
                    .as_deref()
                    .and_then(|c| replace_path_prefix(c, old_norm, new_norm));
                if new_exe.is_some() || new_core.is_some() {
                    emu_updates.push((
                        id,
                        new_exe.unwrap_or(exe),
                        new_core.or(core),
                    ));
                }
            }
        }
        if !emu_updates.is_empty() {
            let mut stmt = tx.prepare(
                "UPDATE emulator_profiles SET exe_path = ?1, core_path = ?2 WHERE id = ?3",
            )?;
            for (id, exe, core) in emu_updates {
                stmt.execute(params![exe, core, id])?;
                updated += 1;
            }
        }

        let mut port_source_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, local_path FROM native_port_sources WHERE local_path IS NOT NULL",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    port_source_updates.push((id, rewritten));
                }
            }
        }
        if !port_source_updates.is_empty() {
            let mut stmt =
                tx.prepare("UPDATE native_port_sources SET local_path = ?1 WHERE id = ?2")?;
            for (id, rewritten) in port_source_updates {
                stmt.execute(params![rewritten, id])?;
                updated += 1;
            }
        }

        let mut port_launch_updates: Vec<(i64, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, local_launch_path FROM native_ports WHERE local_launch_path IS NOT NULL",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (id, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    port_launch_updates.push((id, rewritten));
                }
            }
        }
        if !port_launch_updates.is_empty() {
            let mut stmt =
                tx.prepare("UPDATE native_ports SET local_launch_path = ?1 WHERE id = ?2")?;
            for (id, rewritten) in port_launch_updates {
                stmt.execute(params![rewritten, id])?;
                updated += 1;
            }
        }

        let mut port_override_updates: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT port_key, custom_exe_path FROM native_port_launch_overrides",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (port_key, path) = r?;
                if let Some(rewritten) = replace_path_prefix(&path, old_norm, new_norm) {
                    port_override_updates.push((port_key, rewritten));
                }
            }
        }
        if !port_override_updates.is_empty() {
            let mut stmt = tx.prepare(
                "UPDATE native_port_launch_overrides SET custom_exe_path = ?1 WHERE port_key = ?2",
            )?;
            for (port_key, rewritten) in port_override_updates {
                stmt.execute(params![rewritten, port_key])?;
                updated += 1;
            }
        }

        tx.commit()?;
        Ok(updated)
    }

    pub fn reconcile_startup_library_state(
        &mut self,
        paths: &crate::portable::PortablePaths,
    ) -> AppResult<bool> {
        let settings = self.get_settings()?;
        if self.get_setting_value("library_mode").is_none()
            && !settings.main_rom_folder.trim().is_empty()
        {
            let inferred = if paths_equal_os(
                &settings.main_rom_folder,
                &paths.roms_dir.display().to_string(),
            ) {
                "managed"
            } else {
                "external"
            };
            self.set_setting_value("library_mode", inferred)?;
        }

        let mut relocated = 0usize;
        if paths.is_portable_mode() {
            let current_root = paths.portable_root().display().to_string();
            let last_root = self.get_setting_value("portable_root_last");
            if let Some(ref old_root) = last_root {
                if !old_root.trim().is_empty() && !paths_equal_os(old_root, &current_root) {
                    relocated = self.relocate_portable_root(old_root, &current_root)?;
                }
            } else {
                let refreshed = self.get_settings()?;
                if refreshed.library_mode == "managed"
                    && !refreshed.main_rom_folder.trim().is_empty()
                {
                    let main_p = Path::new(&refreshed.main_rom_folder);
                    let looks_like_roms = main_p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("ROMs"));
                    if !main_p.exists() && paths.roms_dir.exists() && looks_like_roms {
                        if let Some(old_parent) = main_p.parent() {
                            relocated = self.relocate_portable_root(
                                &old_parent.display().to_string(),
                                &current_root,
                            )?;
                        }
                    }
                }
            }
            self.set_setting_value("portable_root_last", &current_root)?;
        }

        Ok(relocated > 0)
    }
}

fn insert_games_and_roms_tx(
    tx: &rusqlite::Transaction<'_>,
    system_id: i64,
    parsed: &ParsedDat,
) -> AppResult<HashMap<String, i64>> {
    let mut game_id_by_name: HashMap<String, i64> = HashMap::new();
    let mut clone_links: Vec<(i64, String)> = Vec::new();

    {
        let mut ins_game = tx.prepare(
            "INSERT INTO games (
                system_id, name, description, clone_of, rom_of, category,
                region, languages, revision_score, disc_number, classification,
                is_1g1r, status, total_size, matched_size, rom_count, matched_rom_count
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, 'missing', ?12, 0, ?13, 0)",
        )?;
        let mut ins_rom = tx.prepare(
            "INSERT INTO roms (
                game_id, system_id, rom_name, size, crc, md5, sha1, serial, status
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'missing')",
        )?;

        for game in &parsed.games {
            let first_rom_name = game.roms.first().map(|r| r.rom_name.as_str()).unwrap_or("");
            let classification = classify_rom(&game.name, first_rom_name);
            let total_size: i64 = game.roms.iter().filter_map(|r| r.size).sum();
            let rom_count = game.roms.len() as i64;

            ins_game.execute(params![
                system_id,
                game.name,
                game.description,
                game.clone_of,
                game.rom_of,
                game.category,
                game.region,
                game.languages,
                game.revision_score,
                game.disc_number,
                classification,
                total_size,
                rom_count,
            ])?;
            let game_id = tx.last_insert_rowid();
            game_id_by_name.insert(game.name.to_lowercase(), game_id);
            if let Some(ref clone_of) = game.clone_of {
                if !clone_of.trim().is_empty() {
                    clone_links.push((game_id, clone_of.to_lowercase()));
                }
            }

            for rom in &game.roms {
                ins_rom.execute(params![
                    game_id,
                    system_id,
                    rom.rom_name,
                    rom.size,
                    rom.crc,
                    rom.md5,
                    rom.sha1,
                    rom.serial,
                ])?;
            }
        }
    }

    if !clone_links.is_empty() {
        let mut upd_parent = tx.prepare("UPDATE games SET parent_game_id = ?1 WHERE id = ?2")?;
        for (game_id, parent_name_lower) in clone_links {
            if let Some(&parent_id) = game_id_by_name.get(&parent_name_lower) {
                if parent_id != game_id {
                    upd_parent.execute(params![parent_id, game_id])?;
                }
            }
        }
    }

    Ok(game_id_by_name)
}

fn map_system_summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SystemSummary> {
    Ok(SystemSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        version: row.get(3)?,
        dat_path: row.get(4)?,
        rom_folder: row.get(5)?,
        last_scanned: row.get(6)?,
        catalog_id: row.get(7)?,
        dat_last_checked: row.get(8)?,
        media_slug: row.get(9)?,
        ra_console_id: row.get(10)?,
        total_roms: row.get(11)?,
        have_count: row.get(12)?,
        partial_count: row.get(13)?,
        missing_count: row.get(14)?,
        bad_hash_count: row.get(15)?,
        extra_count: row.get(16)?,
        total_size: row.get(17)?,
        matched_size: row.get(18)?,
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

fn paths_equal_os(a: &str, b: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        let na = a
            .trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        let nb = b
            .trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        na == nb
    }
    #[cfg(not(target_os = "windows"))]
    {
        a.trim().trim_end_matches('/') == b.trim().trim_end_matches('/')
    }
}

fn replace_path_prefix(full_path: &str, old_prefix: &str, new_prefix: &str) -> Option<String> {
    let old_norm = old_prefix.trim_end_matches(['\\', '/']);
    let new_norm = new_prefix.trim_end_matches(['\\', '/']);
    if old_norm.is_empty()
        || full_path.len() < old_norm.len()
        || !full_path.is_char_boundary(old_norm.len())
    {
        return None;
    }
    let (head, tail) = full_path.split_at(old_norm.len());
    #[cfg(target_os = "windows")]
    let matches = head.eq_ignore_ascii_case(old_norm);
    #[cfg(not(target_os = "windows"))]
    let matches = head == old_norm;
    if !matches {
        return None;
    }
    if tail.is_empty()
        || tail.starts_with('\\')
        || tail.starts_with('/')
        || tail.starts_with(" :: ")
    {
        Some(format!("{}{}", new_norm, tail))
    } else {
        None
    }
}
