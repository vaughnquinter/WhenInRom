use crate::db::Database;
use crate::error::AppResult;
use crate::models::{ActivityEntry, AppSettings};
use rusqlite::params;
use std::collections::HashMap;

impl Database {
    pub fn get_settings(&self) -> AppResult<AppSettings> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = HashMap::new();
        for r in rows {
            let (k, v) = r?;
            map.insert(k, v);
        }

        let get_val = |k: &str| -> String { map.get(k).cloned().unwrap_or_default() };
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
            one_g1r_filter_imports: get_val("one_g1r_filter_imports") == "true",
        })
    }

    pub fn save_settings(&mut self, settings: &AppSettings) -> AppResult<()> {
        let hide_str = if settings.hide_empty_consoles {
            "true"
        } else {
            "false"
        };
        let one_g1r_str = if settings.one_g1r_enabled {
            "true"
        } else {
            "false"
        };
        let one_g1r_filter_str = if settings.one_g1r_filter_imports {
            "true"
        } else {
            "false"
        };
        let pairs = [
            ("seven_zip_path", settings.seven_zip_path.as_str()),
            ("chdman_path", settings.chdman_path.as_str()),
            ("ra_username", settings.ra_username.as_str()),
            ("ra_api_key", settings.ra_api_key.as_str()),
            ("main_rom_folder", settings.main_rom_folder.as_str()),
            ("hide_empty_consoles", hide_str),
            ("one_g1r_enabled", one_g1r_str),
            ("one_g1r_region_order", settings.one_g1r_region_order.as_str()),
            ("one_g1r_filter_imports", one_g1r_filter_str),
        ];

        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (k, v) in pairs {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn log_activity(
        &self,
        timestamp: &str,
        kind: &str,
        summary: &str,
        details: &str,
    ) -> AppResult<()> {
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

    pub fn get_activity_log(&self, limit: i64) -> AppResult<Vec<ActivityEntry>> {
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

    pub fn clear_activity_log(&self) -> AppResult<()> {
        self.conn.execute("DELETE FROM activity_log", [])?;
        Ok(())
    }
}
