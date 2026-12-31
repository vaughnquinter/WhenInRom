use crate::db::Database;
use crate::error::AppResult;
use crate::portable::PortablePaths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

pub struct LoggingGuard(#[allow(dead_code)] pub WorkerGuard);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub portable_mode: bool,
    pub schema_version: i64,
    pub system_count: i64,
    pub game_count: i64,
    pub rom_count: i64,
    pub data_dir: String,
    pub log_file_path: Option<String>,
    pub recent_logs: String,
    pub formatted_text: String,
}

pub fn init_logging(logs_dir: &Path) -> Option<LoggingGuard> {
    if fs::create_dir_all(logs_dir).is_err() {
        return None;
    }
    prune_old_logs(logs_dir, 7);

    let file_appender = tracing_appender::rolling::daily(logs_dir, "wheninrom.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,wheninrom_lib=debug"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true)
        .try_init();

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "WhenInRom logging initialized"
    );

    Some(LoggingGuard(guard))
}

fn prune_old_logs(logs_dir: &Path, keep: usize) {
    let Ok(read_dir) = fs::read_dir(logs_dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = read_dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_str()?;
            if !name.starts_with("wheninrom.log") {
                return None;
            }
            let mtime = e.metadata().ok()?.modified().ok()?;
            Some((mtime, p))
        })
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, old_path) in files.into_iter().skip(keep) {
        let _ = fs::remove_file(old_path);
    }
}

pub fn newest_log_file(logs_dir: &Path) -> Option<PathBuf> {
    let read_dir = fs::read_dir(logs_dir).ok()?;
    read_dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_str()?;
            if !name.starts_with("wheninrom.log") {
                return None;
            }
            let mtime = e.metadata().ok()?.modified().ok()?;
            Some((mtime, p))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, p)| p)
}

fn read_tail_lines(path: &Path, max_lines: usize) -> String {
    let Ok(content) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

pub fn build_diagnostics_report(
    paths: &PortablePaths,
    db: &Database,
) -> AppResult<DiagnosticsReport> {
    let schema_version: i64 = db
        .conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap_or(0);
    let system_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM systems", [], |r| r.get(0))
        .unwrap_or(0);
    let game_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap_or(0);
    let rom_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM roms", [], |r| r.get(0))
        .unwrap_or(0);

    let settings = db.get_settings()?;
    let ra_key_state = if settings.ra_api_key.trim().is_empty() {
        "not configured"
    } else {
        "configured"
    };
    let ra_user_state = if settings.ra_username.trim().is_empty() {
        "not configured"
    } else {
        "configured"
    };
    let ss_state = if settings.screenscraper_username.trim().is_empty()
        || settings.screenscraper_password.trim().is_empty()
    {
        "not configured"
    } else {
        "configured"
    };
    let igdb_state = if settings.igdb_client_id.trim().is_empty()
        || settings.igdb_client_secret.trim().is_empty()
    {
        "not configured"
    } else {
        "configured"
    };

    let log_file = newest_log_file(&paths.logs_dir);
    let recent_logs = log_file
        .as_deref()
        .map(|p| read_tail_lines(p, 200))
        .unwrap_or_default();
    let log_file_path = log_file.map(|p| p.display().to_string());
    let app_version = env!("CARGO_PKG_VERSION").to_string();
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let portable_mode = paths.is_portable_mode();
    let data_dir = paths.data_dir.display().to_string();

    let formatted_text = format!(
        "WhenInRom Diagnostics Report\n\
         Version: {app_version}\n\
         OS: {os} ({arch})\n\
         Mode: {}\n\
         Library Mode: {}\n\
         Schema Version: {schema_version}\n\
         Systems: {system_count} | Games: {game_count} | ROMs: {rom_count}\n\
         1G1R: {} | DAT Updates: {} | Auto Boxart: {}\n\
         RetroAchievements: user={ra_user_state}, api_key={ra_key_state}\n\
         Metadata: screenscraper={ss_state}, igdb={igdb_state}\n\
         Data Dir: {data_dir}\n\
         Log File: {}\n\
         --- Recent Logs ---\n\
         {}",
        if portable_mode {
            "Portable"
        } else {
            "Installed"
        },
        settings.library_mode,
        settings.one_g1r_enabled,
        settings.dat_update_frequency,
        settings.auto_fetch_boxart,
        log_file_path.as_deref().unwrap_or("(none)"),
        if recent_logs.is_empty() {
            "(empty)"
        } else {
            &recent_logs
        }
    );

    Ok(DiagnosticsReport {
        app_version,
        os,
        arch,
        portable_mode,
        schema_version,
        system_count,
        game_count,
        rom_count,
        data_dir,
        log_file_path,
        recent_logs,
        formatted_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_report_redacts_ra_api_key() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = PortablePaths {
            data_dir: tmp.path().to_path_buf(),
            dats_dir: tmp.path().join("dats"),
            tools_dir: tmp.path().join("tools"),
            media_dir: tmp.path().join("media"),
            logs_dir: tmp.path().join("logs"),
            db_path: tmp.path().join("wheninrom.db"),
            webview_dir: tmp.path().join("webview"),
            window_state_path: tmp.path().join("window-state.json"),
            roms_dir: tmp.path().join("ROMs"),
        };
        let mut db = Database::open_in_memory().unwrap();
        let mut settings = db.get_settings().unwrap();
        settings.ra_username = "secret_user".to_string();
        settings.ra_api_key = "SUPER_SECRET_API_KEY_12345".to_string();
        settings.screenscraper_password = "SS_SECRET_PASSWORD".to_string();
        settings.screenscraper_dev_password = "SS_DEV_PASSWORD".to_string();
        settings.igdb_client_secret = "IGDB_SECRET_XYZ".to_string();
        db.save_settings(&settings).unwrap();

        let report = build_diagnostics_report(&paths, &db).unwrap();
        assert!(!report.formatted_text.contains("SUPER_SECRET_API_KEY_12345"));
        assert!(!report.formatted_text.contains("secret_user"));
        assert!(!report.formatted_text.contains("SS_SECRET_PASSWORD"));
        assert!(!report.formatted_text.contains("SS_DEV_PASSWORD"));
        assert!(!report.formatted_text.contains("IGDB_SECRET_XYZ"));
        assert!(report.formatted_text.contains("api_key=configured"));
    }
}
