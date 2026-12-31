use crate::db::roms::{append_region_filter, build_fts_query, map_game_entry_row, GAME_ENTRY_SELECT_COLS};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::models::GamePageResult;
use crate::portable::now_epoch_string;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionView {
    pub id: i64,
    pub name: String,
    pub kind: String, // "custom" | "smart"
    pub query_json: Option<String>,
    pub game_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartFilterQuery {
    pub system_id: Option<i64>,
    pub status: Option<String>,
    pub region: Option<String>,
    pub classification: Option<String>,
    pub ra_filter: Option<String>,
    pub port_filter: Option<String>,
    pub favorite_only: Option<bool>,
    pub play_status: Option<String>,
    pub genre: Option<String>,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryCountsView {
    pub favorites: i64,
    pub play_next: i64,
    pub playing: i64,
    pub completed: i64,
    pub recently_played: i64,
}

fn build_smart_where(
    q: &SmartFilterQuery,
    extra_search: Option<&str>,
    where_sql: &mut String,
    param_vals: &mut Vec<rusqlite::types::Value>,
    idx: &mut usize,
) {
    if let Some(sid) = q.system_id {
        where_sql.push_str(&format!(" AND g.system_id = ?{}", *idx));
        param_vals.push(sid.into());
        *idx += 1;
    }
    if let Some(ref st) = q.status {
        if !st.is_empty() && st != "all" {
            where_sql.push_str(&format!(" AND g.status = ?{}", *idx));
            param_vals.push(st.clone().into());
            *idx += 1;
        }
    }
    if let Some(ref cls) = q.classification {
        if !cls.is_empty() && cls != "all" {
            where_sql.push_str(&format!(" AND g.classification = ?{}", *idx));
            param_vals.push(cls.clone().into());
            *idx += 1;
        }
    }
    if let Some(ref reg) = q.region {
        append_region_filter(where_sql, param_vals, idx, reg, "g.region");
    }
    if let Some(ref ra) = q.ra_filter {
        match ra.as_str() {
            "supported" => where_sql.push_str(" AND g.ra_status = 'supported'"),
            "wrong_revision" => where_sql.push_str(" AND g.ra_status = 'wrong_revision'"),
            "any" => where_sql.push_str(" AND g.ra_game_id IS NOT NULL"),
            _ => {}
        }
    }
    if let Some(ref port) = q.port_filter {
        match port.as_str() {
            "any" => where_sql.push_str(
                " AND EXISTS (SELECT 1 FROM game_native_ports gnp WHERE gnp.game_id = g.id)",
            ),
            "installed_ready" | "rom_verified_ready" | "wrong_revision" | "rom_missing" => {
                where_sql.push_str(&format!(
                    " AND EXISTS (SELECT 1 FROM game_native_ports gnp WHERE gnp.game_id = g.id AND gnp.status = ?{})",
                    *idx
                ));
                param_vals.push(port.clone().into());
                *idx += 1;
            }
            _ => {}
        }
    }
    if q.favorite_only == Some(true) {
        where_sql.push_str(" AND g.is_favorite = 1");
    }
    if let Some(ref ps) = q.play_status {
        if !ps.is_empty() && ps != "all" {
            where_sql.push_str(&format!(" AND g.play_status = ?{}", *idx));
            param_vals.push(ps.clone().into());
            *idx += 1;
        }
    }
    if let Some(ref genre) = q.genre {
        let trimmed = genre.trim();
        if !trimmed.is_empty() {
            where_sql.push_str(&format!(" AND COALESCE(m.genre, '') LIKE ?{}", *idx));
            param_vals.push(format!("%{trimmed}%").into());
            *idx += 1;
        }
    }
    for term in [q.search.as_deref(), extra_search].into_iter().flatten() {
        let trimmed = term.trim();
        if !trimmed.is_empty() {
            if let Some(fts_query) = build_fts_query(trimmed) {
                where_sql.push_str(&format!(
                    " AND g.id IN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?{})",
                    *idx
                ));
                param_vals.push(fts_query.into());
                *idx += 1;
            } else {
                where_sql.push_str(&format!(" AND g.name LIKE ?{}", *idx));
                param_vals.push(format!("%{trimmed}%").into());
                *idx += 1;
            }
        }
    }
}

impl Database {
    pub fn get_library_counts(&self) -> AppResult<LibraryCountsView> {
        let row = self.conn.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN is_favorite = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN play_status = 'play_next' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN play_status = 'playing' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN play_status = 'completed' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN last_played_at IS NOT NULL THEN 1 ELSE 0 END), 0)
             FROM games",
            [],
            |r| {
                Ok(LibraryCountsView {
                    favorites: r.get(0)?,
                    play_next: r.get(1)?,
                    playing: r.get(2)?,
                    completed: r.get(3)?,
                    recently_played: r.get(4)?,
                })
            },
        )?;
        Ok(row)
    }

    pub fn list_collections(&self) -> AppResult<Vec<CollectionView>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name, c.kind, c.query_json, c.created_at,
                    (SELECT COUNT(*) FROM collection_games cg WHERE cg.collection_id = c.id)
             FROM collections c
             ORDER BY c.kind ASC, c.name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CollectionView {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                query_json: r.get(3)?,
                game_count: r.get(5)?,
                created_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            let mut item = r?;
            if item.kind == "smart" {
                if let Some(ref raw_q) = item.query_json {
                    if let Ok(parsed) = serde_json::from_str::<SmartFilterQuery>(raw_q) {
                        item.game_count = self.count_smart_collection(&parsed).unwrap_or(0);
                    }
                }
            }
            out.push(item);
        }
        Ok(out)
    }

    fn count_smart_collection(&self, query: &SmartFilterQuery) -> AppResult<i64> {
        let mut where_sql = String::from(" WHERE 1=1");
        let mut param_vals: Vec<rusqlite::types::Value> = Vec::new();
        let mut idx = 1;
        build_smart_where(query, None, &mut where_sql, &mut param_vals, &mut idx);
        let sql = format!(
            "SELECT COUNT(*) FROM games g LEFT JOIN game_metadata m ON m.game_id = g.id{}",
            where_sql
        );
        let count: i64 = self.conn.query_row(
            &sql,
            rusqlite::params_from_iter(param_vals),
            |r| r.get(0),
        )?;
        Ok(count)
    }

    pub fn create_collection(
        &self,
        name: &str,
        kind: &str,
        query_json: Option<&str>,
    ) -> AppResult<CollectionView> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Collection name cannot be empty.".to_string(),
            ));
        }
        let norm_kind = if kind == "smart" { "smart" } else { "custom" };
        let now = now_epoch_string();
        self.conn.execute(
            "INSERT INTO collections (name, kind, query_json, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, norm_kind, query_json, now],
        )?;
        let id = self.conn.last_insert_rowid();
        let game_count = if norm_kind == "smart" {
            query_json
                .and_then(|q| serde_json::from_str::<SmartFilterQuery>(q).ok())
                .and_then(|q| self.count_smart_collection(&q).ok())
                .unwrap_or(0)
        } else {
            0
        };
        Ok(CollectionView {
            id,
            name: trimmed.to_string(),
            kind: norm_kind.to_string(),
            query_json: query_json.map(str::to_string),
            game_count,
            created_at: now,
        })
    }

    pub fn rename_collection(&self, collection_id: i64, name: &str) -> AppResult<()> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Collection name cannot be empty.".to_string(),
            ));
        }
        self.conn.execute(
            "UPDATE collections SET name = ?1 WHERE id = ?2",
            params![trimmed, collection_id],
        )?;
        Ok(())
    }

    pub fn delete_collection(&self, collection_id: i64) -> AppResult<()> {
        self.conn.execute(
            "DELETE FROM collections WHERE id = ?1",
            params![collection_id],
        )?;
        Ok(())
    }

    pub fn set_game_favorite(&self, game_id: i64, is_favorite: bool) -> AppResult<bool> {
        let val: i64 = if is_favorite { 1 } else { 0 };
        self.conn.execute(
            "UPDATE games SET is_favorite = ?1 WHERE id = ?2",
            params![val, game_id],
        )?;
        Ok(is_favorite)
    }

    pub fn set_game_play_status(
        &self,
        game_id: i64,
        play_status: Option<&str>,
    ) -> AppResult<Option<String>> {
        let clean = match play_status.map(str::trim).filter(|s| !s.is_empty() && *s != "none") {
            None => None,
            Some(s @ ("playing" | "play_next" | "completed" | "backlog")) => Some(s.to_string()),
            Some(other) => {
                return Err(AppError::InvalidInput(format!(
                    "Invalid play status: {other}"
                )));
            }
        };
        self.conn.execute(
            "UPDATE games SET play_status = ?1 WHERE id = ?2",
            params![clean, game_id],
        )?;
        Ok(clean)
    }

    pub fn add_games_to_collection(
        &mut self,
        collection_id: i64,
        game_ids: &[i64],
    ) -> AppResult<usize> {
        if game_ids.is_empty() {
            return Ok(0);
        }
        let now = now_epoch_string();
        let tx = self.conn.transaction()?;
        let mut added = 0usize;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id, added_at)
                 VALUES (?1, ?2, ?3)",
            )?;
            for gid in game_ids {
                added += stmt.execute(params![collection_id, gid, now])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    pub fn remove_games_from_collection(
        &mut self,
        collection_id: i64,
        game_ids: &[i64],
    ) -> AppResult<usize> {
        if game_ids.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let mut removed = 0usize;
        {
            let mut stmt = tx.prepare(
                "DELETE FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
            )?;
            for gid in game_ids {
                removed += stmt.execute(params![collection_id, gid])?;
            }
        }
        tx.commit()?;
        Ok(removed)
    }

    pub fn get_game_collection_ids(&self, game_id: i64) -> AppResult<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT collection_id FROM collection_games WHERE game_id = ?1 ORDER BY collection_id ASC",
        )?;
        let rows = stmt.query_map(params![game_id], |r| r.get::<_, i64>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_collection_games(
        &self,
        built_in: Option<&str>,
        collection_id: Option<i64>,
        search: Option<&str>,
        sort_by: Option<&str>,
        sort_dir: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> AppResult<GamePageResult> {
        let mut join_sql = String::new();
        let mut where_sql = String::from(" WHERE 1=1");
        let mut param_vals: Vec<rusqlite::types::Value> = Vec::new();
        let mut idx = 1;
        let mut default_sort: (&str, &str) = ("name", "asc");

        if let Some(key) = built_in {
            match key {
                "favorites" => where_sql.push_str(" AND g.is_favorite = 1"),
                "play_next" => where_sql.push_str(" AND g.play_status = 'play_next'"),
                "playing" => where_sql.push_str(" AND g.play_status = 'playing'"),
                "completed" => where_sql.push_str(" AND g.play_status = 'completed'"),
                "recently_played" => {
                    where_sql.push_str(" AND g.last_played_at IS NOT NULL");
                    default_sort = ("last_played", "desc");
                }
                other => {
                    return Err(AppError::InvalidInput(format!(
                        "Unknown built-in collection: {other}"
                    )));
                }
            }
            if let Some(term) = search.map(str::trim).filter(|s| !s.is_empty()) {
                if let Some(fts_query) = build_fts_query(term) {
                    where_sql.push_str(&format!(
                        " AND g.id IN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?{})",
                        idx
                    ));
                    param_vals.push(fts_query.into());
                    idx += 1;
                } else {
                    where_sql.push_str(&format!(" AND g.name LIKE ?{}", idx));
                    param_vals.push(format!("%{term}%").into());
                    idx += 1;
                }
            }
        } else if let Some(cid) = collection_id {
            let (kind, query_json): (String, Option<String>) = self
                .conn
                .query_row(
                    "SELECT kind, query_json FROM collections WHERE id = ?1",
                    params![cid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| AppError::NotFound(format!("Collection {cid} not found")))?;

            if kind == "smart" {
                let parsed = query_json
                    .as_deref()
                    .and_then(|q| serde_json::from_str::<SmartFilterQuery>(q).ok())
                    .unwrap_or_default();
                if let Some(ref sb) = parsed.sort_by {
                    default_sort.0 = match sb.as_str() {
                        "region" => "region",
                        "status" => "status",
                        "size" => "size",
                        "play_time" => "play_time",
                        "last_played" => "last_played",
                        "rating" => "rating",
                        "year" => "year",
                        _ => "name",
                    };
                }
                if let Some(ref sd) = parsed.sort_dir {
                    default_sort.1 = if sd.eq_ignore_ascii_case("desc") {
                        "desc"
                    } else {
                        "asc"
                    };
                }
                build_smart_where(&parsed, search, &mut where_sql, &mut param_vals, &mut idx);
            } else {
                join_sql.push_str(" JOIN collection_games cg ON cg.game_id = g.id");
                where_sql.push_str(&format!(" AND cg.collection_id = ?{}", idx));
                param_vals.push(cid.into());
                idx += 1;
                if let Some(term) = search.map(str::trim).filter(|s| !s.is_empty()) {
                    if let Some(fts_query) = build_fts_query(term) {
                        where_sql.push_str(&format!(
                            " AND g.id IN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?{})",
                            idx
                        ));
                        param_vals.push(fts_query.into());
                        idx += 1;
                    } else {
                        where_sql.push_str(&format!(" AND g.name LIKE ?{}", idx));
                        param_vals.push(format!("%{term}%").into());
                        idx += 1;
                    }
                }
            }
        } else {
            return Err(AppError::InvalidInput(
                "Specify either a built-in collection or collection ID.".to_string(),
            ));
        }

        let count_sql = format!(
            "SELECT COUNT(*) FROM games g JOIN systems s ON s.id = g.system_id LEFT JOIN game_metadata m ON m.game_id = g.id{}{}",
            join_sql, where_sql
        );
        let total_count: i64 = self.conn.query_row(
            &count_sql,
            rusqlite::params_from_iter(param_vals.clone()),
            |r| r.get(0),
        )?;

        let eff_sort = sort_by.unwrap_or(default_sort.0);
        let eff_dir = sort_dir.unwrap_or(default_sort.1);
        let dir_sql = if eff_dir.eq_ignore_ascii_case("desc") {
            "DESC"
        } else {
            "ASC"
        };
        let order_col = match eff_sort {
            "region" => "g.region",
            "status" => "g.status",
            "size" => "g.total_size",
            "play_time" => "g.play_time_secs",
            "last_played" => "COALESCE(g.last_played_at, '')",
            "rating" => "COALESCE(m.rating, 0)",
            "year" => "COALESCE(m.release_year, 0)",
            "system" => "s.name",
            _ => "g.name",
        };

        let page_limit = limit.clamp(1, 1000);
        let page_offset = offset.max(0);
        let data_sql = format!(
            "SELECT {}
             FROM games g
             JOIN systems s ON s.id = g.system_id
             LEFT JOIN game_metadata m ON m.game_id = g.id
             {}{}
             ORDER BY {} {}, g.name ASC
             LIMIT ?{} OFFSET ?{}",
            GAME_ENTRY_SELECT_COLS,
            join_sql,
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
}
