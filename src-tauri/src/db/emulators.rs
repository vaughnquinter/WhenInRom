use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::services::launcher::{EmulatorProfileInput, EmulatorProfileView, PlaySessionView};
use rusqlite::params;

#[derive(Debug, Clone)]
pub struct NativePortLaunchSpec {
    pub project_name: String,
    pub path: String,
    pub custom_args: Option<String>,
}

impl Database {
    pub fn list_emulator_profiles(
        &self,
        system_id: Option<i64>,
    ) -> AppResult<Vec<EmulatorProfileView>> {
        let map_row = |r: &rusqlite::Row<'_>| {
            Ok(EmulatorProfileView {
                id: r.get(0)?,
                system_id: r.get(1)?,
                name: r.get(2)?,
                exe_path: r.get(3)?,
                core_path: r.get(4)?,
                args_template: r.get(5)?,
                extract_archives: r.get::<_, i64>(6)? != 0,
                is_default: r.get::<_, i64>(7)? != 0,
                last_used_at: r.get(8)?,
            })
        };
        let mut out = Vec::new();
        if let Some(sid) = system_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, name, exe_path, core_path, args_template,
                        extract_archives, is_default, last_used_at
                 FROM emulator_profiles
                 WHERE system_id = ?1
                 ORDER BY is_default DESC, name ASC",
            )?;
            for r in stmt.query_map(params![sid], map_row)? {
                out.push(r?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, system_id, name, exe_path, core_path, args_template,
                        extract_archives, is_default, last_used_at
                 FROM emulator_profiles
                 ORDER BY system_id ASC, is_default DESC, name ASC",
            )?;
            for r in stmt.query_map([], map_row)? {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn get_emulator_profile(&self, profile_id: i64) -> AppResult<EmulatorProfileView> {
        self.conn
            .query_row(
                "SELECT id, system_id, name, exe_path, core_path, args_template,
                        extract_archives, is_default, last_used_at
                 FROM emulator_profiles
                 WHERE id = ?1",
                params![profile_id],
                |r| {
                    Ok(EmulatorProfileView {
                        id: r.get(0)?,
                        system_id: r.get(1)?,
                        name: r.get(2)?,
                        exe_path: r.get(3)?,
                        core_path: r.get(4)?,
                        args_template: r.get(5)?,
                        extract_archives: r.get::<_, i64>(6)? != 0,
                        is_default: r.get::<_, i64>(7)? != 0,
                        last_used_at: r.get(8)?,
                    })
                },
            )
            .map_err(|_| AppError::NotFound(format!("Emulator profile {profile_id} not found")))
    }

    pub fn get_default_emulator_profile(
        &self,
        system_id: i64,
    ) -> AppResult<Option<EmulatorProfileView>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, system_id, name, exe_path, core_path, args_template,
                    extract_archives, is_default, last_used_at
             FROM emulator_profiles
             WHERE system_id = ?1
             ORDER BY is_default DESC, id ASC
             LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![system_id], |r| {
            Ok(EmulatorProfileView {
                id: r.get(0)?,
                system_id: r.get(1)?,
                name: r.get(2)?,
                exe_path: r.get(3)?,
                core_path: r.get(4)?,
                args_template: r.get(5)?,
                extract_archives: r.get::<_, i64>(6)? != 0,
                is_default: r.get::<_, i64>(7)? != 0,
                last_used_at: r.get(8)?,
            })
        })?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn save_emulator_profile(
        &mut self,
        input: &EmulatorProfileInput,
    ) -> AppResult<EmulatorProfileView> {
        let name = input.name.trim();
        let exe = input.exe_path.trim();
        if name.is_empty() {
            return Err(AppError::InvalidInput(
                "Emulator profile name is required.".to_string(),
            ));
        }
        if exe.is_empty() {
            return Err(AppError::InvalidInput(
                "Emulator executable path is required.".to_string(),
            ));
        }

        let tx = self.conn.transaction()?;
        let existing_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM emulator_profiles WHERE system_id = ?1",
            params![input.system_id],
            |r| r.get(0),
        )?;
        let make_default = input.is_default || (input.id.is_none() && existing_count == 0);
        if make_default {
            tx.execute(
                "UPDATE emulator_profiles SET is_default = 0 WHERE system_id = ?1",
                params![input.system_id],
            )?;
        }

        let extract_int: i64 = if input.extract_archives { 1 } else { 0 };
        let default_int: i64 = if make_default { 1 } else { 0 };
        let core_clean = input
            .core_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let profile_id = if let Some(id) = input.id {
            tx.execute(
                "UPDATE emulator_profiles
                 SET system_id = ?1, name = ?2, exe_path = ?3, core_path = ?4,
                     args_template = ?5, extract_archives = ?6, is_default = ?7
                 WHERE id = ?8",
                params![
                    input.system_id,
                    name,
                    exe,
                    core_clean,
                    input.args_template.trim(),
                    extract_int,
                    default_int,
                    id
                ],
            )?;
            id
        } else {
            tx.execute(
                "INSERT INTO emulator_profiles (
                    system_id, name, exe_path, core_path, args_template, extract_archives, is_default
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    input.system_id,
                    name,
                    exe,
                    core_clean,
                    input.args_template.trim(),
                    extract_int,
                    default_int
                ],
            )?;
            tx.last_insert_rowid()
        };
        tx.commit()?;
        self.get_emulator_profile(profile_id)
    }

    pub fn delete_emulator_profile(&mut self, profile_id: i64) -> AppResult<()> {
        let sys_id: Option<i64> = self
            .conn
            .query_row(
                "SELECT system_id FROM emulator_profiles WHERE id = ?1",
                params![profile_id],
                |r| r.get(0),
            )
            .ok();
        self.conn.execute(
            "DELETE FROM emulator_profiles WHERE id = ?1",
            params![profile_id],
        )?;
        if let Some(sid) = sys_id {
            let has_default: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM emulator_profiles WHERE system_id = ?1 AND is_default = 1",
                params![sid],
                |r| r.get(0),
            )?;
            if has_default == 0 {
                let _ = self.conn.execute(
                    "UPDATE emulator_profiles SET is_default = 1
                     WHERE id = (SELECT id FROM emulator_profiles WHERE system_id = ?1 ORDER BY id ASC LIMIT 1)",
                    params![sid],
                );
            }
        }
        Ok(())
    }

    pub fn set_default_emulator_profile(
        &mut self,
        system_id: i64,
        profile_id: i64,
    ) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE emulator_profiles SET is_default = 0 WHERE system_id = ?1",
            params![system_id],
        )?;
        tx.execute(
            "UPDATE emulator_profiles SET is_default = 1 WHERE id = ?1 AND system_id = ?2",
            params![profile_id, system_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn touch_emulator_profile_used(&self, profile_id: i64, timestamp: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE emulator_profiles SET last_used_at = ?1 WHERE id = ?2",
            params![timestamp, profile_id],
        )?;
        Ok(())
    }

    pub fn set_native_port_launch_override(
        &self,
        port_key: &str,
        custom_exe_path: Option<&str>,
        custom_args: Option<&str>,
        updated_at: &str,
    ) -> AppResult<()> {
        let key = port_key.trim();
        if key.is_empty() {
            return Err(AppError::InvalidInput("Invalid port key.".to_string()));
        }
        match custom_exe_path.map(str::trim).filter(|s| !s.is_empty()) {
            None => {
                self.conn.execute(
                    "DELETE FROM native_port_launch_overrides WHERE port_key = ?1",
                    params![key],
                )?;
            }
            Some(exe) => {
                let args = custom_args.unwrap_or("").trim();
                self.conn.execute(
                    "INSERT INTO native_port_launch_overrides (port_key, custom_exe_path, custom_args, updated_at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(port_key) DO UPDATE SET
                        custom_exe_path = excluded.custom_exe_path,
                        custom_args = excluded.custom_args,
                        updated_at = excluded.updated_at",
                    params![key, exe, args, updated_at],
                )?;
            }
        }
        Ok(())
    }

    pub fn get_native_port_launch_spec(
        &self,
        port_id: i64,
    ) -> AppResult<Option<NativePortLaunchSpec>> {
        struct RawPortLaunchRow {
            project_name: String,
            custom_exe: Option<String>,
            custom_args: Option<String>,
            launch_path: Option<String>,
            via_opt: Option<String>,
        }
        let row: Option<RawPortLaunchRow> = self
            .conn
            .query_row(
                "SELECT p.project_name, o.custom_exe_path, o.custom_args, p.local_launch_path, p.installed_via
                 FROM native_ports p
                 LEFT JOIN native_port_launch_overrides o ON o.port_key = p.port_key
                 WHERE p.id = ?1",
                params![port_id],
                |r| {
                    Ok(RawPortLaunchRow {
                        project_name: r.get(0)?,
                        custom_exe: r.get(1)?,
                        custom_args: r.get(2)?,
                        launch_path: r.get(3)?,
                        via_opt: r.get(4)?,
                    })
                },
            )
            .ok();
        let Some(RawPortLaunchRow {
            project_name,
            custom_exe,
            custom_args,
            launch_path,
            via_opt,
        }) = row
        else {
            return Ok(None);
        };
        if let Some(exe) = custom_exe.filter(|s| !s.trim().is_empty()) {
            return Ok(Some(NativePortLaunchSpec {
                project_name,
                path: exe,
                custom_args: custom_args.filter(|s| !s.trim().is_empty()),
            }));
        }
        if let Some(p) = launch_path.filter(|s| !s.trim().is_empty()) {
            return Ok(Some(NativePortLaunchSpec {
                project_name,
                path: p,
                custom_args: None,
            }));
        }
        if let Some(via) = via_opt {
            let src_path: Option<String> = self
                .conn
                .query_row(
                    "SELECT local_path FROM native_port_sources WHERE provider = ?1",
                    params![via],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            if let Some(p) = src_path.filter(|s| !s.trim().is_empty()) {
                return Ok(Some(NativePortLaunchSpec {
                    project_name,
                    path: p,
                    custom_args: None,
                }));
            }
        }
        Ok(None)
    }

    pub fn start_play_session(
        &self,
        game_id: i64,
        launch_kind: &str,
        launcher_name: &str,
        started_at: &str,
    ) -> AppResult<i64> {
        self.conn.execute(
            "INSERT INTO play_sessions (game_id, launch_kind, launcher_name, started_at, duration_secs)
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![game_id, launch_kind, launcher_name, started_at],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn finish_play_session(
        &mut self,
        session_id: i64,
        game_id: i64,
        ended_at: &str,
        duration_secs: i64,
    ) -> AppResult<(i64, i64)> {
        let dur = duration_secs.max(0);
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE play_sessions SET ended_at = ?1, duration_secs = ?2 WHERE id = ?3",
            params![ended_at, dur, session_id],
        )?;
        tx.execute(
            "UPDATE games
             SET play_time_secs = play_time_secs + ?1,
                 play_count = play_count + 1,
                 last_played_at = ?2
             WHERE id = ?3",
            params![dur, ended_at, game_id],
        )?;
        let (total_time, play_count): (i64, i64) = tx.query_row(
            "SELECT play_time_secs, play_count FROM games WHERE id = ?1",
            params![game_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        tx.commit()?;
        Ok((total_time, play_count))
    }

    pub fn get_game_play_sessions(
        &self,
        game_id: i64,
        limit: i64,
    ) -> AppResult<Vec<PlaySessionView>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, launch_kind, launcher_name, started_at, ended_at, duration_secs
             FROM play_sessions
             WHERE game_id = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![game_id, limit.clamp(1, 200)], |r| {
            Ok(PlaySessionView {
                id: r.get(0)?,
                game_id: r.get(1)?,
                launch_kind: r.get(2)?,
                launcher_name: r.get(3)?,
                started_at: r.get(4)?,
                ended_at: r.get(5)?,
                duration_secs: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
