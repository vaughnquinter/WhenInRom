use crate::db::Database;
use crate::error::{lock_mutex, AppResult};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const DEFAULT_READER_COUNT: usize = 4;

/// SQLite WAL connection pool: 1 serialized writer + N concurrent read-only readers.
/// Browsing/searching never stalls behind long-running scan or conversion writes.
#[derive(Clone)]
pub struct DbPool {
    writer: Arc<Mutex<Database>>,
    readers: Arc<Vec<Mutex<Database>>>,
    next_reader: Arc<AtomicUsize>,
}

impl DbPool {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        let writer_db = Database::open(db_path)?;
        let mut readers = Vec::with_capacity(DEFAULT_READER_COUNT);
        for _ in 0..DEFAULT_READER_COUNT {
            match Database::open_readonly(db_path) {
                Ok(r) => readers.push(Mutex::new(r)),
                Err(_) => break,
            }
        }
        Ok(Self {
            writer: Arc::new(Mutex::new(writer_db)),
            readers: Arc::new(readers),
            next_reader: Arc::new(AtomicUsize::new(0)),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> AppResult<Self> {
        let writer_db = Database::open_in_memory()?;
        Ok(Self {
            writer: Arc::new(Mutex::new(writer_db)),
            readers: Arc::new(Vec::new()),
            next_reader: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn from_database(db: Database) -> Self {
        Self {
            writer: Arc::new(Mutex::new(db)),
            readers: Arc::new(Vec::new()),
            next_reader: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn read<T, F>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Database) -> AppResult<T>,
    {
        if self.readers.is_empty() {
            let guard = lock_mutex(&self.writer)?;
            return f(&guard);
        }
        let idx = self.next_reader.fetch_add(1, Ordering::Relaxed) % self.readers.len();
        let guard = lock_mutex(&self.readers[idx])?;
        f(&guard)
    }

    pub fn write<T, F>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut Database) -> AppResult<T>,
    {
        let mut guard = lock_mutex(&self.writer)?;
        f(&mut guard)
    }

    #[cfg(test)]
    pub fn reader_count(&self) -> usize {
        self.readers.len()
    }
}
