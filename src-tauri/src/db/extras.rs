use crate::db::Database;
use crate::error::AppResult;
use crate::models::ExtraFileView;
use crate::services::classify::classify_extra_filename;
use rusqlite::params;
use std::collections::{HashMap, HashSet};

impl Database {
    pub fn delete_scanned_extras_by_ids(&mut self, ids: &[i64]) -> AppResult<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM scanned_extras WHERE id = ?1")?;
            for id in ids {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_extras(&self, system_id: Option<i64>) -> AppResult<Vec<ExtraFileView>> {
        let (sql, params_vec): (String, Vec<rusqlite::types::Value>) = match system_id {
            Some(id) => (
                "SELECT e.id, e.system_id, s.name, e.file_path, e.file_name, e.archive_member, e.file_size, e.crc, e.sha1, e.reason
                 FROM scanned_extras e
                 JOIN systems s ON s.id = e.system_id
                 WHERE e.system_id = ?1
                 ORDER BY e.file_name ASC"
                    .to_string(),
                vec![id.into()],
            ),
            None => (
                "SELECT e.id, e.system_id, s.name, e.file_path, e.file_name, e.archive_member, e.file_size, e.crc, e.sha1, e.reason
                 FROM scanned_extras e
                 JOIN systems s ON s.id = e.system_id
                 ORDER BY s.name ASC, e.file_name ASC"
                    .to_string(),
                vec![],
            ),
        };

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params_vec), |row| {
            Ok(ExtraFileView {
                id: row.get(0)?,
                system_id: row.get(1)?,
                system_name: row.get(2)?,
                file_path: row.get(3)?,
                file_name: row.get(4)?,
                archive_member: row.get(5)?,
                file_size: row.get(6)?,
                crc: row.get(7)?,
                sha1: row.get(8)?,
                reason: row.get(9)?,
                classification: String::new(),
                matched_system_name: None,
                matched_game_name: None,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        if out.is_empty() {
            return Ok(out);
        }

        let crcs: Vec<String> = out
            .iter()
            .filter_map(|e| e.crc.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let sha1s: Vec<String> = out
            .iter()
            .filter_map(|e| e.sha1.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        // (system_id, system_name, game_name, status)
        type RomMatch = (i64, String, String, String);
        let mut by_crc: HashMap<String, Vec<RomMatch>> = HashMap::new();
        let mut by_sha1: HashMap<String, Vec<RomMatch>> = HashMap::new();

        for chunk in crcs.chunks(400) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{}", i))
                .collect::<Vec<_>>()
                .join(", ");
            let q = format!(
                "SELECT r.crc, r.system_id, s.name, g.name, r.status
                 FROM roms r
                 JOIN games g ON g.id = r.game_id
                 JOIN systems s ON s.id = r.system_id
                 WHERE r.crc IN ({})",
                placeholders
            );
            let mut s = self.conn.prepare(&q)?;
            let p: Vec<rusqlite::types::Value> = chunk.iter().map(|c| c.clone().into()).collect();
            let r_rows = s.query_map(rusqlite::params_from_iter(p), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for r in r_rows {
                let (crc, sys_id, sys_name, game_name, status) = r?;
                by_crc
                    .entry(crc)
                    .or_default()
                    .push((sys_id, sys_name, game_name, status));
            }
        }

        for chunk in sha1s.chunks(400) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{}", i))
                .collect::<Vec<_>>()
                .join(", ");
            let q = format!(
                "SELECT r.sha1, r.system_id, s.name, g.name, r.status
                 FROM roms r
                 JOIN games g ON g.id = r.game_id
                 JOIN systems s ON s.id = r.system_id
                 WHERE r.sha1 IN ({})",
                placeholders
            );
            let mut s = self.conn.prepare(&q)?;
            let p: Vec<rusqlite::types::Value> = chunk.iter().map(|h| h.clone().into()).collect();
            let r_rows = s.query_map(rusqlite::params_from_iter(p), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for r in r_rows {
                let (sha1, sys_id, sys_name, game_name, status) = r?;
                by_sha1
                    .entry(sha1)
                    .or_default()
                    .push((sys_id, sys_name, game_name, status));
            }
        }

        for ex in &mut out {
            let dup_match = ex
                .crc
                .as_deref()
                .and_then(|c| by_crc.get(c))
                .and_then(|list| {
                    list.iter()
                        .find(|(sid, _, _, st)| *sid == ex.system_id && st == "have")
                        .map(|(_, _, g, _)| g.clone())
                })
                .or_else(|| {
                    ex.sha1
                        .as_deref()
                        .and_then(|h| by_sha1.get(h))
                        .and_then(|list| {
                            list.iter()
                                .find(|(sid, _, _, st)| *sid == ex.system_id && st == "have")
                                .map(|(_, _, g, _)| g.clone())
                        })
                });

            if let Some(dup_game) = dup_match {
                ex.classification = "duplicate".to_string();
                ex.matched_game_name = Some(dup_game);
                continue;
            }

            let cross_match = ex
                .crc
                .as_deref()
                .and_then(|c| by_crc.get(c))
                .and_then(|list| {
                    list.iter()
                        .find(|(sid, _, _, _)| *sid != ex.system_id)
                        .map(|(_, sname, g, _)| (sname.clone(), g.clone()))
                })
                .or_else(|| {
                    ex.sha1
                        .as_deref()
                        .and_then(|h| by_sha1.get(h))
                        .and_then(|list| {
                            list.iter()
                                .find(|(sid, _, _, _)| *sid != ex.system_id)
                                .map(|(_, sname, g, _)| (sname.clone(), g.clone()))
                        })
                });

            if let Some((other_sys, other_game)) = cross_match {
                ex.classification = "wrong_system".to_string();
                ex.matched_system_name = Some(other_sys);
                ex.matched_game_name = Some(other_game);
            } else {
                ex.classification =
                    classify_extra_filename(&ex.file_name, ex.archive_member.as_deref());
            }
        }
        Ok(out)
    }
}
