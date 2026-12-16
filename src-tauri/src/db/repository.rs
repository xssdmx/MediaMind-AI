//! Repository layer
//!
//! Data access methods for all entities.

use crate::db::database::Database;
use crate::db::models::*;
use crate::error::MediaMindError;

/// Repository for media sources
pub struct MediaSourceRepository<'a> {
    db: &'a Database,
}

impl<'a> MediaSourceRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, source: &MediaSource) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT INTO media_source (id, root_path, volume_id, display_name, source_type, status, created_at, last_scan_at, enabled)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                rusqlite::params![
                    source.id, source.root_path, source.volume_id, source.display_name,
                    source.source_type, source.status, source.created_at, source.last_scan_at,
                    source.enabled as i64
                ],
            )?;
            Ok(())
        })
    }

    pub fn update(&self, source: &MediaSource) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"UPDATE media_source SET root_path=?2, volume_id=?3, display_name=?4,
                   source_type=?5, status=?6, last_scan_at=?7, enabled=?8 WHERE id=?1"#,
                rusqlite::params![
                    source.id,
                    source.root_path,
                    source.volume_id,
                    source.display_name,
                    source.source_type,
                    source.status,
                    source.last_scan_at,
                    source.enabled as i64
                ],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<MediaSource>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM media_source WHERE id = ?1")?;
            let source = stmt
                .query_row(rusqlite::params![id], |row| Self::read_source(row))
                .ok();
            Ok(source)
        })
    }

    pub fn list(&self) -> Result<Vec<MediaSource>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM media_source ORDER BY created_at")?;
            let sources = stmt
                .query_map([], |row| Self::read_source(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(sources)
        })
    }

    pub fn list_with_info(&self) -> Result<Vec<MediaSourceInfo>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                r#"SELECT ms.*,
                      COUNT(ma.id) as asset_count,
                      SUM(CASE WHEN ma.media_type = 'photo' THEN 1 ELSE 0 END) as photo_count,
                      SUM(CASE WHEN ma.media_type = 'video' THEN 1 ELSE 0 END) as video_count,
                      COALESCE(SUM(ma.file_size), 0) as total_size,
                      SUM(CASE WHEN ma.ai_indexed = 1 THEN 1 ELSE 0 END) as indexed_count
                   FROM media_source ms
                   LEFT JOIN media_asset ma ON ms.id = ma.source_id
                   GROUP BY ms.id
                   ORDER BY ms.created_at"#,
            )?;

            let infos = stmt
                .query_map([], |row| {
                    Ok(MediaSourceInfo {
                        source: MediaSource {
                            id: row.get(0)?,
                            root_path: row.get(1)?,
                            volume_id: row.get(2)?,
                            display_name: row.get(3)?,
                            source_type: row.get(4)?,
                            status: row.get(5)?,
                            created_at: row.get(6)?,
                            last_scan_at: row.get(7)?,
                            enabled: row
                                .get::<_, Option<i64>>(8)?
                                .map(|v| v != 0)
                                .unwrap_or(true),
                        },
                        asset_count: row.get(8)?,
                        photo_count: row.get(9)?,
                        video_count: row.get(10)?,
                        total_size: row.get(11)?,
                        indexed_count: row.get(12)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(infos)
        })
    }

    pub fn delete(&self, id: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_source WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        })
    }

    pub fn set_status(&self, id: &str, status: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_source SET status = ?1 WHERE id = ?2",
                rusqlite::params![status, id],
            )?;
            Ok(())
        })
    }

    fn read_source(row: &rusqlite::Row) -> rusqlite::Result<MediaSource> {
        Ok(MediaSource {
            id: row.get(0)?,
            root_path: row.get(1)?,
            volume_id: row.get(2)?,
            display_name: row.get(3)?,
            source_type: row.get(4)?,
            status: row.get(5)?,
            created_at: row.get(6)?,
            last_scan_at: row.get(7)?,
            enabled: row
                .get::<_, Option<i64>>(8)?
                .map(|v| v != 0)
                .unwrap_or(true),
        })
    }
}

/// Repository for the AI model registry
pub struct AiModelRepository<'a> {
    db: &'a Database,
}

impl<'a> AiModelRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Insert or update a model record. Existing `created_at` is preserved.
    pub fn upsert(&self, model: &AiModel) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT INTO ai_model
                   (id, model_name, model_version, embedding_dim, preprocessing_version,
                    model_path, checksum, status, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                   ON CONFLICT(id) DO UPDATE SET
                       model_name = excluded.model_name,
                       model_version = excluded.model_version,
                       embedding_dim = excluded.embedding_dim,
                       preprocessing_version = excluded.preprocessing_version,
                       model_path = excluded.model_path,
                       checksum = excluded.checksum,
                       status = excluded.status"#,
                rusqlite::params![
                    model.id,
                    model.model_name,
                    model.model_version,
                    model.embedding_dim,
                    model.preprocessing_version,
                    model.model_path,
                    model.checksum,
                    model.status,
                    model.created_at
                ],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<AiModel>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM ai_model WHERE id = ?1")?;
            let model = stmt
                .query_row(rusqlite::params![id], |row| Self::read_model(row))
                .ok();
            Ok(model)
        })
    }

    pub fn list(&self) -> Result<Vec<AiModel>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM ai_model ORDER BY created_at")?;
            let models = stmt
                .query_map([], |row| Self::read_model(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(models)
        })
    }

    fn read_model(row: &rusqlite::Row) -> rusqlite::Result<AiModel> {
        Ok(AiModel {
            id: row.get(0)?,
            model_name: row.get(1)?,
            model_version: row.get(2)?,
            embedding_dim: row.get(3)?,
            preprocessing_version: row.get(4)?,
            model_path: row.get(5)?,
            checksum: row.get(6)?,
            status: row.get(7)?,
            created_at: row.get(8)?,
        })
    }
}

/// Repository for media assets
pub struct MediaAssetRepository<'a> {
    db: &'a Database,
}

impl<'a> MediaAssetRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, asset: &MediaAsset) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT OR IGNORE INTO media_asset
                   (source_id, relative_path, filename, extension, media_type, file_size,
                    modified_at, captured_at, width, height, duration_ms, file_hash,
                    perceptual_hash, thumbnail_path, status, ai_indexed)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)"#,
                rusqlite::params![
                    asset.source_id,
                    asset.relative_path,
                    asset.filename,
                    asset.extension,
                    asset.media_type,
                    asset.file_size,
                    asset.modified_at,
                    asset.captured_at,
                    asset.width,
                    asset.height,
                    asset.duration_ms,
                    asset.file_hash,
                    asset.perceptual_hash,
                    asset.thumbnail_path,
                    asset.status,
                    asset.ai_indexed
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn insert_many(&self, assets: &[MediaAsset]) -> Result<i64, MediaMindError> {
        self.db.with_tx(|tx| {
            let mut stmt = tx.prepare(
                r#"INSERT OR IGNORE INTO media_asset
                   (source_id, relative_path, filename, extension, media_type, file_size,
                    modified_at, captured_at, width, height, duration_ms, file_hash,
                    perceptual_hash, thumbnail_path, status, ai_indexed)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)"#,
            )?;

            let mut total_inserted = 0i64;
            for asset in assets {
                let affected = stmt.execute(rusqlite::params![
                    asset.source_id,
                    asset.relative_path,
                    asset.filename,
                    asset.extension,
                    asset.media_type,
                    asset.file_size,
                    asset.modified_at,
                    asset.captured_at,
                    asset.width,
                    asset.height,
                    asset.duration_ms,
                    asset.file_hash,
                    asset.perceptual_hash,
                    asset.thumbnail_path,
                    asset.status,
                    asset.ai_indexed
                ])?;
                total_inserted += affected as i64;
            }
            Ok(total_inserted)
        })
    }

    pub fn get_many(&self, ids: &[i64]) -> Result<Vec<MediaAsset>, MediaMindError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        self.db.with_conn(|conn| {
            let placeholders = vec!["?"; ids.len()].join(", ");
            let sql = format!("SELECT * FROM media_asset WHERE id IN ({})", placeholders);
            let mut stmt = conn.prepare(&sql)?;
            let refs: Vec<&dyn rusqlite::ToSql> =
                ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
            let assets = stmt
                .query_map(rusqlite::params_from_iter(refs.iter()), |row| {
                    Self::read_asset(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    pub fn get(&self, id: i64) -> Result<Option<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM media_asset WHERE id = ?1")?;
            let asset = stmt
                .query_row(rusqlite::params![id], |row| Self::read_asset(row))
                .ok();
            Ok(asset)
        })
    }

    pub fn get_by_path(
        &self,
        source_id: &str,
        relative_path: &str,
    ) -> Result<Option<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM media_asset WHERE source_id = ?1 AND relative_path = ?2")?;
            let asset = stmt
                .query_row(rusqlite::params![source_id, relative_path], |row| {
                    Self::read_asset(row)
                })
                .ok();
            Ok(asset)
        })
    }

    /// List every asset for a source regardless of `status`, including offline
    /// rows. The scanner needs this so a file that reappears after being
    /// offline can be revived instead of re-inserted (which would be a no-op
    /// under the `UNIQUE(source_id, relative_path)` constraint).
    pub fn list_all(&self, source_id: &str) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM media_asset WHERE source_id = ?1")?;
            let assets = stmt
                .query_map(rusqlite::params![source_id], |row| Self::read_asset(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    /// Record that an existing asset's file changed on disk: refresh size,
    /// mtime and content hash, and invalidate everything derived from the old
    /// content (thumbnail + AI index + status) so the next indexing pass
    /// regenerates it. Old embeddings/frames are removed by the caller because
    /// they live in other repositories.
    pub fn apply_file_change(
        &self,
        id: i64,
        file_size: i64,
        modified_at: i64,
        file_hash: Option<&str>,
    ) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"UPDATE media_asset SET file_size = ?2, modified_at = ?3, file_hash = ?4,
                   thumbnail_path = NULL, ai_indexed = 0, status = 'active' WHERE id = ?1"#,
                rusqlite::params![id, file_size, modified_at, file_hash],
            )?;
            Ok(())
        })
    }

    /// Revive an offline asset whose file is present again. Keeps size/mtime
    /// fresh but otherwise leaves derived data untouched unless it truly
    /// changed (the caller only calls this for unchanged files).
    pub fn set_status(&self, id: i64, status: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET status = ?2 WHERE id = ?1",
                rusqlite::params![id, status],
            )?;
            Ok(())
        })
    }

    pub fn update(&self, asset: &MediaAsset) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"UPDATE media_asset SET file_size=?2, modified_at=?3, captured_at=?4,
                   width=?5, height=?6, duration_ms=?7, file_hash=?8, perceptual_hash=?9,
                   thumbnail_path=?10, status=?11, ai_indexed=?12 WHERE id=?1"#,
                rusqlite::params![
                    asset.id,
                    asset.file_size,
                    asset.modified_at,
                    asset.captured_at,
                    asset.width,
                    asset.height,
                    asset.duration_ms,
                    asset.file_hash,
                    asset.perceptual_hash,
                    asset.thumbnail_path,
                    asset.status,
                    asset.ai_indexed
                ],
            )?;
            Ok(())
        })
    }

    pub fn set_thumbnail(&self, id: i64, path: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET thumbnail_path = ?1 WHERE id = ?2",
                rusqlite::params![path, id],
            )?;
            Ok(())
        })
    }

    pub fn set_ai_indexed(&self, id: i64, indexed: bool) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET ai_indexed = ?1 WHERE id = ?2",
                rusqlite::params![indexed, id],
            )?;
            Ok(())
        })
    }

    /// Update only video duration / dimensions. Targeted so a concurrent
    /// thumbnail task writing `thumbnail_path` is not clobbered by a full-row
    /// update read earlier.
    pub fn update_video_metadata(
        &self,
        id: i64,
        duration_ms: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET duration_ms = ?1, width = ?2, height = ?3 WHERE id = ?4",
                rusqlite::params![duration_ms, width, height, id],
            )?;
            Ok(())
        })
    }

    pub fn list(
        &self,
        source_id: Option<&str>,
        media_type: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from("SELECT * FROM media_asset WHERE status = 'active'");
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

            if let Some(sid) = source_id {
                sql.push_str(" AND source_id = ?");
                params.push(Box::new(sid.to_string()));
            } else {
                // No explicit source selected: skip disabled sources.
                sql.push_str(" AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)");
            }
            if let Some(mt) = media_type {
                sql.push_str(" AND media_type = ?");
                params.push(Box::new(mt.to_string()));
            }
            sql.push_str(" ORDER BY COALESCE(captured_at, modified_at) DESC LIMIT ? OFFSET ?");

            let limit_param: Box<dyn rusqlite::ToSql> = Box::new(limit);
            let offset_param: Box<dyn rusqlite::ToSql> = Box::new(offset);
            let all_params: Vec<&dyn rusqlite::ToSql> = params
                .iter()
                .map(|b| b.as_ref())
                .chain(std::iter::once(limit_param.as_ref()))
                .chain(std::iter::once(offset_param.as_ref()))
                .collect();
            let mut stmt = conn.prepare(&sql)?;
            let assets = stmt
                .query_map(rusqlite::params_from_iter(all_params.iter()), |row| {
                    Self::read_asset(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    /// Filtered + sorted asset query used by the browser grid.
    ///
    /// `sort_by` is whitelisted; `sort_order` is `"asc"` or `"desc"`. `folder`
    /// is a prefix (a parent directory, native separators) — assets under it
    /// are returned. A stable `id` tie-breaker keeps pagination consistent.
    pub fn list_filtered(
        &self,
        source_id: Option<&str>,
        media_type: Option<&str>,
        folder: Option<&str>,
        has_face: Option<bool>,
        sort_by: &str,
        sort_order: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from("SELECT * FROM media_asset WHERE status = 'active'");
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

            if let Some(sid) = source_id {
                sql.push_str(" AND source_id = ?");
                params.push(Box::new(sid.to_string()));
            } else {
                // No explicit source selected: skip disabled sources.
                sql.push_str(" AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)");
            }
            if let Some(mt) = media_type {
                sql.push_str(" AND media_type = ?");
                params.push(Box::new(mt.to_string()));
            }
            if let Some(folder) = folder.filter(|f| !f.is_empty()) {
                let prefix = format!("{}{}", folder, std::path::MAIN_SEPARATOR);
                sql.push_str(" AND substr(relative_path, 1, ?) = ?");
                params.push(Box::new(prefix.chars().count() as i64));
                params.push(Box::new(prefix));
            }
            match has_face {
                Some(true) => sql.push_str(
                    " AND EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = media_asset.id AND f.ignored = 0)",
                ),
                Some(false) => sql.push_str(
                    " AND NOT EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = media_asset.id AND f.ignored = 0)",
                ),
                None => {}
            }

            let dir = if sort_order.eq_ignore_ascii_case("asc") {
                "ASC"
            } else {
                "DESC"
            };
            let column = match sort_by {
                "modified" => "modified_at",
                "imported" => "id",
                "name" => "filename COLLATE NOCASE",
                "size" => "file_size",
                "folder" => "relative_path COLLATE NOCASE",
                _ => "COALESCE(captured_at, modified_at)",
            };
            sql.push_str(&format!(
                " ORDER BY {} {}, id {} LIMIT ? OFFSET ?",
                column, dir, dir
            ));

            let limit_param: Box<dyn rusqlite::ToSql> = Box::new(limit);
            let offset_param: Box<dyn rusqlite::ToSql> = Box::new(offset);
            let all_params: Vec<&dyn rusqlite::ToSql> = params
                .iter()
                .map(|b| b.as_ref())
                .chain(std::iter::once(limit_param.as_ref()))
                .chain(std::iter::once(offset_param.as_ref()))
                .collect();
            let mut stmt = conn.prepare(&sql)?;
            let assets = stmt
                .query_map(rusqlite::params_from_iter(all_params.iter()), |row| {
                    Self::read_asset(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    /// Count active assets with the same filters as [`list_filtered`].
    pub fn count_query(
        &self,
        source_id: Option<&str>,
        media_type: Option<&str>,
        folder: Option<&str>,
        has_face: Option<bool>,
    ) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from("SELECT COUNT(*) FROM media_asset WHERE status = 'active'");
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
            if let Some(sid) = source_id {
                sql.push_str(" AND source_id = ?");
                params.push(Box::new(sid.to_string()));
            }
            if let Some(mt) = media_type {
                sql.push_str(" AND media_type = ?");
                params.push(Box::new(mt.to_string()));
            }
            if let Some(folder) = folder.filter(|f| !f.is_empty()) {
                let prefix = format!("{}{}", folder, std::path::MAIN_SEPARATOR);
                sql.push_str(" AND substr(relative_path, 1, ?) = ?");
                params.push(Box::new(prefix.chars().count() as i64));
                params.push(Box::new(prefix));
            }
            match has_face {
                Some(true) => sql.push_str(
                    " AND EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = media_asset.id AND f.ignored = 0)",
                ),
                Some(false) => sql.push_str(
                    " AND NOT EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = media_asset.id AND f.ignored = 0)",
                ),
                None => {}
            }
            let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|b| b.as_ref()).collect();
            let count: i64 =
                conn.query_row(&sql, rusqlite::params_from_iter(refs.iter()), |row| {
                    row.get(0)
                })?;
            Ok(count)
        })
    }

    /// Distinct parent folders (relative to the source root) with asset counts,
    /// for the folder filter. Empty path means files at the root.
    pub fn list_folders(
        &self,
        source_id: Option<&str>,
    ) -> Result<Vec<(String, i64)>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql =
                String::from("SELECT relative_path FROM media_asset WHERE status = 'active'");
            if source_id.is_some() {
                sql.push_str(" AND source_id = ?");
            } else {
                sql.push_str(" AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)");
            }
            let mut stmt = conn.prepare(&sql)?;
            let mut counts: std::collections::HashMap<String, i64> =
                std::collections::HashMap::new();

            let map_row = |row: &rusqlite::Row| -> rusqlite::Result<String> { row.get(0) };
            let rows: Vec<String> = if let Some(sid) = source_id {
                stmt.query_map(rusqlite::params![sid], map_row)?
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                stmt.query_map([], map_row)?
                    .collect::<Result<Vec<_>, _>>()?
            };

            for rel in rows {
                let parent = std::path::Path::new(&rel)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                *counts.entry(parent).or_insert(0) += 1;
            }

            let mut folders: Vec<(String, i64)> = counts.into_iter().collect();
            folders.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
            Ok(folders)
        })
    }

    pub fn count(&self, source_id: Option<&str>) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = if let Some(sid) = source_id {
                conn.query_row(
                    "SELECT COUNT(*) FROM media_asset WHERE source_id = ?1",
                    rusqlite::params![sid],
                    |row| row.get(0),
                )?
            } else {
                conn.query_row("SELECT COUNT(*) FROM media_asset", [], |row| row.get(0))?
            };
            Ok(count)
        })
    }

    /// Count active assets, optionally filtered by source and media type. Used
    /// by the paginated grid to know the total length and when to stop paging.
    pub fn count_filtered(
        &self,
        source_id: Option<&str>,
        media_type: Option<&str>,
    ) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from("SELECT COUNT(*) FROM media_asset WHERE status = 'active'");
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
            if let Some(sid) = source_id {
                sql.push_str(" AND source_id = ?");
                params.push(Box::new(sid.to_string()));
            }
            if let Some(mt) = media_type {
                sql.push_str(" AND media_type = ?");
                params.push(Box::new(mt.to_string()));
            }
            let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|b| b.as_ref()).collect();
            let count: i64 =
                conn.query_row(&sql, rusqlite::params_from_iter(refs.iter()), |row| {
                    row.get(0)
                })?;
            Ok(count)
        })
    }

    pub fn count_unindexed(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_asset WHERE ai_indexed = 0 AND status = 'active'",
                [],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn get_unindexed(&self, limit: i64) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT * FROM media_asset \
                 WHERE ai_indexed = 0 AND status = 'active' \
                   AND source_id IN (SELECT id FROM media_source WHERE enabled = 1) \
                 LIMIT ?1",
            )?;
            let assets = stmt
                .query_map(rusqlite::params![limit], |row| Self::read_asset(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    pub fn get_unindexed_by_source(
        &self,
        source_id: &str,
        limit: i64,
    ) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT * FROM media_asset \
                 WHERE ai_indexed = 0 AND status = 'active' AND source_id = ?1 \
                 LIMIT ?2",
            )?;
            let assets = stmt
                .query_map(rusqlite::params![source_id, limit], |row| {
                    Self::read_asset(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    pub fn delete_by_source(&self, source_id: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_asset WHERE source_id = ?1",
                rusqlite::params![source_id],
            )?;
            Ok(())
        })
    }

    /// Delete several assets in one statement. Derived rows (frames,
    /// embeddings, collection items) are removed by the schema's cascades.
    pub fn delete_by_ids(&self, ids: &[i64]) -> Result<usize, MediaMindError> {
        if ids.is_empty() {
            return Ok(0);
        }
        self.db.with_conn(|conn| {
            let placeholders = vec!["?"; ids.len()].join(",");
            let sql = format!("DELETE FROM media_asset WHERE id IN ({})", placeholders);
            let affected = conn.execute(&sql, rusqlite::params_from_iter(ids.iter()))?;
            Ok(affected)
        })
    }

    pub fn mark_offline(&self, source_id: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET status = 'offline' WHERE source_id = ?1",
                rusqlite::params![source_id],
            )?;
            Ok(())
        })
    }

    pub fn mark_online(&self, source_id: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET status = 'active' WHERE source_id = ?1",
                rusqlite::params![source_id],
            )?;
            Ok(())
        })
    }

    /// Find duplicate files by hash
    pub fn find_duplicates(&self) -> Result<Vec<Vec<MediaAsset>>, MediaMindError> {
        self.db.with_conn(|conn| {
            // Select the hash itself — `SELECT m1.*` would return the id in
            // column 0 and the lookup below would never match any group.
            let mut stmt = conn.prepare(
                r#"SELECT file_hash FROM media_asset
                   WHERE file_hash IS NOT NULL AND file_hash != '' AND status = 'active'
                   GROUP BY file_hash
                   HAVING COUNT(*) > 1"#,
            )?;
            let groups: Vec<String> = stmt
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;

            let mut result = Vec::new();
            for hash in groups {
                let mut group_stmt = conn.prepare(
                    "SELECT * FROM media_asset WHERE file_hash = ?1 AND status = 'active'",
                )?;
                let assets = group_stmt
                    .query_map(rusqlite::params![hash], |row| Self::read_asset(row))?
                    .collect::<Result<Vec<_>, _>>()?;
                if assets.len() > 1 {
                    result.push(assets);
                }
            }
            Ok(result)
        })
    }

    fn read_asset(row: &rusqlite::Row) -> rusqlite::Result<MediaAsset> {
        Ok(MediaAsset {
            id: row.get(0)?,
            source_id: row.get(1)?,
            relative_path: row.get(2)?,
            filename: row.get(3)?,
            extension: row.get(4)?,
            media_type: row.get(5)?,
            file_size: row.get(6)?,
            modified_at: row.get(7)?,
            captured_at: row.get(8)?,
            width: row.get(9)?,
            height: row.get(10)?,
            duration_ms: row.get(11)?,
            file_hash: row.get(12)?,
            perceptual_hash: row.get(13)?,
            thumbnail_path: row.get(14)?,
            status: row.get(15)?,
            ai_indexed: row.get(16)?,
        })
    }

    /// Distinct assets that contain at least one non-ignored face of `person`.
    pub fn list_by_person(
        &self,
        person_id: i64,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<MediaAsset>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT a.* FROM media_asset a
                 WHERE a.status = 'active' AND EXISTS (
                     SELECT 1 FROM media_face f
                     WHERE f.asset_id = a.id AND f.person_id = ?1 AND f.ignored = 0
                 )
                 ORDER BY COALESCE(a.captured_at, a.modified_at) DESC, a.id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let assets = stmt
                .query_map(
                    rusqlite::params![person_id, limit, offset],
                    Self::read_asset,
                )?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(assets)
        })
    }

    pub fn count_by_person(&self, person_id: i64) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_asset a
                 WHERE a.status = 'active' AND EXISTS (
                     SELECT 1 FROM media_face f
                     WHERE f.asset_id = a.id AND f.person_id = ?1 AND f.ignored = 0
                 )",
                rusqlite::params![person_id],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }
}

/// Repository for user-editable asset tags
///
/// Uses the existing normalised `tag` / `asset_tag` tables (tag names are
/// unique, `asset_tag` links asset -> tag). This keeps tag names deduplicated
/// across the library.
pub struct TagRepository<'a> {
    db: &'a Database,
}

impl<'a> TagRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn get(&self, asset_id: i64) -> Result<Vec<String>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.name FROM tag t
                   JOIN asset_tag a ON a.tag_id = t.id
                  WHERE a.asset_id = ?1
                  ORDER BY t.name",
            )?;
            let tags = stmt
                .query_map(rusqlite::params![asset_id], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tags)
        })
    }

    /// Batch-load tag names for many assets, so search scoring does not do one
    /// query per candidate.
    pub fn names_by_assets(
        &self,
        asset_ids: &[i64],
    ) -> Result<std::collections::HashMap<i64, Vec<String>>, MediaMindError> {
        if asset_ids.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        self.db.with_conn(|conn| {
            let placeholders = std::iter::repeat("?")
                .take(asset_ids.len())
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT a.asset_id, t.name FROM asset_tag a
                   JOIN tag t ON t.id = a.tag_id
                  WHERE a.asset_id IN ({})
                  ORDER BY t.name",
                placeholders
            );
            let mut stmt = conn.prepare(&sql)?;
            let params: Vec<&dyn rusqlite::ToSql> = asset_ids
                .iter()
                .map(|id| id as &dyn rusqlite::ToSql)
                .collect();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params.iter()), |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let mut map: std::collections::HashMap<i64, Vec<String>> =
                std::collections::HashMap::new();
            for (id, name) in rows {
                map.entry(id).or_default().push(name);
            }
            Ok(map)
        })
    }

    /// Replace all tags for an asset. Blank tags are dropped; tag names are
    /// inserted once (`INSERT OR IGNORE`) so they stay deduplicated globally.
    pub fn set(&self, asset_id: i64, tags: &[String]) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM asset_tag WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            let mut upsert_tag = tx.prepare("INSERT OR IGNORE INTO tag (name) VALUES (?1)")?;
            let mut link = tx.prepare(
                "INSERT OR IGNORE INTO asset_tag (asset_id, tag_id)
                 SELECT ?1, id FROM tag WHERE name = ?2",
            )?;
            for tag in tags {
                let trimmed = tag.trim();
                if trimmed.is_empty() {
                    continue;
                }
                upsert_tag.execute(rusqlite::params![trimmed])?;
                link.execute(rusqlite::params![asset_id, trimmed])?;
            }
            Ok(())
        })
    }

    /// Like `get`, but reports each tag's source so the UI can render AI badges.
    pub fn get_with_source(&self, asset_id: i64) -> Result<Vec<AssetTag>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.name, atg.source FROM asset_tag atg
                   JOIN tag t ON t.id = atg.tag_id
                  WHERE atg.asset_id = ?1
                  ORDER BY atg.source, t.name",
            )?;
            let tags = stmt
                .query_map(rusqlite::params![asset_id], |row| {
                    Ok(AssetTag {
                        name: row.get(0)?,
                        source: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tags)
        })
    }

    /// Replace only the user-edited (manual) tags, preserving AI-generated
    /// ones. This keeps the "add a tag" input from wiping auto-tags.
    pub fn set_manual(&self, asset_id: i64, tags: &[String]) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM asset_tag WHERE asset_id = ?1 AND source = 'manual'",
                rusqlite::params![asset_id],
            )?;
            for tag in tags {
                let trimmed = tag.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let tag_id = Self::ensure_tag_id(tx, trimmed)?;
                tx.execute(
                    "INSERT OR IGNORE INTO asset_tag (asset_id, tag_id, source)
                     VALUES (?1, ?2, 'manual')",
                    rusqlite::params![asset_id, tag_id],
                )?;
            }
            Ok(())
        })
    }

    /// Remove one tag link (either source) so the user can delete an AI tag
    /// they disagree with.
    pub fn remove_tag(&self, asset_id: i64, name: &str) -> Result<(), MediaMindError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM asset_tag
                  WHERE asset_id = ?1
                    AND tag_id = (SELECT id FROM tag WHERE name = ?2)",
                rusqlite::params![asset_id, trimmed],
            )?;
            Ok(())
        })
    }

    /// Replace the AI-generated tags for one asset. Manual tags are untouched.
    pub fn replace_auto(&self, asset_id: i64, names: &[String]) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM asset_tag WHERE asset_id = ?1 AND source = 'ai'",
                rusqlite::params![asset_id],
            )?;
            for name in names {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let tag_id = Self::ensure_tag_id(tx, trimmed)?;
                tx.execute(
                    "INSERT OR IGNORE INTO asset_tag (asset_id, tag_id, source)
                     VALUES (?1, ?2, 'ai')",
                    rusqlite::params![asset_id, tag_id],
                )?;
            }
            Ok(())
        })
    }

    /// Drop every AI tag link, used before a forced re-tag.
    pub fn clear_auto(&self) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM asset_tag WHERE source = 'ai'", [])?;
            Ok(())
        })
    }

    /// Assets that already have at least one AI tag (skipping candidates for a
    /// non-forced run).
    pub fn auto_tagged_asset_ids(&self) -> Result<std::collections::HashSet<i64>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT DISTINCT asset_id FROM asset_tag WHERE source = 'ai'")?;
            let ids = stmt
                .query_map([], |row| row.get::<_, i64>(0))?
                .collect::<Result<std::collections::HashSet<_>, _>>()?;
            Ok(ids)
        })
    }

    fn ensure_tag_id(conn: &rusqlite::Connection, name: &str) -> rusqlite::Result<i64> {
        conn.execute("INSERT OR IGNORE INTO tag (name) VALUES (?1)", [name])?;
        conn.query_row("SELECT id FROM tag WHERE name = ?1", [name], |row| {
            row.get(0)
        })
    }
}

/// Repository for embeddings
pub struct EmbeddingRepository<'a> {
    db: &'a Database,
}

impl<'a> EmbeddingRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, emb: &MediaEmbedding) -> Result<i64, MediaMindError> {
        let vector_bytes = serialize_vector(&emb.vector);
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO media_embedding (asset_id, frame_id, model_id, vector) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![emb.asset_id, emb.frame_id, emb.model_id, vector_bytes],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn get_by_asset(&self, asset_id: i64) -> Result<Vec<MediaEmbedding>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, asset_id, frame_id, model_id, vector FROM media_embedding WHERE asset_id = ?1",
            )?;
            let embeddings = stmt
                .query_map(rusqlite::params![asset_id], |row| {
                    let vector_bytes: Vec<u8> = row.get(4)?;
                    Ok(MediaEmbedding {
                        id: row.get(0)?,
                        asset_id: row.get(1)?,
                        frame_id: row.get(2)?,
                        model_id: row.get(3)?,
                        vector: deserialize_vector(&vector_bytes),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(embeddings)
        })
    }

    pub fn delete_by_asset(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_embedding WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }
}

/// Repository for frames
pub struct FrameRepository<'a> {
    db: &'a Database,
}

impl<'a> FrameRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, frame: &MediaFrame) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO media_frame (asset_id, timestamp_ms, thumbnail_path) VALUES (?1, ?2, ?3)",
                rusqlite::params![frame.asset_id, frame.timestamp_ms, frame.thumbnail_path],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn insert_many(
        &self,
        asset_id: i64,
        frames: &[(i64, Option<String>)],
    ) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            let mut stmt = tx.prepare(
                "INSERT INTO media_frame (asset_id, timestamp_ms, thumbnail_path) VALUES (?1, ?2, ?3)",
            )?;
            for (ts, thumb) in frames {
                stmt.execute(rusqlite::params![asset_id, ts, thumb])?;
            }
            Ok(())
        })
    }

    pub fn get(&self, frame_id: i64) -> Result<Option<MediaFrame>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM media_frame WHERE id = ?1")?;
            let frame = stmt
                .query_row(rusqlite::params![frame_id], |row| {
                    Ok(MediaFrame {
                        id: row.get(0)?,
                        asset_id: row.get(1)?,
                        timestamp_ms: row.get(2)?,
                        thumbnail_path: row.get(3)?,
                    })
                })
                .ok();
            Ok(frame)
        })
    }

    pub fn get_by_asset(&self, asset_id: i64) -> Result<Vec<MediaFrame>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM media_frame WHERE asset_id = ?1 ORDER BY timestamp_ms")?;
            let frames = stmt
                .query_map(rusqlite::params![asset_id], |row| {
                    Ok(MediaFrame {
                        id: row.get(0)?,
                        asset_id: row.get(1)?,
                        timestamp_ms: row.get(2)?,
                        thumbnail_path: row.get(3)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(frames)
        })
    }

    pub fn delete_by_asset(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_frame WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }
}

/// Repository for tasks
pub struct TaskRepository<'a> {
    db: &'a Database,
}

impl<'a> TaskRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn create(
        &self,
        task_type: &str,
        asset_id: Option<i64>,
        source_id: Option<&str>,
    ) -> Result<i64, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT INTO media_task (asset_id, source_id, task_type, status, created_at, updated_at)
                   VALUES (?1, ?2, ?3, 'pending', ?4, ?4)"#,
                rusqlite::params![asset_id, source_id, task_type, now],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn get_next(
        &self,
        task_type: Option<&str>,
        limit: i64,
    ) -> Result<Vec<MediaTask>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from(
                "SELECT * FROM media_task WHERE status = 'pending' AND retry_count < max_retries \
                 AND (asset_id IS NULL OR EXISTS (SELECT 1 FROM media_asset a \
                      JOIN media_source s ON s.id = a.source_id \
                      WHERE a.id = media_task.asset_id AND s.enabled = 1))",
            );
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

            if let Some(tt) = task_type {
                sql.push_str(" AND task_type = ?");
                params.push(Box::new(tt.to_string()));
            }
            sql.push_str(" ORDER BY created_at ASC LIMIT ?");

            let limit_param: Box<dyn rusqlite::ToSql> = Box::new(limit);
            let all_params: Vec<&dyn rusqlite::ToSql> = params
                .iter()
                .map(|b| b.as_ref())
                .chain(std::iter::once(limit_param.as_ref()))
                .collect();
            let mut stmt = conn.prepare(&sql)?;
            let tasks = stmt
                .query_map(rusqlite::params_from_iter(all_params.iter()), |row| {
                    Self::read_task(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tasks)
        })
    }

    /// Fetch pending tasks while excluding one or more task types. Used by the
    /// engine so an individually paused stage does not block the other stages.
    pub fn get_next_excluding(
        &self,
        exclude_types: &[String],
        limit: i64,
    ) -> Result<Vec<MediaTask>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut sql = String::from(
                "SELECT * FROM media_task WHERE status = 'pending' AND retry_count < max_retries \
                 AND (asset_id IS NULL OR EXISTS (SELECT 1 FROM media_asset a \
                      JOIN media_source s ON s.id = a.source_id \
                      WHERE a.id = media_task.asset_id AND s.enabled = 1))",
            );
            if !exclude_types.is_empty() {
                let placeholders = vec!["?"; exclude_types.len()].join(", ");
                sql.push_str(&format!(" AND task_type NOT IN ({})", placeholders));
            }
            sql.push_str(" ORDER BY created_at ASC LIMIT ?");

            let mut params: Vec<Box<dyn rusqlite::ToSql>> = exclude_types
                .iter()
                .map(|t| Box::new(t.clone()) as Box<dyn rusqlite::ToSql>)
                .collect();
            params.push(Box::new(limit));
            let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|b| b.as_ref()).collect();
            let mut stmt = conn.prepare(&sql)?;
            let tasks = stmt
                .query_map(rusqlite::params_from_iter(refs.iter()), |row| {
                    Self::read_task(row)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tasks)
        })
    }

    /// Atomically claim the next pending task.
    ///
    /// The select + `running` update run in one transaction, so the main worker
    /// and the dedicated frame-extraction worker can never claim the same row.
    pub fn claim_next(
        &self,
        only_type: Option<&str>,
        exclude_types: &[String],
    ) -> Result<Option<MediaTask>, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_tx(|tx| {
            let mut sql = String::from(
                "SELECT * FROM media_task WHERE status = 'pending' AND retry_count < max_retries \
                 AND (asset_id IS NULL OR EXISTS (SELECT 1 FROM media_asset a \
                      JOIN media_source s ON s.id = a.source_id \
                      WHERE a.id = media_task.asset_id AND s.enabled = 1))",
            );
            let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

            if let Some(tt) = only_type {
                sql.push_str(" AND task_type = ?");
                params.push(Box::new(tt.to_string()));
            }
            if !exclude_types.is_empty() {
                let placeholders = vec!["?"; exclude_types.len()].join(", ");
                sql.push_str(&format!(" AND task_type NOT IN ({})", placeholders));
                for t in exclude_types {
                    params.push(Box::new(t.clone()));
                }
            }
            sql.push_str(" ORDER BY created_at ASC, id ASC LIMIT 1");

            let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|b| b.as_ref()).collect();
            let task = {
                let mut stmt = tx.prepare(&sql)?;
                stmt.query_row(rusqlite::params_from_iter(refs.iter()), |row| {
                    Self::read_task(row)
                })
                .ok()
            };

            if let Some(task) = &task {
                if let Some(id) = task.id {
                    tx.execute(
                        "UPDATE media_task SET status = 'running', updated_at = ?1 WHERE id = ?2",
                        rusqlite::params![now, id],
                    )?;
                }
            }
            Ok(task)
        })
    }

    pub fn update_status(
        &self,
        id: i64,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_task SET status = ?1, error_message = ?2, updated_at = ?3 WHERE id = ?4",
                rusqlite::params![status, error, now, id],
            )?;
            Ok(())
        })
    }

    pub fn set_progress(&self, id: i64, progress: f64) -> Result<(), MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_task SET progress = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![progress, now, id],
            )?;
            Ok(())
        })
    }

    pub fn increment_retry(&self, id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_task SET retry_count = retry_count + 1, status = 'pending' WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        })
    }

    pub fn count_by_status(&self, status: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_task WHERE status = ?1",
                rusqlite::params![status],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    /// Pending + running tasks of one type. Used to decide when a batch stage
    /// (e.g. face detection) has drained so the next stage can start.
    pub fn count_active_by_type(&self, task_type: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_task
                 WHERE task_type = ?1 AND status IN ('pending', 'running')",
                rusqlite::params![task_type],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn queue_count(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_task WHERE status IN ('pending', 'running')",
                [],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn delete_completed(&self) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM media_task WHERE status = 'completed'", [])?;
            Ok(())
        })
    }

    /// Delete all pending tasks (used by "cancel"). Completed work and the
    /// resulting assets/indexes are left untouched, so cancelling a queue never
    /// destroys data that was already indexed.
    /// Delete one task row. Used when its asset/source disappeared, so
    /// retrying it forever would only add noise to the failure list.
    pub fn delete(&self, id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_task WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        })
    }

    /// Remove queued and failed tasks for assets that are no longer on disk.
    /// Called after a scan marks files offline so deleted folders do not keep
    /// showing "failed" rows in the task panel.
    pub fn delete_open_for_assets(&self, asset_ids: &[i64]) -> Result<usize, MediaMindError> {
        if asset_ids.is_empty() {
            return Ok(0);
        }
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "DELETE FROM media_task
                  WHERE asset_id = ?1 AND status IN ('pending', 'running', 'failed')",
            )?;
            let mut total = 0usize;
            for id in asset_ids {
                total += stmt.execute(rusqlite::params![id])?;
            }
            Ok(total)
        })
    }

    /// Delete every task row for the given assets, whatever the status.
    ///
    /// Used when the assets themselves are removed (non-media files pruned by
    /// a scan): `media_task.asset_id` is ON DELETE SET NULL, so leaving rows
    /// behind would show asset-less failures in the Task Center.
    pub fn delete_all_for_assets(&self, asset_ids: &[i64]) -> Result<usize, MediaMindError> {
        if asset_ids.is_empty() {
            return Ok(0);
        }
        self.db.with_conn(|conn| {
            let placeholders = vec!["?"; asset_ids.len()].join(",");
            let sql = format!(
                "DELETE FROM media_task WHERE asset_id IN ({})",
                placeholders
            );
            let affected = conn.execute(&sql, rusqlite::params_from_iter(asset_ids.iter()))?;
            Ok(affected)
        })
    }

    pub fn delete_pending(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let affected = conn.execute("DELETE FROM media_task WHERE status = 'pending'", [])?;
            Ok(affected as i64)
        })
    }

    /// Delete every pending task belonging to a single source.
    ///
    /// Called when the user disables a source (or ejects its volume) so the
    /// queue does not keep trying to process files that are no longer
    /// available, producing endless failure rows.
    pub fn delete_pending_by_source(&self, source_id: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            // Match on the asset's source rather than task.source_id, because
            // face_detect tasks are created with a NULL source_id.
            let affected = conn.execute(
                "DELETE FROM media_task \
                  WHERE status = 'pending' \
                    AND asset_id IN (SELECT id FROM media_asset WHERE source_id = ?1)",
                rusqlite::params![source_id],
            )?;
            // Mark in-flight tasks as failed so the UI stops showing them as
            // "running". The worker will finish its current item but its
            // status update is a no-op on a row no longer `running`.
            let _ = conn.execute(
                "UPDATE media_task \
                    SET status = 'failed', error_message = 'Source disabled', updated_at = ?1 \
                  WHERE status = 'running' \
                    AND asset_id IN (SELECT id FROM media_asset WHERE source_id = ?2)",
                rusqlite::params![chrono::Utc::now().timestamp(), source_id],
            );
            Ok(affected as i64)
        })
    }

    /// Reset tasks left in `running` back to `pending`.
    ///
    /// Called on startup and when the engine (re)starts so that a crash or a
    /// mid-task shutdown does not strand work in a `running` state forever.
    ///
    /// Also drops any pending tasks whose source has since been disabled, so a
    /// volume the user took offline does not keep producing failure rows.
    pub fn reset_running(&self) -> Result<i64, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            let affected = conn.execute(
                "UPDATE media_task SET status = 'pending', updated_at = ?1 WHERE status = 'running'",
                rusqlite::params![now],
            )?;
            // Pending work for disabled sources is never going to be claimed;
            // remove it so the queue size and failure list stay accurate.
            // Match on the asset's source (not just task.source_id) because
            // face_detect tasks are created without a source_id.
            let _ = conn.execute(
                "DELETE FROM media_task \
                  WHERE status = 'pending' \
                    AND asset_id IN (SELECT a.id FROM media_asset a \
                                     JOIN media_source s ON s.id = a.source_id \
                                     WHERE s.enabled = 0)",
                [],
            );
            // Tasks stuck in `pending` with retry_count >= max_retries can
            // never be claimed (claim_next skips them). They were produced by
            // older "retry" code that incremented retry_count past the limit.
            // Move them back to `failed` so they surface in the failure list
            // instead of silently rotting in the queue.
            let _ = conn.execute(
                "UPDATE media_task \
                    SET status = 'failed', error_message = COALESCE(error_message, 'Retry limit reached'), \
                        updated_at = ?1 \
                  WHERE status = 'pending' AND retry_count >= max_retries",
                rusqlite::params![now],
            );
            Ok(affected as i64)
        })
    }

    /// Whether an active (pending/running) task already exists for an asset.
    /// Used to avoid queueing duplicate work on repeated "start indexing".
    pub fn active_exists(&self, asset_id: i64, task_type: &str) -> Result<bool, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_task
                 WHERE asset_id = ?1 AND task_type = ?2 AND status IN ('pending', 'running')",
                rusqlite::params![asset_id, task_type],
                |row| row.get(0),
            )?;
            Ok(count > 0)
        })
    }

    /// Delete every task (any status) for a given asset + type. Used before
    /// re-enqueueing in force mode so explicit "re-index" never duplicates.
    pub fn delete_by_asset_and_type(
        &self,
        asset_id: i64,
        task_type: &str,
    ) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let affected = conn.execute(
                "DELETE FROM media_task WHERE asset_id = ?1 AND task_type = ?2",
                rusqlite::params![asset_id, task_type],
            )?;
            Ok(affected as i64)
        })
    }

    /// Reset every `failed` row back to `pending`. Used by the Task Center's
    /// "retry all failed" action.
    ///
    /// `retry_count` is reset to 0 rather than incremented: this is an explicit
    /// user action, not an automatic retry loop, so the task gets a fresh
    /// `max_retries` budget. Incrementing here would permanently strand tasks
    /// in `pending` once `retry_count >= max_retries`, because `claim_next`
    /// refuses to pick them up.
    pub fn retry_all_failed(&self) -> Result<i64, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            let affected = conn.execute(
                "UPDATE media_task
                    SET status = 'pending', retry_count = 0,
                        error_message = NULL, updated_at = ?1
                  WHERE status = 'failed'",
                rusqlite::params![now],
            )?;
            Ok(affected as i64)
        })
    }

    /// Recent tasks ordered by id DESC (most recent first). Used by the Task
    /// Center to show the error message on failed rows.
    pub fn list_recent(&self, limit: i64) -> Result<Vec<MediaTask>, MediaMindError> {
        self.db.with_conn(|conn| {
            // Hide rows whose asset is gone: a removed folder must not keep
            // occupying the task list with permanent failures.
            let mut stmt = conn.prepare(
                "SELECT * FROM media_task t
                  WHERE (t.asset_id IS NULL
                     OR EXISTS (SELECT 1 FROM media_asset a WHERE a.id = t.asset_id
                                AND EXISTS (SELECT 1 FROM media_source s WHERE s.id = a.source_id AND s.enabled = 1)))
                  ORDER BY t.id DESC LIMIT ?1",
            )?;
            let tasks = stmt
                .query_map(rusqlite::params![limit], |row| Self::read_task(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tasks)
        })
    }

    /// Failed tasks with their asset filename, most-recent-first.
    ///
    /// Used by the Task Center's failure list: after an indexing run the user
    /// needs to see *which file* failed and *why*, not just a count.
    pub fn list_failed(
        &self,
        limit: i64,
    ) -> Result<Vec<(MediaTask, Option<String>)>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.asset_id, t.source_id, t.task_type, t.status,
                        t.retry_count, t.max_retries, t.error_message, t.progress,
                        t.payload, t.created_at, t.updated_at, a.filename
                   FROM media_task t
                   LEFT JOIN media_asset a ON a.id = t.asset_id
                  WHERE t.status = 'failed'
                    AND (t.asset_id IS NULL
                         OR EXISTS (SELECT 1 FROM media_source s WHERE s.id = a.source_id AND s.enabled = 1))
                  ORDER BY t.id DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map(rusqlite::params![limit], |row| {
                    Ok((Self::read_task(row)?, row.get::<_, Option<String>>(12)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    /// Dismiss a single failed task (delete the row so it no longer blocks retries).
    pub fn dismiss_failed_task(&self, task_id: i64) -> Result<bool, MediaMindError> {
        self.db.with_conn(|conn| {
            let affected = conn.execute(
                "DELETE FROM media_task WHERE id = ?1 AND status = 'failed'",
                rusqlite::params![task_id],
            )?;
            Ok(affected > 0)
        })
    }

    /// Retry a single failed task (reset it to pending).
    ///
    /// See `retry_all_failed` for why `retry_count` is reset rather than
    /// incremented.
    pub fn retry_failed_task(&self, task_id: i64) -> Result<bool, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            let affected = conn.execute(
                "UPDATE media_task
                    SET status = 'pending', retry_count = 0,
                        error_message = NULL, updated_at = ?1
                  WHERE id = ?2 AND status = 'failed'",
                rusqlite::params![now, task_id],
            )?;
            Ok(affected > 0)
        })
    }

    /// The single task currently marked `running`, if any. Cheaper than
    /// subscribing to the broadcast channel; useful when a fresh client wants
    /// to know what's in flight right now.
    pub fn current_running(&self) -> Result<Option<MediaTask>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT * FROM media_task
                  WHERE status = 'running'
                    AND (asset_id IS NULL
                         OR EXISTS (SELECT 1 FROM media_asset a
                                    JOIN media_source s ON s.id = a.source_id
                                    WHERE a.id = media_task.asset_id AND s.enabled = 1))
                  ORDER BY id DESC LIMIT 1",
            )?;
            let task = stmt.query_row([], |row| Self::read_task(row)).ok();
            Ok(task)
        })
    }

    /// The latest task of each type for one asset. Used by the asset detail
    /// panel to show per-stage status (queued / running / done / failed) and
    /// the error message when a stage failed.
    pub fn latest_by_type_for_asset(
        &self,
        asset_id: i64,
    ) -> Result<Vec<MediaTask>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT * FROM media_task
                  WHERE id IN (
                      SELECT MAX(id) FROM media_task WHERE asset_id = ?1 GROUP BY task_type
                  )
                  ORDER BY task_type",
            )?;
            let tasks = stmt
                .query_map(rusqlite::params![asset_id], |row| Self::read_task(row))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(tasks)
        })
    }

    fn read_task(row: &rusqlite::Row) -> rusqlite::Result<MediaTask> {
        Ok(MediaTask {
            id: row.get(0)?,
            asset_id: row.get(1)?,
            source_id: row.get(2)?,
            task_type: row.get(3)?,
            status: row.get(4)?,
            retry_count: row.get(5)?,
            max_retries: row.get(6)?,
            error_message: row.get(7)?,
            progress: row.get(8)?,
            payload: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    }
}

/// Repository for collections
pub struct CollectionRepository<'a> {
    db: &'a Database,
}

impl<'a> CollectionRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn create(
        &self,
        name: &str,
        description: Option<&str>,
    ) -> Result<Collection, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        let id = uuid::Uuid::new_v4().to_string();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO collection (id, name, description, created_at) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, name, description, now],
            )?;
            Ok(())
        })?;
        Ok(Collection {
            id,
            name: name.to_string(),
            description: description.map(|d| d.to_string()),
            created_at: now,
        })
    }

    pub fn list(&self) -> Result<Vec<Collection>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM collection ORDER BY created_at DESC")?;
            let collections = stmt
                .query_map([], |row| {
                    Ok(Collection {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        created_at: row.get(3)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(collections)
        })
    }

    pub fn add_item(&self, collection_id: &str, asset_id: i64) -> Result<(), MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO collection_item (collection_id, asset_id, added_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![collection_id, asset_id, now],
            )?;
            Ok(())
        })
    }

    pub fn remove_item(&self, collection_id: &str, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM collection_item WHERE collection_id = ?1 AND asset_id = ?2",
                rusqlite::params![collection_id, asset_id],
            )?;
            Ok(())
        })
    }

    pub fn get_items(&self, collection_id: &str) -> Result<Vec<i64>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT asset_id FROM collection_item WHERE collection_id = ?1")?;
            let ids = stmt
                .query_map(rusqlite::params![collection_id], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }

    pub fn item_count(&self, collection_id: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM collection_item WHERE collection_id = ?1",
                rusqlite::params![collection_id],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn delete(&self, collection_id: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM collection WHERE id = ?1",
                rusqlite::params![collection_id],
            )?;
            Ok(())
        })
    }

    pub fn rename(&self, collection_id: &str, name: &str) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE collection SET name = ?2 WHERE id = ?1",
                rusqlite::params![collection_id, name],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, collection_id: &str) -> Result<Option<Collection>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT * FROM collection WHERE id = ?1")?;
            let col = stmt
                .query_row(rusqlite::params![collection_id], |row| {
                    Ok(Collection {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        created_at: row.get(3)?,
                    })
                })
                .ok();
            Ok(col)
        })
    }
}

/// A SQL parameter produced from smart-collection rules.
#[derive(Debug, Clone, PartialEq)]
pub enum RuleValue {
    Text(String),
    Int(i64),
}

impl rusqlite::ToSql for RuleValue {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        match self {
            RuleValue::Text(value) => value.to_sql(),
            RuleValue::Int(value) => value.to_sql(),
        }
    }
}

/// Translate smart-collection rules into a WHERE fragment plus positional
/// parameters. All populated rules are ANDed together.
pub fn build_rule_filter(rules: &SmartCollectionRules) -> (String, Vec<RuleValue>) {
    let mut clauses = vec!["a.status = 'active'".to_string()];
    let mut params: Vec<RuleValue> = Vec::new();

    if !rules.media_types.is_empty() {
        let placeholders = vec!["?"; rules.media_types.len()].join(", ");
        clauses.push(format!("a.media_type IN ({})", placeholders));
        params.extend(
            rules
                .media_types
                .iter()
                .map(|media_type| RuleValue::Text(media_type.clone())),
        );
    }

    if let Some(from) = rules.date_from {
        clauses.push("COALESCE(a.captured_at, a.modified_at) >= ?".to_string());
        params.push(RuleValue::Int(from));
    }
    if let Some(to) = rules.date_to {
        clauses.push("COALESCE(a.captured_at, a.modified_at) <= ?".to_string());
        params.push(RuleValue::Int(to));
    }

    if let Some(folder) = rules
        .folder
        .as_deref()
        .map(str::trim)
        .filter(|folder| !folder.is_empty())
    {
        clauses.push("a.relative_path LIKE ? ESCAPE '\\'".to_string());
        params.push(RuleValue::Text(format!("{}%", escape_like(folder))));
    }

    if !rules.tags.is_empty() {
        if rules.tag_match_all {
            for tag in &rules.tags {
                clauses.push(
                    "EXISTS (SELECT 1 FROM asset_tag atg JOIN tag t ON t.id = atg.tag_id \
                     WHERE atg.asset_id = a.id AND LOWER(t.name) = LOWER(?))"
                        .to_string(),
                );
                params.push(RuleValue::Text(tag.clone()));
            }
        } else {
            let placeholders = vec!["LOWER(?)"; rules.tags.len()].join(", ");
            clauses.push(format!(
                "EXISTS (SELECT 1 FROM asset_tag atg JOIN tag t ON t.id = atg.tag_id \
                 WHERE atg.asset_id = a.id AND LOWER(t.name) IN ({}))",
                placeholders
            ));
            params.extend(rules.tags.iter().map(|tag| RuleValue::Text(tag.clone())));
        }
    }

    if !rules.person_ids.is_empty() {
        let placeholders = vec!["?"; rules.person_ids.len()].join(", ");
        clauses.push(format!(
            "EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = a.id AND f.ignored = 0 \
             AND f.person_id IN ({}))",
            placeholders
        ));
        params.extend(
            rules
                .person_ids
                .iter()
                .map(|person_id| RuleValue::Int(*person_id)),
        );
    }

    if rules.has_subtitles {
        clauses.push(
            "EXISTS (SELECT 1 FROM media_transcript tr WHERE tr.asset_id = a.id)".to_string(),
        );
    }

    (clauses.join(" AND "), params)
}

fn escape_like(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Repository for smart (rule-driven) collections.
///
/// A smart collection stores rules instead of asset ids: with `auto_update`
/// the rules are evaluated on every read, otherwise the matching ids are
/// snapshotted into `smart_collection_item`. Source files are never touched.
pub struct SmartCollectionRepository<'a> {
    db: &'a Database,
}

impl<'a> SmartCollectionRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    fn read(row: &rusqlite::Row) -> rusqlite::Result<SmartCollection> {
        let raw_rules: String = row.get(2)?;
        Ok(SmartCollection {
            id: row.get(0)?,
            name: row.get(1)?,
            rules: serde_json::from_str(&raw_rules).unwrap_or_default(),
            auto_update: row.get::<_, i64>(3)? != 0,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    }

    pub fn create(
        &self,
        name: &str,
        rules: &SmartCollectionRules,
        auto_update: bool,
    ) -> Result<SmartCollection, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        let id = uuid::Uuid::new_v4().to_string();
        let rules_json = serde_json::to_string(rules)?;
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO smart_collection (id, name, rules, auto_update, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                rusqlite::params![id, name, rules_json, auto_update as i64, now],
            )?;
            Ok(())
        })?;
        if !auto_update {
            self.refresh(&id)?;
        }
        Ok(SmartCollection {
            id,
            name: name.to_string(),
            rules: rules.clone(),
            auto_update,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn update(
        &self,
        id: &str,
        name: &str,
        rules: &SmartCollectionRules,
        auto_update: bool,
    ) -> Result<SmartCollection, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        let rules_json = serde_json::to_string(rules)?;
        let changed = self.db.with_conn(|conn| {
            Ok(conn.execute(
                "UPDATE smart_collection
                 SET name = ?2, rules = ?3, auto_update = ?4, updated_at = ?5
                 WHERE id = ?1",
                rusqlite::params![id, name, rules_json, auto_update as i64, now],
            )?)
        })?;
        if changed == 0 {
            return Err(MediaMindError::NotFound(format!("smart collection {}", id)));
        }
        if auto_update {
            // A live collection has no use for a stale snapshot.
            self.db.with_conn(|conn| {
                conn.execute(
                    "DELETE FROM smart_collection_item WHERE collection_id = ?1",
                    rusqlite::params![id],
                )?;
                Ok(())
            })?;
        } else {
            self.refresh(id)?;
        }
        self.get(id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("smart collection {}", id)))
    }

    pub fn delete(&self, id: &str) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM smart_collection_item WHERE collection_id = ?1",
                rusqlite::params![id],
            )?;
            tx.execute(
                "DELETE FROM smart_collection WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        })
    }

    pub fn list(&self) -> Result<Vec<SmartCollection>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, rules, auto_update, created_at, updated_at
                 FROM smart_collection ORDER BY created_at DESC",
            )?;
            let collections = stmt
                .query_map([], Self::read)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(collections)
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<SmartCollection>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, rules, auto_update, created_at, updated_at
                 FROM smart_collection WHERE id = ?1",
            )?;
            Ok(stmt.query_row(rusqlite::params![id], Self::read).ok())
        })
    }

    /// Number of active assets matching `rules`.
    pub fn count_matching(&self, rules: &SmartCollectionRules) -> Result<i64, MediaMindError> {
        let (filter, params) = build_rule_filter(rules);
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT COUNT(*) FROM media_asset a
                 JOIN media_source s ON s.id = a.source_id
                 WHERE COALESCE(s.enabled, 1) = 1 AND {}",
                filter
            );
            let count: i64 =
                conn.query_row(&sql, rusqlite::params_from_iter(params.iter()), |row| {
                    row.get(0)
                })?;
            Ok(count)
        })
    }

    /// Matching asset ids, newest capture first. `limit < 0` means no limit.
    pub fn matching_ids(
        &self,
        rules: &SmartCollectionRules,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<i64>, MediaMindError> {
        let (filter, mut params) = build_rule_filter(rules);
        params.push(RuleValue::Int(limit));
        params.push(RuleValue::Int(offset));
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT a.id FROM media_asset a
                 JOIN media_source s ON s.id = a.source_id
                 WHERE COALESCE(s.enabled, 1) = 1 AND {}
                 ORDER BY COALESCE(a.captured_at, a.modified_at) DESC, a.id DESC
                 LIMIT ? OFFSET ?",
                filter
            );
            let mut stmt = conn.prepare(&sql)?;
            let ids = stmt
                .query_map(rusqlite::params_from_iter(params.iter()), |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }

    /// Snapshot ids of a non-auto collection, newest capture first.
    pub fn snapshot_ids(
        &self,
        id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<i64>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT si.asset_id FROM smart_collection_item si
                 JOIN media_asset a ON a.id = si.asset_id
                 WHERE si.collection_id = ?1
                 ORDER BY COALESCE(a.captured_at, a.modified_at) DESC, a.id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let ids = stmt
                .query_map(rusqlite::params![id, limit, offset], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }

    pub fn snapshot_count(&self, id: &str) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM smart_collection_item WHERE collection_id = ?1",
                rusqlite::params![id],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    /// Item count shown in the collection grid.
    pub fn item_count(&self, collection: &SmartCollection) -> Result<i64, MediaMindError> {
        if collection.auto_update {
            self.count_matching(&collection.rules)
        } else {
            self.snapshot_count(&collection.id)
        }
    }

    /// Recompute the snapshot of a non-auto collection. Returns the new count.
    pub fn refresh(&self, id: &str) -> Result<i64, MediaMindError> {
        let collection = self
            .get(id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("smart collection {}", id)))?;
        let ids = self.matching_ids(&collection.rules, -1, 0)?;
        let now = chrono::Utc::now().timestamp();
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM smart_collection_item WHERE collection_id = ?1",
                rusqlite::params![id],
            )?;
            let mut insert = tx.prepare(
                "INSERT OR IGNORE INTO smart_collection_item (collection_id, asset_id)
                 VALUES (?1, ?2)",
            )?;
            for asset_id in &ids {
                insert.execute(rusqlite::params![id, asset_id])?;
            }
            tx.execute(
                "UPDATE smart_collection SET updated_at = ?2 WHERE id = ?1",
                rusqlite::params![id, now],
            )?;
            Ok(ids.len() as i64)
        })
    }
}

/// Repository for favorites
pub struct FavoriteRepository<'a> {
    db: &'a Database,
}

impl<'a> FavoriteRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn add(&self, asset_id: i64) -> Result<(), MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO favorite (asset_id, added_at) VALUES (?1, ?2)",
                rusqlite::params![asset_id, now],
            )?;
            Ok(())
        })
    }

    pub fn remove(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM favorite WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }

    pub fn is_favorite(&self, asset_id: i64) -> Result<bool, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM favorite WHERE asset_id = ?1",
                rusqlite::params![asset_id],
                |row| row.get(0),
            )?;
            Ok(count > 0)
        })
    }

    pub fn list(&self) -> Result<Vec<i64>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT asset_id FROM favorite ORDER BY added_at DESC")?;
            let ids = stmt
                .query_map([], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }
}

/// Repository for recent searches.
///
/// History is a shortcut, not an archive: at most `MAX_SEARCH_HISTORY` rows are
/// kept, and re-running a query only refreshes its timestamp.
pub struct SearchHistoryRepository<'a> {
    db: &'a Database,
}

const MAX_SEARCH_HISTORY: i64 = 100;

impl<'a> SearchHistoryRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Record a search, merging with an identical earlier query.
    ///
    /// Typing auto-searches as you go, so one query also produces its prefixes
    /// ("海" → "海边" → "海边日落"). Prefixes recorded moments before are the
    /// same search in progress, so they are dropped to keep the list readable.
    pub fn record(
        &self,
        query: &str,
        filters: Option<&str>,
        result_count: i64,
    ) -> Result<(), MediaMindError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp();
        // Only prune prefixes from the same typing session, not older searches
        // the user may still want.
        let prefix_window_start = now - 600;

        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM search_history
                 WHERE query <> ?1
                   AND length(query) < length(?1)
                   AND instr(?1, query) = 1
                   AND created_at >= ?2",
                rusqlite::params![query, prefix_window_start],
            )?;
            conn.execute(
                "INSERT INTO search_history (query, filters, result_count, created_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(query) DO UPDATE SET
                     filters = excluded.filters,
                     result_count = excluded.result_count,
                     created_at = excluded.created_at",
                rusqlite::params![query, filters, result_count, now],
            )?;
            conn.execute(
                "DELETE FROM search_history WHERE id NOT IN (
                     SELECT id FROM search_history ORDER BY created_at DESC LIMIT ?1)",
                rusqlite::params![MAX_SEARCH_HISTORY],
            )?;
            Ok(())
        })
    }

    pub fn list(&self, limit: i64) -> Result<Vec<SearchHistoryEntry>, MediaMindError> {
        let limit = limit.clamp(1, MAX_SEARCH_HISTORY);
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, query, filters, result_count, created_at
                 FROM search_history ORDER BY created_at DESC, id DESC LIMIT ?1",
            )?;
            let entries = stmt
                .query_map(rusqlite::params![limit], |row| {
                    Ok(SearchHistoryEntry {
                        id: row.get(0)?,
                        query: row.get(1)?,
                        filters: row.get(2)?,
                        result_count: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(entries)
        })
    }

    pub fn clear(&self) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM search_history", [])?;
            Ok(())
        })
    }

    /// Returns whether a row was removed.
    pub fn delete(&self, id: i64) -> Result<bool, MediaMindError> {
        self.db.with_conn(|conn| {
            let removed = conn.execute(
                "DELETE FROM search_history WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(removed > 0)
        })
    }
}

#[cfg(test)]
mod search_history_tests {
    use super::*;

    fn temp_db(name: &str) -> Database {
        let path = std::env::temp_dir().join(format!("mediamind_{name}_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Database::new(path.to_str().unwrap()).expect("open test db")
    }

    #[test]
    fn typing_prefixes_collapse_into_the_final_query() {
        let db = temp_db("history_prefix");
        let repo = SearchHistoryRepository::new(&db);

        repo.record("海", None, 5).unwrap();
        repo.record("海边", None, 3).unwrap();
        repo.record("海边日落", None, 1).unwrap();
        // A different query must survive the pruning.
        repo.record("猫咪", None, 2).unwrap();

        let queries: Vec<String> = repo
            .list(10)
            .unwrap()
            .into_iter()
            .map(|entry| entry.query)
            .collect();
        assert_eq!(queries, vec!["猫咪".to_string(), "海边日落".to_string()]);
    }

    #[test]
    fn rerunning_a_query_only_bumps_it() {
        let db = temp_db("history_bump");
        let repo = SearchHistoryRepository::new(&db);

        repo.record("日落", None, 4).unwrap();
        repo.record("雪", None, 1).unwrap();
        repo.record("日落", None, 6).unwrap();

        let entries = repo.list(10).unwrap();
        assert_eq!(entries.len(), 2);
        let sunset = entries
            .iter()
            .find(|entry| entry.query == "日落")
            .expect("rerun should not duplicate the row");
        assert_eq!(sunset.result_count, 6);
    }
}

/// Repository for FTS5 full-text search
pub struct FullTextRepository<'a> {
    db: &'a Database,
}

impl<'a> FullTextRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn sync(&self) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            // Rebuild FTS index from media_asset
            conn.execute_batch(
                r#"
                INSERT OR REPLACE INTO asset_fts(rowid, filename, relative_path)
                SELECT id, filename, relative_path FROM media_asset WHERE status = 'active';
                "#,
            )?;
            Ok(())
        })
    }

    pub fn update_asset(&self, asset: &MediaAsset) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            if let Some(id) = asset.id {
                conn.execute(
                    "INSERT OR REPLACE INTO asset_fts(rowid, filename, relative_path) VALUES (?1, ?2, ?3)",
                    rusqlite::params![id, asset.filename, asset.relative_path],
                )?;
            }
            Ok(())
        })
    }

    pub fn delete_asset(&self, id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM asset_fts WHERE rowid = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        })
    }

    /// Search using FTS5 with BM25 ranking
    pub fn search(&self, query: &str, limit: i64) -> Result<Vec<FtsResult>, MediaMindError> {
        // Escape special FTS characters
        let escaped = escape_fts_query(query);
        let fts_query = format!("{}*", escaped); // prefix match

        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                r#"SELECT rowid, rank FROM asset_fts WHERE asset_fts MATCH ?1 ORDER BY rank LIMIT ?2"#,
            )?;
            let results = stmt
                .query_map(rusqlite::params![fts_query, limit], |row| {
                    Ok(FtsResult {
                        asset_id: row.get(0)?,
                        rank: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(results)
        })
    }
}

#[derive(Debug, Clone)]
pub struct FtsResult {
    pub asset_id: i64,
    pub rank: f64,
}

fn escape_fts_query(query: &str) -> String {
    query
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' {
                c.to_string()
            } else {
                format!(" {}", c)
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Serialize f32 vector to bytes (little-endian)
pub fn serialize_vector(vector: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vector.len() * 4);
    for &v in vector {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

/// Deserialize bytes back to f32 vector
pub fn deserialize_vector(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0u8; 4])))
        .collect()
}

/// Compute cosine similarity between two vectors
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }

    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;

    for i in 0..a.len() {
        dot += a[i] as f64 * b[i] as f64;
        norm_a += (a[i] as f64).powi(2);
        norm_b += (b[i] as f64).powi(2);
    }

    let norm_a = norm_a.sqrt();
    let norm_b = norm_b.sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    dot / (norm_a * norm_b)
}

/// Repository for movie-level metadata (title / year / actors).
pub struct MovieMetaRepository<'a> {
    db: &'a Database,
}

impl<'a> MovieMetaRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn upsert(&self, meta: &MovieMeta) -> Result<(), MediaMindError> {
        let actors = serde_json::to_string(&meta.actors)?;
        let now = chrono::Utc::now().timestamp();
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT INTO media_movie_meta (asset_id, title, year, actors, director, plot, source, updated_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                   ON CONFLICT(asset_id) DO UPDATE SET
                       title = excluded.title,
                       year = excluded.year,
                       actors = excluded.actors,
                       director = excluded.director,
                       plot = excluded.plot,
                       source = excluded.source,
                       updated_at = excluded.updated_at"#,
                rusqlite::params![
                    meta.asset_id,
                    meta.title,
                    meta.year,
                    actors,
                    meta.director,
                    meta.plot,
                    meta.source,
                    now
                ],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, asset_id: i64) -> Result<Option<MovieMeta>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT asset_id, title, year, actors, director, plot, source
                 FROM media_movie_meta WHERE asset_id = ?1",
            )?;
            let meta = stmt
                .query_row(rusqlite::params![asset_id], Self::read_meta)
                .ok();
            Ok(meta)
        })
    }

    pub fn get_many(
        &self,
        asset_ids: &[i64],
    ) -> Result<std::collections::HashMap<i64, MovieMeta>, MediaMindError> {
        if asset_ids.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        self.db.with_conn(|conn| {
            let placeholders = vec!["?"; asset_ids.len()].join(", ");
            let sql = format!(
                "SELECT asset_id, title, year, actors, director, plot, source
                 FROM media_movie_meta WHERE asset_id IN ({})",
                placeholders
            );
            let mut stmt = conn.prepare(&sql)?;
            let refs: Vec<&dyn rusqlite::ToSql> = asset_ids
                .iter()
                .map(|id| id as &dyn rusqlite::ToSql)
                .collect();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(refs.iter()), Self::read_meta)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows.into_iter().map(|m| (m.asset_id, m)).collect())
        })
    }

    fn read_meta(row: &rusqlite::Row) -> rusqlite::Result<MovieMeta> {
        let actors_json: Option<String> = row.get(3)?;
        let actors = actors_json
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        Ok(MovieMeta {
            asset_id: row.get(0)?,
            title: row.get(1)?,
            year: row.get(2)?,
            actors,
            director: row.get(4)?,
            plot: row.get(5)?,
            source: row.get(6)?,
        })
    }
}

/// Repository for subtitle/transcript cues.
pub struct TranscriptRepository<'a> {
    db: &'a Database,
}

impl<'a> TranscriptRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replace every cue for an asset (idempotent re-indexing).
    pub fn replace_for_asset(
        &self,
        asset_id: i64,
        cues: &[MediaTranscript],
    ) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute(
                "DELETE FROM media_transcript WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            {
                let mut stmt = tx.prepare(
                    "INSERT INTO media_transcript (asset_id, start_ms, end_ms, content)
                     VALUES (?1, ?2, ?3, ?4)",
                )?;
                for cue in cues {
                    stmt.execute(rusqlite::params![
                        asset_id,
                        cue.start_ms,
                        cue.end_ms,
                        cue.content
                    ])?;
                }
            }
            Ok(())
        })
    }

    pub fn get_by_asset(&self, asset_id: i64) -> Result<Vec<MediaTranscript>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, asset_id, COALESCE(start_ms, 0), COALESCE(end_ms, 0), COALESCE(content, '')
                 FROM media_transcript WHERE asset_id = ?1 ORDER BY start_ms",
            )?;
            let cues = stmt
                .query_map(rusqlite::params![asset_id], |row| {
                    Ok(MediaTranscript {
                        id: row.get(0)?,
                        asset_id: row.get(1)?,
                        start_ms: row.get(2)?,
                        end_ms: row.get(3)?,
                        content: row.get(4)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(cues)
        })
    }

    /// Search subtitle text. Returns `(asset_id, start_ms, content)` ordered by
    /// relevance. Uses trigram FTS for phrases of 3+ characters and LIKE for
    /// very short queries that trigram cannot index.
    pub fn search(
        &self,
        phrase: &str,
        limit: i64,
    ) -> Result<Vec<(i64, i64, String)>, MediaMindError> {
        let phrase = phrase.trim();
        if phrase.is_empty() {
            return Ok(Vec::new());
        }

        if phrase.chars().count() >= 3 {
            let match_expr = format!("\"{}\"", phrase.replace('"', "\"\""));
            self.db.with_conn(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT t.asset_id, COALESCE(t.start_ms, 0), COALESCE(t.content, '')
                     FROM transcript_fts f
                     JOIN media_transcript t ON t.id = f.rowid
                     WHERE transcript_fts MATCH ?1
                     ORDER BY bm25(transcript_fts)
                     LIMIT ?2",
                )?;
                let rows = stmt
                    .query_map(rusqlite::params![match_expr, limit], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
        } else {
            let pattern = format!(
                "%{}%",
                phrase.to_lowercase().replace('%', "").replace('_', "")
            );
            self.db.with_conn(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT asset_id, COALESCE(start_ms, 0), COALESCE(content, '')
                     FROM media_transcript
                     WHERE LOWER(content) LIKE ?1
                     ORDER BY asset_id, start_ms
                     LIMIT ?2",
                )?;
                let rows = stmt
                    .query_map(rusqlite::params![pattern, limit], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
        }
    }
}

/// Repository for detected faces.
pub struct FaceRepository<'a> {
    db: &'a Database,
}

impl<'a> FaceRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Insert a face and return its row id. `embedding` is stored as raw
    /// little-endian f32 so the clusterer can read vectors back cheaply.
    pub fn insert(
        &self,
        face: &MediaFace,
        embedding: Option<&[f32]>,
    ) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                r#"INSERT INTO media_face
                   (asset_id, frame_id, x, y, w, h, det_score, embedding, person_id,
                    ignored, model_id, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"#,
                rusqlite::params![
                    face.asset_id,
                    face.frame_id,
                    face.x,
                    face.y,
                    face.w,
                    face.h,
                    face.det_score,
                    embedding.map(serialize_vector),
                    face.person_id,
                    face.ignored as i64,
                    face.model_id,
                    face.created_at,
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn delete_by_asset(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM media_face WHERE asset_id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, face_id: i64) -> Result<Option<MediaFace>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT f.id, f.asset_id, f.frame_id, mf.timestamp_ms, f.x, f.y, f.w, f.h,
                        f.det_score, f.person_id, f.ignored, f.model_id, f.created_at
                 FROM media_face f
                 LEFT JOIN media_frame mf ON mf.id = f.frame_id
                 WHERE f.id = ?1",
            )?;
            let face = stmt
                .query_row(rusqlite::params![face_id], Self::read_face)
                .ok();
            Ok(face)
        })
    }

    pub fn list_for_asset(&self, asset_id: i64) -> Result<Vec<MediaFace>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT f.id, f.asset_id, f.frame_id, mf.timestamp_ms, f.x, f.y, f.w, f.h,
                        f.det_score, f.person_id, f.ignored, f.model_id, f.created_at
                 FROM media_face f
                 LEFT JOIN media_frame mf ON mf.id = f.frame_id
                 WHERE f.asset_id = ?1
                 ORDER BY f.frame_id, f.id",
            )?;
            let faces = stmt
                .query_map(rusqlite::params![asset_id], Self::read_face)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(faces)
        })
    }

    /// Ids and embeddings of every face that can take part in clustering.
    pub fn list_embeddings(&self) -> Result<Vec<(i64, Vec<f32>)>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, embedding FROM media_face
                 WHERE ignored = 0 AND embedding IS NOT NULL",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    let id: i64 = row.get(0)?;
                    let blob: Vec<u8> = row.get(1)?;
                    Ok((id, deserialize_vector(&blob)))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    /// Ids, current person and embeddings for incremental clustering.
    pub fn list_face_vectors(&self) -> Result<Vec<(i64, Option<i64>, Vec<f32>)>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, person_id, embedding FROM media_face
                 WHERE ignored = 0 AND embedding IS NOT NULL",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    let id: i64 = row.get(0)?;
                    let person_id: Option<i64> = row.get(1)?;
                    let blob: Vec<u8> = row.get(2)?;
                    Ok((id, person_id, deserialize_vector(&blob)))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn set_person(&self, face_id: i64, person_id: Option<i64>) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_face SET person_id = ?1 WHERE id = ?2",
                rusqlite::params![person_id, face_id],
            )?;
            Ok(())
        })
    }

    pub fn set_ignored(&self, face_id: i64, ignored: bool) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_face SET ignored = ?1 WHERE id = ?2",
                rusqlite::params![ignored as i64, face_id],
            )?;
            Ok(())
        })
    }

    pub fn count(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_face WHERE ignored = 0",
                [],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn count_assets_with_faces(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(DISTINCT asset_id) FROM media_face WHERE ignored = 0",
                [],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    /// Assets not yet analysed for faces.
    pub fn pending_asset_ids(&self, limit: i64) -> Result<Vec<i64>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id FROM media_asset
                 WHERE status = 'active' AND COALESCE(face_indexed, 0) = 0
                   AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)
                 ORDER BY id LIMIT ?1",
            )?;
            let ids = stmt
                .query_map(rusqlite::params![limit], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }

    pub fn pending_count(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_asset
                 WHERE status = 'active' AND COALESCE(face_indexed, 0) = 0
                   AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)",
                [],
                |row| row.get(0),
            )?;
            Ok(count)
        })
    }

    pub fn mark_indexed(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET face_indexed = 1 WHERE id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }

    /// Mark an asset as needing (re-)analysis, e.g. after its keyframes changed.
    pub fn mark_pending(&self, asset_id: i64) -> Result<(), MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE media_asset SET face_indexed = 0 WHERE id = ?1",
                rusqlite::params![asset_id],
            )?;
            Ok(())
        })
    }

    /// Reset analysis state for every asset (used by a forced re-analysis).
    pub fn reset_all(&self) -> Result<(), MediaMindError> {
        self.db.with_tx(|tx| {
            tx.execute("DELETE FROM media_face", [])?;
            tx.execute("DELETE FROM person", [])?;
            tx.execute("UPDATE media_asset SET face_indexed = 0", [])?;
            Ok(())
        })
    }

    fn read_face(row: &rusqlite::Row) -> rusqlite::Result<MediaFace> {
        Ok(MediaFace {
            id: row.get(0)?,
            asset_id: row.get(1)?,
            frame_id: row.get(2)?,
            frame_timestamp_ms: row.get(3)?,
            x: row.get(4)?,
            y: row.get(5)?,
            w: row.get(6)?,
            h: row.get(7)?,
            det_score: row.get(8)?,
            person_id: row.get(9)?,
            ignored: row.get::<_, i64>(10)? != 0,
            model_id: row.get(11)?,
            created_at: row.get(12)?,
        })
    }
}

/// Repository for face clusters ("people").
pub struct PersonRepository<'a> {
    db: &'a Database,
}

impl<'a> PersonRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, person: &Person) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO person (name, cover_face_id, face_count, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    person.name,
                    person.cover_face_id,
                    person.face_count,
                    person.sort_order,
                    person.created_at
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn get(&self, person_id: i64) -> Result<Option<Person>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, cover_face_id, face_count, sort_order, created_at
                 FROM person WHERE id = ?1",
            )?;
            let person = stmt
                .query_row(rusqlite::params![person_id], Self::read_person)
                .ok();
            Ok(person)
        })
    }

    pub fn list(&self, limit: i64, offset: i64) -> Result<Vec<Person>, MediaMindError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, cover_face_id, face_count, sort_order, created_at
                 FROM person
                 ORDER BY sort_order ASC, face_count DESC, id
                 LIMIT ?1 OFFSET ?2",
            )?;
            let people = stmt
                .query_map(rusqlite::params![limit, offset], Self::read_person)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(people)
        })
    }

    /// Set (or clear, with an empty string) the display name of a person.
    pub fn set_name(&self, person_id: i64, name: Option<&str>) -> Result<(), MediaMindError> {
        let cleaned = name.map(str::trim).filter(|n| !n.is_empty());
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE person SET name = ?2 WHERE id = ?1",
                rusqlite::params![person_id, cleaned],
            )?;
            Ok(())
        })
    }

    /// Move a person one slot up/down in the manual order.
    ///
    /// The current order is materialised first, so moving a card when nothing
    /// has been sorted yet keeps the visible order and just swaps two items.
    pub fn move_person(&self, person_id: i64, direction: &str) -> Result<(), MediaMindError> {
        let delta: i64 = match direction {
            "up" => -1,
            "down" => 1,
            _ => {
                return Err(MediaMindError::InvalidInput(format!(
                    "unknown direction: {}",
                    direction
                )))
            }
        };
        self.db.with_tx(|tx| {
            let mut ids: Vec<i64> = Vec::new();
            {
                let mut stmt = tx.prepare(
                    "SELECT id FROM person ORDER BY sort_order ASC, face_count DESC, id",
                )?;
                let mut rows = stmt.query([])?;
                while let Some(row) = rows.next()? {
                    ids.push(row.get(0)?);
                }
            }
            let Some(index) = ids.iter().position(|id| *id == person_id) else {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            };
            let target = index as i64 + delta;
            if target < 0 || target as usize >= ids.len() {
                return Ok(());
            }
            ids.swap(index, target as usize);
            let mut update = tx.prepare("UPDATE person SET sort_order = ?2 WHERE id = ?1")?;
            for (position, id) in ids.iter().enumerate() {
                update.execute(rusqlite::params![id, position as i64])?;
            }
            Ok(())
        })
    }

    pub fn count(&self) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM person", [], |row| row.get(0))?;
            Ok(count)
        })
    }

    /// Move every face from `source` to `target`, drop the empty source group
    /// and refresh the target's counters.
    pub fn merge(&self, source_id: i64, target_id: i64) -> Result<(), MediaMindError> {
        if source_id == target_id {
            return Ok(());
        }
        self.db.with_tx(|tx| {
            tx.execute(
                "UPDATE media_face SET person_id = ?1 WHERE person_id = ?2",
                rusqlite::params![target_id, source_id],
            )?;
            tx.execute(
                "DELETE FROM person WHERE id = ?1",
                rusqlite::params![source_id],
            )?;
            Ok(())
        })?;
        self.recount(target_id)?;
        Ok(())
    }

    /// Recompute `face_count` and backfill a cover face when missing.
    pub fn recount(&self, person_id: i64) -> Result<i64, MediaMindError> {
        self.db.with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_face WHERE person_id = ?1 AND ignored = 0",
                rusqlite::params![person_id],
                |row| row.get(0),
            )?;
            conn.execute(
                "UPDATE person
                 SET face_count = ?2,
                     cover_face_id = COALESCE(cover_face_id, (
                         SELECT id FROM media_face
                         WHERE person_id = ?1 AND ignored = 0
                         ORDER BY det_score DESC LIMIT 1
                     ))
                 WHERE id = ?1",
                rusqlite::params![person_id, count],
            )?;
            Ok(count)
        })
    }

    /// Replace all person groups with the given clusters of face ids.
    /// Clusters with fewer than two faces are ignored (noise).
    pub fn rebuild_from_clusters(&self, clusters: &[Vec<i64>]) -> Result<usize, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        self.db.with_tx(|tx| {
            tx.execute("UPDATE media_face SET person_id = NULL", [])?;
            tx.execute("DELETE FROM person", [])?;

            let mut insert = tx.prepare(
                "INSERT INTO person (name, cover_face_id, face_count, sort_order, created_at)
                 VALUES (NULL, ?1, ?2, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM person), ?3)",
            )?;
            let mut assign = tx.prepare("UPDATE media_face SET person_id = ?1 WHERE id = ?2")?;

            let mut created = 0usize;
            for cluster in clusters {
                if cluster.len() < 2 {
                    continue;
                }
                insert.execute(rusqlite::params![
                    cluster.first(),
                    cluster.len() as i64,
                    now
                ])?;
                let person_id = tx.last_insert_rowid();
                for face_id in cluster {
                    assign.execute(rusqlite::params![person_id, face_id])?;
                }
                created += 1;
            }
            Ok(created)
        })
    }

    /// Apply an incremental clustering pass without wiping existing groups.
    ///
    /// `assignments` moves previously ungrouped faces into an existing person;
    /// `new_clusters` creates new persons for faces that only became similar
    /// once their neighbours were detected. Existing person ids stay stable so
    /// the People grid can refresh while analysis is still running.
    pub fn apply_incremental(
        &self,
        assignments: &[(i64, i64)],
        new_clusters: &[Vec<i64>],
    ) -> Result<i64, MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        let mut touched: Vec<i64> = Vec::new();

        let count = self.db.with_tx(|tx| {
            {
                let mut assign = tx.prepare(
                    "UPDATE media_face SET person_id = ?1 WHERE id = ?2 AND person_id IS NULL",
                )?;
                for (face_id, person_id) in assignments {
                    assign.execute(rusqlite::params![person_id, face_id])?;
                    touched.push(*person_id);
                }
            }
            {
                let mut insert = tx.prepare(
                    "INSERT INTO person (name, cover_face_id, face_count, sort_order, created_at)
                     VALUES (NULL, ?1, ?2, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM person), ?3)",
                )?;
                let mut assign =
                    tx.prepare("UPDATE media_face SET person_id = ?1 WHERE id = ?2")?;
                for cluster in new_clusters {
                    if cluster.len() < 2 {
                        continue;
                    }
                    insert.execute(rusqlite::params![
                        cluster.first(),
                        cluster.len() as i64,
                        now
                    ])?;
                    let person_id = tx.last_insert_rowid();
                    for face_id in cluster {
                        assign.execute(rusqlite::params![person_id, face_id])?;
                    }
                    touched.push(person_id);
                }
            }

            touched.sort_unstable();
            touched.dedup();
            {
                let mut refresh = tx.prepare(
                    "UPDATE person
                     SET face_count = (SELECT COUNT(*) FROM media_face
                                       WHERE person_id = ?1 AND ignored = 0),
                         cover_face_id = COALESCE(cover_face_id, (
                             SELECT id FROM media_face
                             WHERE person_id = ?1 AND ignored = 0
                             ORDER BY det_score DESC LIMIT 1
                         ))
                     WHERE id = ?1",
                )?;
                for person_id in &touched {
                    refresh.execute(rusqlite::params![person_id])?;
                }
            }
            tx.execute("DELETE FROM person WHERE face_count = 0", [])?;

            let total: i64 = tx.query_row("SELECT COUNT(*) FROM person", [], |row| row.get(0))?;
            Ok(total)
        })?;

        Ok(count)
    }

    fn read_person(row: &rusqlite::Row) -> rusqlite::Result<Person> {
        Ok(Person {
            id: row.get(0)?,
            name: row.get(1)?,
            cover_face_id: row.get(2)?,
            face_count: row.get(3)?,
            sort_order: row.get(4)?,
            created_at: row.get(5)?,
        })
    }
}

#[cfg(test)]
mod smart_collection_rule_tests {
    use super::*;

    #[test]
    fn default_rules_only_filter_active_assets() {
        let (filter, params) = build_rule_filter(&SmartCollectionRules::default());
        assert_eq!(filter, "a.status = 'active'");
        assert!(params.is_empty());
    }

    #[test]
    fn rules_are_anded_in_a_stable_order() {
        let rules = SmartCollectionRules {
            media_types: vec!["image".into(), "video".into()],
            tags: vec!["风景".into(), "海滩".into(), "山脉".into()],
            date_from: Some(1_577_836_800),
            date_to: Some(1_767_225_599),
            folder: Some("旅行/".into()),
            person_ids: vec![3],
            tag_match_all: false,
            has_subtitles: true,
        };
        let (filter, params) = build_rule_filter(&rules);

        assert!(filter.contains("a.media_type IN (?, ?)"));
        assert!(filter.contains("COALESCE(a.captured_at, a.modified_at) >= ?"));
        assert!(filter.contains("COALESCE(a.captured_at, a.modified_at) <= ?"));
        assert!(filter.contains("a.relative_path LIKE ? ESCAPE '\\'"));
        assert!(filter.contains("LOWER(t.name) IN (LOWER(?), LOWER(?), LOWER(?))"));
        assert!(filter.contains("f.person_id IN (?)"));
        assert!(filter.contains("FROM media_transcript tr"));
        // 2 media types + 2 dates + folder + 3 tags + 1 person
        assert_eq!(params.len(), 9);
        assert_eq!(params[0], RuleValue::Text("image".into()));
        assert_eq!(params[2], RuleValue::Int(1_577_836_800));
        assert_eq!(params[4], RuleValue::Text("旅行/%".into()));
        assert_eq!(params[8], RuleValue::Int(3));
    }

    #[test]
    fn tag_match_all_requires_every_tag() {
        let rules = SmartCollectionRules {
            tags: vec!["风景".into(), "海滩".into()],
            tag_match_all: true,
            ..Default::default()
        };
        let (filter, params) = build_rule_filter(&rules);

        assert_eq!(filter.matches("LOWER(t.name) = LOWER(?)").count(), 2);
        assert!(!filter.contains("IN ("));
        assert_eq!(params.len(), 2);
    }

    #[test]
    fn folder_wildcards_are_escaped() {
        assert_eq!(escape_like("100%_real"), "100\\%\\_real");
        assert_eq!(escape_like("a\\b"), "a\\\\b");
    }
}

#[cfg(test)]
mod person_and_smart_collection_tests {
    use super::*;

    fn temp_db(name: &str) -> Database {
        let path = std::env::temp_dir().join(format!("mediamind_{name}_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Database::new(path.to_str().unwrap()).expect("open test db")
    }

    fn seed_assets(db: &Database) {
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO media_source (id, root_path, display_name, created_at)
                 VALUES ('s1', '/tmp', 'S', 0)",
                [],
            )?;
            for (path, media_type, captured_at) in [
                ("旅行/海边.jpg", "photo", 1_600_000_000i64),
                ("旅行/山.jpg", "photo", 1_200_000_000),
                ("其他/海边.jpg", "video", 1_650_000_000),
            ] {
                conn.execute(
                    "INSERT INTO media_asset
                     (source_id, relative_path, filename, media_type, captured_at, status)
                     VALUES ('s1', ?1, ?2, ?3, ?4, 'active')",
                    rusqlite::params![path, path, media_type, captured_at],
                )?;
            }
            conn.execute("INSERT INTO tag (name) VALUES ('风景')", [])?;
            conn.execute("INSERT INTO tag (name) VALUES ('海滩')", [])?;
            conn.execute(
                "INSERT INTO asset_tag (asset_id, tag_id) VALUES (1, 1), (1, 2), (2, 1), (3, 2)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn naming_and_moving_people_keeps_the_order() {
        let db = temp_db("person_order");
        let repo = PersonRepository::new(&db);
        for face_count in [5, 3, 9] {
            repo.insert(&Person {
                id: None,
                name: None,
                cover_face_id: None,
                face_count,
                sort_order: 0,
                created_at: 0,
            })
            .unwrap();
        }

        // No manual order yet: biggest cluster first.
        let ids: Vec<i64> = repo
            .list(10, 0)
            .unwrap()
            .into_iter()
            .map(|person| person.id.unwrap())
            .collect();
        assert_eq!(ids, vec![3, 1, 2]);

        repo.set_name(3, Some(" Alice ")).unwrap();
        repo.move_person(3, "down").unwrap();

        let people = repo.list(10, 0).unwrap();
        assert_eq!(people[0].id, Some(1));
        assert_eq!(people[1].id, Some(3));
        assert_eq!(people[1].name.as_deref(), Some("Alice"));

        // Moving past the edges is a no-op instead of an error.
        repo.move_person(1, "up").unwrap();
        assert_eq!(repo.list(10, 0).unwrap()[0].id, Some(1));
    }

    #[test]
    fn smart_collection_rules_and_snapshot() {
        let db = temp_db("smart_collection");
        seed_assets(&db);
        let repo = SmartCollectionRepository::new(&db);
        let rules = SmartCollectionRules {
            media_types: vec!["photo".into()],
            tags: vec!["风景".into(), "海滩".into()],
            folder: Some("旅行".into()),
            // Require both tags: only 旅行/海边.jpg carries 风景 + 海滩.
            tag_match_all: true,
            ..Default::default()
        };

        assert_eq!(repo.count_matching(&rules).unwrap(), 1);
        assert_eq!(repo.matching_ids(&rules, -1, 0).unwrap(), vec![1]);

        // Switching to "any tag" widens the set to every 旅行 photo.
        let any_tag = SmartCollectionRules {
            tag_match_all: false,
            ..rules.clone()
        };
        assert_eq!(repo.count_matching(&any_tag).unwrap(), 2);

        let snapshot = repo.create("旅行风景", &rules, false).unwrap();
        assert_eq!(repo.snapshot_count(&snapshot.id).unwrap(), 1);
        assert_eq!(repo.snapshot_ids(&snapshot.id, 10, 0).unwrap(), vec![1]);

        let live = repo.create("旅行风景（自动）", &rules, true).unwrap();
        db.with_conn(|conn| {
            conn.execute("INSERT INTO asset_tag (asset_id, tag_id) VALUES (2, 2)", [])?;
            Ok(())
        })
        .unwrap();

        // The live collection follows the data; the snapshot stays as saved.
        assert_eq!(repo.item_count(&live).unwrap(), 2);
        assert_eq!(repo.item_count(&snapshot).unwrap(), 1);
        assert_eq!(repo.refresh(&snapshot.id).unwrap(), 2);
        assert_eq!(repo.item_count(&snapshot).unwrap(), 2);

        repo.delete(&live.id).unwrap();
        assert_eq!(repo.list().unwrap().len(), 1);
    }
}
