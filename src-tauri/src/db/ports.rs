use crate::db::Database;
use crate::error::AppResult;
use crate::services::ports::{
    match_games_to_ports, provider_display_name, providers::all_providers, GameNativePortView,
    LocalGameForPortMatch, MergedNativePort, NativePortSourceInput, NativePortSourceView,
    PortHashRequirement, StoredNativePort,
};
use rusqlite::params;
use std::collections::{HashMap, HashSet};

impl Database {
    pub fn list_native_port_sources(&self) -> AppResult<Vec<NativePortSourceView>> {
        let autodetect: HashMap<&'static str, Option<String>> = all_providers()
            .into_iter()
            .map(|p| {
                (
                    p.provider_id(),
                    p.autodetect_local_path()
                        .map(|path| path.display().to_string()),
                )
            })
            .collect();

        let mut stmt = self.conn.prepare(
            "SELECT id, provider, enabled, local_path, catalog_url, last_synced
             FROM native_port_sources
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let provider: String = row.get(1)?;
            let detected_path = autodetect.get(provider.as_str()).cloned().flatten();
            Ok(NativePortSourceView {
                id: row.get(0)?,
                display_name: provider_display_name(&provider).to_string(),
                provider,
                enabled: row.get::<_, i64>(2)? != 0,
                local_path: row.get(3)?,
                catalog_url: row.get(4)?,
                last_synced: row.get(5)?,
                detected_path,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_native_port_source(&self, input: &NativePortSourceInput) -> AppResult<()> {
        let enabled_int: i64 = if input.enabled { 1 } else { 0 };
        self.conn.execute(
            "INSERT INTO native_port_sources (provider, enabled, local_path, catalog_url)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(provider) DO UPDATE SET
                enabled = excluded.enabled,
                local_path = excluded.local_path,
                catalog_url = excluded.catalog_url",
            params![
                input.provider,
                enabled_int,
                input.local_path,
                input.catalog_url
            ],
        )?;
        Ok(())
    }

    pub fn update_native_port_source_sync(
        &self,
        provider: &str,
        etag: Option<&str>,
        last_synced: &str,
    ) -> AppResult<()> {
        self.conn.execute(
            "UPDATE native_port_sources SET etag = ?1, last_synced = ?2 WHERE provider = ?3",
            params![etag, last_synced, provider],
        )?;
        Ok(())
    }

    pub fn replace_native_ports_and_rematch(
        &mut self,
        merged: &[MergedNativePort],
    ) -> AppResult<(usize, usize, usize)> {
        let tx = self.conn.transaction()?;

        let mut existing: HashMap<String, i64> = HashMap::new();
        let mut all_existing_ids: Vec<i64> = Vec::new();
        {
            let mut stmt = tx.prepare("SELECT id, port_key FROM native_ports")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
            })?;
            for r in rows {
                let (id, key_opt) = r?;
                all_existing_ids.push(id);
                if let Some(key) = key_opt {
                    existing.insert(key, id);
                }
            }
        }

        let mut seen_ids: HashSet<i64> = HashSet::new();
        {
            let mut upd_port = tx.prepare(
                "UPDATE native_ports
                 SET project_name = ?1,
                     kind = ?2,
                     system_catalog_id = ?3,
                     normalized_title_key = ?4,
                     homepage_url = ?5,
                     source_providers_json = ?6,
                     installed_via = ?7,
                     local_launch_path = ?8
                 WHERE id = ?9",
            )?;
            let mut ins_port = tx.prepare(
                "INSERT INTO native_ports (
                    port_key, project_name, kind, system_catalog_id, normalized_title_key,
                    homepage_url, source_providers_json, installed_via, local_launch_path
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            let mut del_hashes =
                tx.prepare("DELETE FROM native_port_hashes WHERE port_id = ?1")?;
            let mut ins_hash = tx.prepare(
                "INSERT INTO native_port_hashes (
                    port_id, sha1, md5, crc, n64_id, disc_serial, requirement_label
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;

            for p in merged {
                let key = p.port_key();
                let providers_json =
                    serde_json::to_string(&p.source_providers).unwrap_or_else(|_| "[]".to_string());
                let port_id = if let Some(&existing_id) = existing.get(&key) {
                    upd_port.execute(params![
                        p.project_name,
                        p.kind,
                        p.system_catalog_id,
                        p.normalized_title_key,
                        p.homepage_url,
                        providers_json,
                        p.installed_via,
                        p.local_launch_path,
                        existing_id,
                    ])?;
                    del_hashes.execute(params![existing_id])?;
                    existing_id
                } else {
                    ins_port.execute(params![
                        key,
                        p.project_name,
                        p.kind,
                        p.system_catalog_id,
                        p.normalized_title_key,
                        p.homepage_url,
                        providers_json,
                        p.installed_via,
                        p.local_launch_path,
                    ])?;
                    let new_id = tx.last_insert_rowid();
                    existing.insert(key, new_id);
                    new_id
                };
                seen_ids.insert(port_id);
                for h in &p.hashes {
                    ins_hash.execute(params![
                        port_id,
                        h.sha1,
                        h.md5,
                        h.crc,
                        h.n64_id,
                        h.disc_serial,
                        h.requirement_label,
                    ])?;
                }
            }
        }

        for old_id in all_existing_ids {
            if !seen_ids.contains(&old_id) {
                tx.execute("DELETE FROM native_ports WHERE id = ?1", params![old_id])?;
            }
        }
        tx.commit()?;

        let (matched_games, installed_ready, rom_verified_ready) =
            self.rematch_game_native_ports_counts(None)?;
        Ok((matched_games, installed_ready, rom_verified_ready))
    }

    pub fn rematch_game_native_ports(&mut self) -> AppResult<usize> {
        let (matched, _, _) = self.rematch_game_native_ports_counts(None)?;
        Ok(matched)
    }

    pub fn rematch_game_native_ports_for_system(&mut self, system_id: i64) -> AppResult<usize> {
        let (matched, _, _) = self.rematch_game_native_ports_counts(Some(system_id))?;
        Ok(matched)
    }

    fn rematch_game_native_ports_counts(
        &mut self,
        system_id: Option<i64>,
    ) -> AppResult<(usize, usize, usize)> {
        let target_catalog_id = if let Some(sid) = system_id {
            let cat: Option<String> = self
                .conn
                .query_row(
                    "SELECT catalog_id FROM systems WHERE id = ?1",
                    params![sid],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            match cat.filter(|c| !c.trim().is_empty()) {
                Some(c) => Some(c),
                None => {
                    self.conn.execute(
                        "DELETE FROM game_native_ports WHERE game_id IN (SELECT id FROM games WHERE system_id = ?1)",
                        params![sid],
                    )?;
                    return Ok((0, 0, 0));
                }
            }
        } else {
            None
        };

        let mut ports_map: HashMap<i64, StoredNativePort> = HashMap::new();
        {
            if let Some(ref cat_id) = target_catalog_id {
                let mut stmt = self.conn.prepare(
                    "SELECT id, system_catalog_id, normalized_title_key, installed_via
                     FROM native_ports
                     WHERE LOWER(system_catalog_id) = LOWER(?1)",
                )?;
                let rows = stmt.query_map(params![cat_id], |row| {
                    Ok(StoredNativePort {
                        id: row.get(0)?,
                        system_catalog_id: row.get(1)?,
                        normalized_title_key: row.get(2)?,
                        installed_via: row.get(3)?,
                        hashes: Vec::new(),
                    })
                })?;
                for r in rows {
                    let p = r?;
                    ports_map.insert(p.id, p);
                }
            } else {
                let mut stmt = self.conn.prepare(
                    "SELECT id, system_catalog_id, normalized_title_key, installed_via FROM native_ports",
                )?;
                let rows = stmt.query_map([], |row| {
                    Ok(StoredNativePort {
                        id: row.get(0)?,
                        system_catalog_id: row.get(1)?,
                        normalized_title_key: row.get(2)?,
                        installed_via: row.get(3)?,
                        hashes: Vec::new(),
                    })
                })?;
                for r in rows {
                    let p = r?;
                    ports_map.insert(p.id, p);
                }
            }
        }
        {
            if let Some(ref cat_id) = target_catalog_id {
                let mut stmt = self.conn.prepare(
                    "SELECT h.port_id, h.sha1, h.md5, h.crc, h.n64_id, h.disc_serial, h.requirement_label
                     FROM native_port_hashes h
                     JOIN native_ports p ON p.id = h.port_id
                     WHERE LOWER(p.system_catalog_id) = LOWER(?1)",
                )?;
                let rows = stmt.query_map(params![cat_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        PortHashRequirement {
                            sha1: row.get(1)?,
                            md5: row.get(2)?,
                            crc: row.get(3)?,
                            n64_id: row.get(4)?,
                            disc_serial: row.get(5)?,
                            requirement_label: row.get(6)?,
                        },
                    ))
                })?;
                for r in rows {
                    let (port_id, req) = r?;
                    if let Some(p) = ports_map.get_mut(&port_id) {
                        p.hashes.push(req);
                    }
                }
            } else {
                let mut stmt = self.conn.prepare(
                    "SELECT port_id, sha1, md5, crc, n64_id, disc_serial, requirement_label
                     FROM native_port_hashes",
                )?;
                let rows = stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        PortHashRequirement {
                            sha1: row.get(1)?,
                            md5: row.get(2)?,
                            crc: row.get(3)?,
                            n64_id: row.get(4)?,
                            disc_serial: row.get(5)?,
                            requirement_label: row.get(6)?,
                        },
                    ))
                })?;
                for r in rows {
                    let (port_id, req) = r?;
                    if let Some(p) = ports_map.get_mut(&port_id) {
                        p.hashes.push(req);
                    }
                }
            }
        }
        let ports: Vec<StoredNativePort> = ports_map.into_values().collect();
        if ports.is_empty() {
            if let Some(sid) = system_id {
                self.conn.execute(
                    "DELETE FROM game_native_ports WHERE game_id IN (SELECT id FROM games WHERE system_id = ?1)",
                    params![sid],
                )?;
            } else {
                self.conn.execute("DELETE FROM game_native_ports", [])?;
            }
            return Ok((0, 0, 0));
        }

        let mut games_map: HashMap<i64, LocalGameForPortMatch> = HashMap::new();
        {
            let map_game_row = |row: &rusqlite::Row<'_>| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                ))
            };

            let collected: Vec<_> = if let Some(sid) = system_id {
                let mut stmt = self.conn.prepare(
                    "SELECT g.id, s.catalog_id, g.name, g.status,
                            r.crc, r.matched_crc, r.md5, r.matched_md5, r.sha1, r.matched_sha1, r.serial
                     FROM games g
                     JOIN systems s ON s.id = g.system_id
                     LEFT JOIN roms r ON r.game_id = g.id
                     WHERE g.system_id = ?1",
                )?;
                let rows = stmt.query_map(params![sid], map_game_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            } else {
                let mut stmt = self.conn.prepare(
                    "SELECT g.id, s.catalog_id, g.name, g.status,
                            r.crc, r.matched_crc, r.md5, r.matched_md5, r.sha1, r.matched_sha1, r.serial
                     FROM games g
                     JOIN systems s ON s.id = g.system_id
                     LEFT JOIN roms r ON r.game_id = g.id",
                )?;
                let rows = stmt.query_map([], map_game_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };

            for (gid, cat, name, status, crc, mcrc, md5, mmd5, sha1, msha1, serial) in collected {
                let entry = games_map.entry(gid).or_insert_with(|| LocalGameForPortMatch {
                    game_id: gid,
                    system_catalog_id: cat,
                    name,
                    status,
                    crcs: Vec::new(),
                    md5s: Vec::new(),
                    sha1s: Vec::new(),
                    serials: Vec::new(),
                });
                for v in [crc, mcrc].into_iter().flatten() {
                    if !v.trim().is_empty() {
                        entry.crcs.push(v);
                    }
                }
                for v in [md5, mmd5].into_iter().flatten() {
                    if !v.trim().is_empty() {
                        entry.md5s.push(v);
                    }
                }
                for v in [sha1, msha1].into_iter().flatten() {
                    if !v.trim().is_empty() {
                        entry.sha1s.push(v);
                    }
                }
                if let Some(s) = serial {
                    if !s.trim().is_empty() {
                        entry.serials.push(s);
                    }
                }
            }
        }
        let games: Vec<LocalGameForPortMatch> = games_map.into_values().collect();
        let matches = match_games_to_ports(&games, &ports);

        let mut installed_ready = 0usize;
        let mut rom_verified_ready = 0usize;
        let mut matched_game_ids = HashSet::new();

        let tx = self.conn.transaction()?;
        if let Some(sid) = system_id {
            tx.execute(
                "DELETE FROM game_native_ports WHERE game_id IN (SELECT id FROM games WHERE system_id = ?1)",
                params![sid],
            )?;
        } else {
            tx.execute("DELETE FROM game_native_ports", [])?;
        }
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO game_native_ports (game_id, port_id, status)
                 VALUES (?1, ?2, ?3)",
            )?;
            for (gid, pid, status) in &matches {
                stmt.execute(params![gid, pid, status])?;
                matched_game_ids.insert(*gid);
                match *status {
                    "installed_ready" => installed_ready += 1,
                    "rom_verified_ready" => rom_verified_ready += 1,
                    _ => {}
                }
            }
        }
        tx.commit()?;
        Ok((matched_game_ids.len(), installed_ready, rom_verified_ready))
    }

    pub fn get_game_native_ports(&self, game_id: i64) -> AppResult<Vec<GameNativePortView>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, COALESCE(p.port_key, ''), p.project_name, p.kind, gnp.status,
                    p.homepage_url, p.source_providers_json, p.installed_via, p.local_launch_path,
                    o.custom_exe_path, o.custom_args
             FROM game_native_ports gnp
             JOIN native_ports p ON p.id = gnp.port_id
             LEFT JOIN native_port_launch_overrides o ON o.port_key = p.port_key
             WHERE gnp.game_id = ?1
             ORDER BY CASE gnp.status
                WHEN 'installed_ready' THEN 0
                WHEN 'rom_verified_ready' THEN 1
                WHEN 'wrong_revision' THEN 2
                ELSE 3
             END, p.project_name ASC",
        )?;
        let rows = stmt.query_map(params![game_id], |row| {
            let providers_raw: String = row.get(6)?;
            let providers: Vec<String> = serde_json::from_str(&providers_raw).unwrap_or_default();
            Ok(GameNativePortView {
                port_id: row.get(0)?,
                port_key: row.get(1)?,
                project_name: row.get(2)?,
                kind: row.get(3)?,
                status: row.get(4)?,
                homepage_url: row.get(5)?,
                source_providers: providers,
                installed_via: row.get(7)?,
                local_launch_path: row.get(8)?,
                custom_exe_path: row.get(9)?,
                custom_args: row.get(10)?,
                hashes: Vec::new(),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }

        if !out.is_empty() {
            let mut h_stmt = self.conn.prepare(
                "SELECT sha1, md5, crc, n64_id, disc_serial, requirement_label
                 FROM native_port_hashes
                 WHERE port_id = ?1",
            )?;
            for item in &mut out {
                let h_rows = h_stmt.query_map(params![item.port_id], |row| {
                    Ok(PortHashRequirement {
                        sha1: row.get(0)?,
                        md5: row.get(1)?,
                        crc: row.get(2)?,
                        n64_id: row.get(3)?,
                        disc_serial: row.get(4)?,
                        requirement_label: row.get(5)?,
                    })
                })?;
                for hr in h_rows {
                    item.hashes.push(hr?);
                }
            }
        }
        Ok(out)
    }

    pub fn get_native_port_launch_path(&self, port_id: i64) -> AppResult<Option<String>> {
        let row: Option<(Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT local_launch_path, installed_via FROM native_ports WHERE id = ?1",
                params![port_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let Some((launch_opt, via_opt)) = row else {
            return Ok(None);
        };
        if let Some(p) = launch_opt.filter(|s| !s.trim().is_empty()) {
            return Ok(Some(p));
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
            return Ok(src_path);
        }
        Ok(None)
    }
}
