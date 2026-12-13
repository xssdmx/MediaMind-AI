//! Database connection and management

use crate::db::schema::init_schema;
use crate::error::MediaMindError;
use parking_lot::Mutex;
use std::path::Path;
use std::sync::Arc;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::{AiModel, MediaSource};
    use crate::db::repository::{AiModelRepository, MediaSourceRepository, TaskRepository};

    fn memory_db() -> Database {
        Database::new(":memory:").expect("in-memory db")
    }

    #[test]
    fn schema_creates_ai_model_table() {
        let db = memory_db();
        let count: i64 = db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='ai_model'",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn task_recovery_resets_running_to_pending() {
        let db = memory_db();
        MediaSourceRepository::new(&db)
            .insert(&MediaSource::new("src1", "/tmp"))
            .unwrap();

        let task_repo = TaskRepository::new(&db);
        let id = task_repo.create("embedding", None, Some("src1")).unwrap();
        task_repo.update_status(id, "running", None).unwrap();

        let reset = task_repo.reset_running().unwrap();
        assert_eq!(reset, 1);
        assert_eq!(task_repo.count_by_status("pending").unwrap(), 1);
        assert_eq!(task_repo.count_by_status("running").unwrap(), 0);
    }

    #[test]
    fn ai_model_upsert_and_get() {
        let db = memory_db();
        let repo = AiModelRepository::new(&db);
        let model = AiModel {
            id: "clip_vit_b32".to_string(),
            model_name: "CLIP ViT-B/32".to_string(),
            model_version: "1.0.0".to_string(),
            embedding_dim: 512,
            preprocessing_version: "clip-224-v1".to_string(),
            model_path: None,
            checksum: None,
            status: "not_installed".to_string(),
            created_at: 0,
        };

        repo.upsert(&model).unwrap();
        let got = repo.get("clip_vit_b32").unwrap().unwrap();
        assert_eq!(got.embedding_dim, 512);
        assert_eq!(repo.list().unwrap().len(), 1);
    }

    #[test]
    fn claim_next_filters_by_asset_source_enabled() {
        let db = memory_db();
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO media_source (id, root_path, created_at, enabled) VALUES ('src1', '/tmp', 0, 1)",
                [],
            )?;
            conn.execute(
                "INSERT INTO media_source (id, root_path, created_at, enabled) VALUES ('src2', '/tmp', 0, 0)",
                [],
            )?;
            conn.execute(
                "INSERT INTO media_asset (source_id, relative_path, filename, media_type) VALUES ('src1', 'a.jpg', 'a.jpg', 'photo')",
                [],
            )?;
            conn.execute(
                "INSERT INTO media_asset (source_id, relative_path, filename, media_type) VALUES ('src2', 'b.jpg', 'b.jpg', 'photo')",
                [],
            )?;
            conn.execute(
                "INSERT INTO media_task (asset_id, source_id, task_type, status, created_at, updated_at) VALUES (1, 'src1', 'thumbnail', 'pending', 0, 0)",
                [],
            )?;
            conn.execute(
                "INSERT INTO media_task (asset_id, source_id, task_type, status, created_at, updated_at) VALUES (2, 'src2', 'thumbnail', 'pending', 0, 0)",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        let repo = TaskRepository::new(&db);
        // Only the enabled-source task should be claimable.
        let claimed = repo.claim_next(None, &[]).unwrap();
        assert!(claimed.is_some());
        assert_eq!(claimed.unwrap().asset_id, Some(1));
        // Second claim should return None (disabled source task is skipped).
        assert!(repo.claim_next(None, &[]).unwrap().is_none());
    }
}
