//! Database connection and management

use crate::db::schema::init_schema;
use crate::error::MediaMindError;
use std::path::Path;
use std::sync::Arc;
use parking_lot::Mutex;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<rusqlite::Connection>>,
}

impl Database {
    /// Create a new database connection at the specified path
    pub fn new(db_path: &str) -> Result<Self, MediaMindError> {
        // Ensure parent directory exists
        if let Some(parent) = Path::new(db_path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let conn = rusqlite::Connection::open(db_path)?;

        // Enable WAL mode and performance pragmas
        conn.execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA cache_size = -64000;
            PRAGMA temp_store = MEMORY;
            PRAGMA mmap_size = 30000000000;
            "#,
        )?;

        // Initialize schema
        init_schema(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Get a reference to the underlying connection
    pub fn conn(&self) -> &Arc<Mutex<rusqlite::Connection>> {
        &self.conn
    }

    /// Execute a write operation with the connection
    pub fn with_conn<F, T>(&self, f: F) -> Result<T, MediaMindError>
    where
        F: FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>,
    {
        let conn = self.conn.lock();
        f(&conn).map_err(MediaMindError::from)
    }

    /// Execute a transaction
    pub fn with_tx<F, T>(&self, f: F) -> Result<T, MediaMindError>
    where
        F: FnOnce(&rusqlite::Transaction) -> rusqlite::Result<T>,
    {
        let conn = self.conn.lock();
        let tx = conn.unchecked_transaction()?;
        let result = f(&tx);
        match result {
            Ok(v) => {
                tx.commit()?;
                Ok(v)
            }
            Err(e) => {
                let _ = tx.rollback();
                Err(MediaMindError::from(e))
            }
        }
    }

    /// Backup database to a file
    pub fn backup(&self, backup_path: &str) -> Result<(), MediaMindError> {
        let conn = self.conn.lock();
        // rusqlite 0.32 backup API takes target path directly
        (&*conn).backup(rusqlite::DatabaseName::Main, backup_path, None)?;
        Ok(())
    }

    /// Get database statistics
    pub fn stats(&self) -> Result<DbStats, MediaMindError> {
        let conn = self.conn.lock();

        let asset_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM media_asset", [], |row| row.get(0))
            .unwrap_or(0);

        let photo_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM media_asset WHERE media_type = 'photo'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let video_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM media_asset WHERE media_type = 'video'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let source_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM media_source", [], |row| row.get(0))
            .unwrap_or(0);

        let indexed_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM media_asset WHERE ai_indexed = 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        Ok(DbStats {
            asset_count,
            photo_count,
            video_count,
            source_count,
            indexed_count,
        })
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DbStats {
    pub asset_count: i64,
    pub photo_count: i64,
    pub video_count: i64,
    pub source_count: i64,
    pub indexed_count: i64,
}
