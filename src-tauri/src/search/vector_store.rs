//! Vector store abstraction
//!
//! Search is deliberately kept behind a small trait so the storage backend can
//! be swapped later (e.g. sqlite-vec) after measuring real recall/latency on
//! 10k–100k assets. The current implementation is a brute-force cosine scan
//! over `media_embedding`, which is simple, exact, and good enough to validate
//! search quality before investing in a specialized vector index.

use crate::db::database::Database;
use crate::db::repository::{cosine_similarity, deserialize_vector, serialize_vector};
use crate::error::MediaMindError;
use std::cmp::Ordering;

/// One vector search hit.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorHit {
    pub asset_id: i64,
    pub frame_id: Option<i64>,
    pub score: f64,
}

/// Storage/search interface for embeddings.
pub trait VectorStore {
    /// Insert or replace the embedding for an asset/frame under a model.
    fn upsert(
        &self,
        asset_id: i64,
        frame_id: Option<i64>,
        model_id: &str,
        vector: &[f32],
    ) -> Result<i64, MediaMindError>;

    /// Return the top `limit` assets/frames for a query vector of the same
    /// model. Only vectors produced by `model_id` are considered, so upgrading
    /// a model never mixes incompatible vectors.
    fn search(
        &self,
        query: &[f32],
        model_id: &str,
        limit: usize,
    ) -> Result<Vec<VectorHit>, MediaMindError>;

    /// Number of stored vectors for a model.
    fn count(&self, model_id: &str) -> Result<i64, MediaMindError>;
}

/// SQLite-backed brute-force vector store.
pub struct SqliteVectorStore<'a> {
    db: &'a Database,
}

impl<'a> SqliteVectorStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }
}

impl<'a> VectorStore for SqliteVectorStore<'a> {
    fn upsert(
        &self,
        asset_id: i64,
        frame_id: Option<i64>,
        model_id: &str,
        vector: &[f32],
    ) -> Result<i64, MediaMindError> {
        let bytes = serialize_vector(vector);
        self.db.with_conn(|conn| {
            // Replace any existing vector for the same asset/frame/model.
            conn.execute(
                r#"DELETE FROM media_embedding
                   WHERE asset_id = ?1 AND model_id = ?2
                     AND ((frame_id IS NULL AND ?3 IS NULL) OR frame_id = ?3)"#,
                rusqlite::params![asset_id, model_id, frame_id],
            )?;
            conn.execute(
                "INSERT INTO media_embedding (asset_id, frame_id, model_id, vector) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![asset_id, frame_id, model_id, bytes],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    fn search(
        &self,
        query: &[f32],
        model_id: &str,
        limit: usize,
    ) -> Result<Vec<VectorHit>, MediaMindError> {
        let rows: Vec<(i64, Option<i64>, Vec<u8>)> = self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT asset_id, frame_id, vector FROM media_embedding WHERE model_id = ?1",
            )?;
            let collected = stmt
                .query_map(rusqlite::params![model_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(collected)
        })?;

        let mut hits: Vec<VectorHit> = rows
            .into_iter()
            .map(|(asset_id, frame_id, bytes)| {
                let vector = deserialize_vector(&bytes);
                VectorHit {
                    asset_id,
                    frame_id,
                    score: cosine_similarity(query, &vector),
                }
            })
            .collect();

        hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));
        hits.truncate(limit);
        Ok(hits)
    }

    fn count(&self, model_id: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM media_embedding WHERE model_id = ?1",
                rusqlite::params![model_id],
                |row| row.get(0),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::{MediaAsset, MediaSource, MediaType};
    use crate::db::repository::{MediaAssetRepository, MediaSourceRepository};

    fn setup() -> (Database, i64, i64) {
        let db = Database::new(":memory:").unwrap();
        MediaSourceRepository::new(&db)
            .insert(&MediaSource::new("s1", "/tmp"))
            .unwrap();
        let repo = MediaAssetRepository::new(&db);
        let a = MediaAsset::new("s1", "a.jpg", "a.jpg", MediaType::Photo);
        let b = MediaAsset::new("s1", "b.jpg", "b.jpg", MediaType::Photo);
        let a_id = repo.insert(&a).unwrap();
        let b_id = repo.insert(&b).unwrap();
        (db, a_id, b_id)
    }

    #[test]
    fn search_returns_closest_vector() {
        let (db, a, b) = setup();
        let store = SqliteVectorStore::new(&db);
        store.upsert(a, None, "m", &[1.0, 0.0, 0.0]).unwrap();
        store.upsert(b, None, "m", &[0.0, 1.0, 0.0]).unwrap();

        let hits = store.search(&[1.0, 0.1, 0.0], "m", 10).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].asset_id, a);
        assert!(hits[0].score > hits[1].score);
    }

    #[test]
    fn search_is_scoped_to_model_id() {
        let (db, a, _b) = setup();
        let store = SqliteVectorStore::new(&db);
        store.upsert(a, None, "model_a", &[1.0, 0.0]).unwrap();

        assert_eq!(store.search(&[1.0, 0.0], "model_a", 10).unwrap().len(), 1);
        assert_eq!(store.search(&[1.0, 0.0], "model_b", 10).unwrap().len(), 0);
        assert_eq!(store.count("model_a").unwrap(), 1);
    }

    #[test]
    fn upsert_replaces_existing_vector() {
        let (db, a, _b) = setup();
        let store = SqliteVectorStore::new(&db);
        store.upsert(a, None, "m", &[1.0, 0.0]).unwrap();
        store.upsert(a, None, "m", &[0.0, 1.0]).unwrap();
        assert_eq!(store.count("m").unwrap(), 1);
    }
}
