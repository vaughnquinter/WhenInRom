use crate::db::Database;
use crate::error::AppResult;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOpBatchView {
    pub id: i64,
    pub timestamp: String,
    pub action: String,
    pub summary: String,
    pub status: String, // "applied" | "undone" | "partial_undo"
    pub entry_count: i64,
    pub can_undo: bool,
}

#[derive(Debug, Clone)]
pub struct FileOpEntryRecord {
    pub id: i64,
    pub rom_id: Option<i64>,
    pub system_id: Option<i64>,
    pub op_type: String,
    pub source_path: String,
    pub target_path: String,
    pub status: String,
}

impl Database {
    pub fn create_file_op_batch(
        &self,
        timestamp: &str,
        action: &str,
        summary: &str,
        status: &str,
    ) -> AppResult<i64> {
        self.conn.execute(
            "INSERT INTO file_op_batches (timestamp, action, summary, status) VALUES (?1, ?2, ?3, ?4)",
            params![timestamp, action, summary, status],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_file_op_entry(
        &self,
        batch_id: i64,
        rom_id: Option<i64>,
        system_id: Option<i64>,
        op_type: &str,
        source_path: &str,
        target_path: &str,
        status: &str,
        error: Option<&str>,
    ) -> AppResult<i64> {
        self.conn.execute(
            "INSERT INTO file_op_entries (batch_id, rom_id, system_id, op_type, source_path, target_path, status, error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                batch_id,
                rom_id,
                system_id,
                op_type,
                source_path,
                target_path,
                status,
                error
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_file_op_batches(&self, limit: i64) -> AppResult<Vec<FileOpBatchView>> {
        let mut stmt = self.conn.prepare(
            "SELECT
                b.id, b.timestamp, b.action, b.summary, b.status,
                (SELECT COUNT(*) FROM file_op_entries e WHERE e.batch_id = b.id)
             FROM file_op_batches b
             ORDER BY b.id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 200)], |row| {
            let action: String = row.get(2)?;
            let status: String = row.get(4)?;
            let reversible = matches!(
                action.as_str(),
                "rename" | "move_wrong_system" | "move_duplicates" | "organize" | "ingest"
            );
            Ok(FileOpBatchView {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                action,
                summary: row.get(3)?,
                can_undo: reversible && status == "applied",
                status,
                entry_count: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_batch_entries_for_undo(&self, batch_id: i64) -> AppResult<(String, Vec<FileOpEntryRecord>)> {
        let action: String = self.conn.query_row(
            "SELECT action FROM file_op_batches WHERE id = ?1",
            params![batch_id],
            |r| r.get(0),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT id, rom_id, system_id, op_type, source_path, target_path, status
             FROM file_op_entries
             WHERE batch_id = ?1
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![batch_id], |row| {
            Ok(FileOpEntryRecord {
                id: row.get(0)?,
                rom_id: row.get(1)?,
                system_id: row.get(2)?,
                op_type: row.get(3)?,
                source_path: row.get(4)?,
                target_path: row.get(5)?,
                status: row.get(6)?,
            })
        })?;
        let mut entries = Vec::new();
        for r in rows {
            entries.push(r?);
        }
        Ok((action, entries))
    }

    pub fn update_file_op_entry_status(
        &self,
        entry_id: i64,
        status: &str,
        error: Option<&str>,
    ) -> AppResult<()> {
        self.conn.execute(
            "UPDATE file_op_entries SET status = ?1, error = ?2 WHERE id = ?3",
            params![status, error, entry_id],
        )?;
        Ok(())
    }

    pub fn update_file_op_batch_status(&self, batch_id: i64, status: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE file_op_batches SET status = ?1 WHERE id = ?2",
            params![status, batch_id],
        )?;
        Ok(())
    }
}
