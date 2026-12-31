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
        let main_rom_folder = get_val("main_rom_folder");
        let raw_library_mode = get_val("library_mode");
        let library_mode = match raw_library_mode.trim() {
            "managed" => "managed".to_string(),
            "external" => "external".to_string(),
            _ => {
                if main_rom_folder.trim().is_empty() {
                    "managed".to_string()
                } else {
                    "external".to_string()
                }
            }
        };
        let region_order = get_val("one_g1r_region_order");
        let inbox_mode = get_val("inbox_mode");
        let theme = get_val("theme");
        let density = get_val("density");
        let dat_update_frequency = get_val("dat_update_frequency");
        Ok(AppSettings {
            seven_zip_path: get_val("seven_zip_path"),
            chdman_path: get_val("chdman_path"),
            dolphin_tool_path: get_val("dolphin_tool_path"),
            ra_username: get_val("ra_username"),
            ra_api_key: get_val("ra_api_key"),
            screenscraper_username: get_val("screenscraper_username"),
            screenscraper_password: get_val("screenscraper_password"),
            screenscraper_dev_id: get_val("screenscraper_dev_id"),
            screenscraper_dev_password: get_val("screenscraper_dev_password"),
            igdb_client_id: get_val("igdb_client_id"),
            igdb_client_secret: get_val("igdb_client_secret"),
            main_rom_folder,
            library_mode,
            hide_empty_consoles: get_val("hide_empty_consoles") == "true",
            one_g1r_enabled: get_val("one_g1r_enabled") == "true",
            one_g1r_region_order: if region_order.trim().is_empty() {
                "USA,World,Europe,Japan,Other".to_string()
            } else {
                region_order
            },
            one_g1r_filter_imports: get_val("one_g1r_filter_imports") == "true",
            inbox_folder: get_val("inbox_folder"),
            inbox_mode: if inbox_mode.trim().is_empty() {
                "off".to_string()
            } else {
                inbox_mode
            },
            theme: if theme.trim().is_empty() {
                "dark".to_string()
            } else {
                theme
            },
            density: if density.trim().is_empty() {
                "comfortable".to_string()
            } else {
                density
            },
            dat_update_frequency: if dat_update_frequency.trim().is_empty() {
                "manual".to_string()
            } else {
                dat_update_frequency
            },
            auto_fetch_boxart: get_val("auto_fetch_boxart") == "true",
            auto_check_app_updates: get_val("auto_check_app_updates") == "true",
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
        let auto_fetch_boxart_str = if settings.auto_fetch_boxart {
            "true"
        } else {
            "false"
        };
        let auto_check_app_updates_str = if settings.auto_check_app_updates {
            "true"
        } else {
            "false"
        };
        let library_mode_str = if settings.library_mode == "external" {
            "external"
        } else {
            "managed"
        };
        let pairs = [
            ("seven_zip_path", settings.seven_zip_path.as_str()),
            ("chdman_path", settings.chdman_path.as_str()),
            ("dolphin_tool_path", settings.dolphin_tool_path.as_str()),
            ("ra_username", settings.ra_username.as_str()),
            ("ra_api_key", settings.ra_api_key.as_str()),
            ("screenscraper_username", settings.screenscraper_username.as_str()),
            ("screenscraper_password", settings.screenscraper_password.as_str()),
            ("screenscraper_dev_id", settings.screenscraper_dev_id.as_str()),
            ("screenscraper_dev_password", settings.screenscraper_dev_password.as_str()),
            ("igdb_client_id", settings.igdb_client_id.as_str()),
            ("igdb_client_secret", settings.igdb_client_secret.as_str()),
            ("main_rom_folder", settings.main_rom_folder.as_str()),
            ("library_mode", library_mode_str),
            ("hide_empty_consoles", hide_str),
            ("one_g1r_enabled", one_g1r_str),
            ("one_g1r_region_order", settings.one_g1r_region_order.as_str()),
            ("one_g1r_filter_imports", one_g1r_filter_str),
            ("inbox_folder", settings.inbox_folder.as_str()),
            ("inbox_mode", settings.inbox_mode.as_str()),
            ("theme", settings.theme.as_str()),
            ("density", settings.density.as_str()),
            ("dat_update_frequency", settings.dat_update_frequency.as_str()),
            ("auto_fetch_boxart", auto_fetch_boxart_str),
            ("auto_check_app_updates", auto_check_app_updates_str),
        ];

        let prev_region_order: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'one_g1r_region_order'",
                [],
                |row| row.get(0),
            )
            .ok();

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
        if prev_region_order.as_deref() != Some(settings.one_g1r_region_order.as_str()) {
            self.recompute_1g1r(None)?;
        }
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

    pub fn get_setting_value(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_setting_value(&self, key: &str, value: &str) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
