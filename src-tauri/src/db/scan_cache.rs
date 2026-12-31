use crate::db::Database;
use crate::error::AppResult;
use crate::services::scanner::{ScanCacheEntry, ScanCacheMap, ScannedCandidate};
use rusqlite::params;
use std::collections::HashMap;
use std::path::Path;

impl Database {
    pub fn load_scan_cache(&self) -> AppResult<ScanCacheMap> {
        let mut stmt = self.conn.prepare(
            "SELECT file_path, archive_member, file_size, mtime_secs, cand_size,
                    crc, md5, sha1, headerless_size, headerless_crc, headerless_md5,
                    headerless_sha1, disc_game_id, disc_num, disc_rev, disc_title,
                    verified_format
             FROM scan_cache",
        )?;
        let rows = stmt.query_map([], |row| {
            let file_path: String = row.get(0)?;
            let archive_member_raw: String = row.get(1)?;
            let file_size: i64 = row.get(2)?;
            let mtime_secs: i64 = row.get(3)?;
            let cand_size: i64 = row.get(4)?;
            let disc_num_i: Option<i64> = row.get(13)?;
            let disc_rev_i: Option<i64> = row.get(14)?;

            let file_name = Path::new(&file_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();

            let cand = ScannedCandidate {
                file_path: file_path.clone(),
                file_name,
                archive_member: if archive_member_raw.is_empty() {
                    None
                } else {
                    Some(archive_member_raw)
                },
                size: cand_size,
                crc: row.get(5)?,
                md5: row.get(6)?,
                sha1: row.get(7)?,
                headerless_size: row.get(8)?,
                headerless_crc: row.get(9)?,
                headerless_md5: row.get(10)?,
                headerless_sha1: row.get(11)?,
                disc_game_id: row.get(12)?,
                disc_num: disc_num_i.and_then(|v| u8::try_from(v).ok()),
                disc_rev: disc_rev_i.and_then(|v| u8::try_from(v).ok()),
                disc_title: row.get(15)?,
                verified_format: row.get(16)?,
            };
            Ok((file_path, file_size, mtime_secs, cand))
        })?;

        let mut map: ScanCacheMap = HashMap::new();
        for r in rows {
            let (fp, fsz, mtime, cand) = r?;
            let entry = map.entry(fp).or_insert((fsz, mtime, Vec::new()));
            entry.2.push(cand);
        }
        Ok(map)
    }

    pub fn upsert_scan_cache(&mut self, entries: &[ScanCacheEntry]) -> AppResult<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut del_stmt = tx.prepare("DELETE FROM scan_cache WHERE file_path = ?1")?;
            let mut ins_stmt = tx.prepare(
                "INSERT INTO scan_cache (
                    file_path, archive_member, file_size, mtime_secs, cand_size,
                    crc, md5, sha1, headerless_size, headerless_crc, headerless_md5,
                    headerless_sha1, disc_game_id, disc_num, disc_rev, disc_title,
                    verified_format
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            )?;

            for (file_path, file_size, mtime_secs, cands) in entries {
                del_stmt.execute(params![file_path])?;
                for c in cands {
                    ins_stmt.execute(params![
                        file_path,
                        c.archive_member.as_deref().unwrap_or(""),
                        file_size,
                        mtime_secs,
                        c.size,
                        c.crc,
                        c.md5,
                        c.sha1,
                        c.headerless_size,
                        c.headerless_crc,
                        c.headerless_md5,
                        c.headerless_sha1,
                        c.disc_game_id,
                        c.disc_num.map(|v| v as i64),
                        c.disc_rev.map(|v| v as i64),
                        c.disc_title,
                        c.verified_format,
                    ])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn invalidate_scan_cache_paths(&mut self, paths: &[String]) -> AppResult<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM scan_cache WHERE file_path = ?1")?;
            for p in paths {
                stmt.execute(params![p])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn list_scan_cache_paths(&self) -> AppResult<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT file_path FROM scan_cache")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    #[allow(dead_code)]
    pub fn prune_stale_scan_cache(&mut self, stale_paths: &[String]) -> AppResult<usize> {
        if stale_paths.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let mut removed = 0usize;
        {
            let mut stmt = tx.prepare("DELETE FROM scan_cache WHERE file_path = ?1")?;
            for path in stale_paths {
                removed += stmt.execute(params![path])?;
            }
        }
        tx.commit()?;
        Ok(removed)
    }
}
