use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::portable::now_epoch_string;
use crate::services::metadata::{GameMetadataView, MetadataGameInput, ScrapedMetadata};
use rusqlite::params;

impl Database {
    pub fn get_game_metadata(&self, game_id: i64) -> AppResult<Option<GameMetadataView>> {
        let mut stmt = self.conn.prepare(
            "SELECT game_id, release_year, genre, developer, publisher, overview, players, rating,
                    provider, provider_game_id, screenshots_json, fetched_at
             FROM game_metadata
             WHERE game_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![game_id], |r| {
            let shots_raw: String = r.get(10)?;
            let screenshots: Vec<String> = serde_json::from_str(&shots_raw).unwrap_or_default();
            Ok(GameMetadataView {
                game_id: r.get(0)?,
                release_year: r.get(1)?,
                genre: r.get(2)?,
                developer: r.get(3)?,
                publisher: r.get(4)?,
                overview: r.get(5)?,
                players: r.get(6)?,
                rating: r.get(7)?,
                provider: r.get(8)?,
                provider_game_id: r.get(9)?,
                screenshots,
                fetched_at: r.get(11)?,
            })
        })?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn upsert_game_metadata(
        &self,
        game_id: i64,
        meta: &ScrapedMetadata,
        screenshot_rel_paths: &[String],
    ) -> AppResult<()> {
        let shots_json =
            serde_json::to_string(screenshot_rel_paths).unwrap_or_else(|_| "[]".to_string());
        let now = now_epoch_string();
        self.conn.execute(
            "INSERT INTO game_metadata (
                game_id, release_year, genre, developer, publisher, overview, players, rating,
                provider, provider_game_id, screenshots_json, fetched_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(game_id) DO UPDATE SET
                release_year = COALESCE(excluded.release_year, game_metadata.release_year),
                genre = COALESCE(excluded.genre, game_metadata.genre),
                developer = COALESCE(excluded.developer, game_metadata.developer),
                publisher = COALESCE(excluded.publisher, game_metadata.publisher),
                overview = COALESCE(excluded.overview, game_metadata.overview),
                players = COALESCE(excluded.players, game_metadata.players),
                rating = COALESCE(excluded.rating, game_metadata.rating),
                provider = excluded.provider,
                provider_game_id = COALESCE(excluded.provider_game_id, game_metadata.provider_game_id),
                screenshots_json = CASE
                    WHEN excluded.screenshots_json != '[]' THEN excluded.screenshots_json
                    ELSE game_metadata.screenshots_json
                END,
                fetched_at = excluded.fetched_at",
            params![
                game_id,
                meta.release_year,
                meta.genre,
                meta.developer,
                meta.publisher,
                meta.overview,
                meta.players,
                meta.rating,
                meta.provider,
                meta.provider_game_id,
                shots_json,
                now,
            ],
        )?;
        Ok(())
    }

    pub fn get_game_for_metadata_scrape(&self, game_id: i64) -> AppResult<MetadataGameInput> {
        self.conn
            .query_row(
                "SELECT g.id, g.system_id, s.catalog_id, s.media_slug, g.name,
                        (SELECT r.rom_name FROM roms r WHERE r.game_id = g.id LIMIT 1),
                        (SELECT COALESCE(r.matched_crc, r.crc) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                        (SELECT COALESCE(r.matched_md5, r.md5) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                        (SELECT COALESCE(r.matched_sha1, r.sha1) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                        (SELECT COALESCE(r.matched_file_size, r.size) FROM roms r WHERE r.game_id = g.id LIMIT 1)
                 FROM games g
                 JOIN systems s ON s.id = g.system_id
                 WHERE g.id = ?1",
                params![game_id],
                |r| {
                    Ok(MetadataGameInput {
                        game_id: r.get(0)?,
                        system_id: r.get(1)?,
                        catalog_id: r.get(2)?,
                        media_slug: r.get(3)?,
                        name: r.get(4)?,
                        primary_rom_name: r.get(5)?,
                        primary_crc: r.get(6)?,
                        primary_md5: r.get(7)?,
                        primary_sha1: r.get(8)?,
                        primary_size: r.get(9)?,
                    })
                },
            )
            .map_err(|_| AppError::NotFound(format!("Game {game_id} not found")))
    }

    pub fn list_games_for_metadata_scrape(
        &self,
        system_id: i64,
        owned_only: bool,
        overwrite: bool,
    ) -> AppResult<Vec<MetadataGameInput>> {
        let mut sql = String::from(
            "SELECT g.id, g.system_id, s.catalog_id, s.media_slug, g.name,
                    (SELECT r.rom_name FROM roms r WHERE r.game_id = g.id LIMIT 1),
                    (SELECT COALESCE(r.matched_crc, r.crc) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                    (SELECT COALESCE(r.matched_md5, r.md5) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                    (SELECT COALESCE(r.matched_sha1, r.sha1) FROM roms r WHERE r.game_id = g.id LIMIT 1),
                    (SELECT COALESCE(r.matched_file_size, r.size) FROM roms r WHERE r.game_id = g.id LIMIT 1)
             FROM games g
             JOIN systems s ON s.id = g.system_id
             LEFT JOIN game_metadata m ON m.game_id = g.id
             WHERE g.system_id = ?1",
        );
        if owned_only {
            sql.push_str(" AND g.status IN ('have', 'partial')");
        }
        if !overwrite {
            sql.push_str(" AND m.game_id IS NULL");
        }
        sql.push_str(" ORDER BY g.name ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![system_id], |r| {
            Ok(MetadataGameInput {
                game_id: r.get(0)?,
                system_id: r.get(1)?,
                catalog_id: r.get(2)?,
                media_slug: r.get(3)?,
                name: r.get(4)?,
                primary_rom_name: r.get(5)?,
                primary_crc: r.get(6)?,
                primary_md5: r.get(7)?,
                primary_sha1: r.get(8)?,
                primary_size: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
