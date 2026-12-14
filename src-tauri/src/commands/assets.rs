//! Asset management commands

use crate::db::database::Database;
use crate::db::models::{AssetTag, MediaAsset};
use crate::db::repository::{
    EmbeddingRepository, FavoriteRepository, FrameRepository, MediaAssetRepository,
    MediaSourceRepository, TagRepository, TaskRepository, TranscriptRepository,
};
use crate::error::MediaMindError;
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

/// Get all assets with optional filtering, folder scope and sorting
#[tauri::command]
pub async fn get_assets(
    state: State<'_, Arc<AppState>>,
    source_id: Option<String>,
    media_type: Option<String>,
    folder: Option<String>,
    has_face: Option<bool>,
    sort_by: Option<String>,
    sort_order: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<MediaAsset>, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaAssetRepository::new(&db);
    repo.list_filtered(
        source_id.as_deref(),
        media_type.as_deref(),
        folder.as_deref(),
        has_face,
        sort_by.as_deref().unwrap_or("captured"),
        sort_order.as_deref().unwrap_or("desc"),
        limit.unwrap_or(100),
        offset.unwrap_or(0),
    )
}

/// Get a single asset by ID
#[tauri::command]
pub async fn get_asset(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<Option<MediaAsset>, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaAssetRepository::new(&db);
    repo.get(asset_id)
}

/// Get the full filesystem path for an asset
#[tauri::command]
pub async fn get_asset_path(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<String, MediaMindError> {
    let db = state.db.read().await;
    let asset_repo = MediaAssetRepository::new(&db);
    let source_repo = MediaSourceRepository::new(&db);

    let asset = asset_repo
        .get(asset_id)?
        .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

    let source = source_repo
        .get(&asset.source_id)?
        .ok_or_else(|| MediaMindError::NotFound(format!("Source {} not found", asset.source_id)))?;

    Ok(crate::fs::join_path(
        &source.root_path,
        &asset.relative_path,
    ))
}

/// Get asset count with optional filter
#[tauri::command]
pub async fn get_asset_count(
    state: State<'_, Arc<AppState>>,
    source_id: Option<String>,
    media_type: Option<String>,
    folder: Option<String>,
    has_face: Option<bool>,
) -> Result<i64, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaAssetRepository::new(&db);
    repo.count_query(
        source_id.as_deref(),
        media_type.as_deref(),
        folder.as_deref(),
        has_face,
    )
}

/// Folder tree (relative paths + counts) for the folder filter
#[derive(Debug, Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub count: i64,
}

#[tauri::command]
pub async fn get_asset_folders(
    state: State<'_, Arc<AppState>>,
    source_id: Option<String>,
) -> Result<Vec<FolderInfo>, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaAssetRepository::new(&db);
    Ok(repo
        .list_folders(source_id.as_deref())?
        .into_iter()
        .map(|(path, count)| FolderInfo { path, count })
        .collect())
}

/// Get duplicate assets
#[tauri::command]
pub async fn get_duplicates(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<Vec<MediaAsset>>, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaAssetRepository::new(&db);
    repo.find_duplicates()
}

/// Toggle favorite status for an asset
#[tauri::command]
pub async fn toggle_favorite(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<bool, MediaMindError> {
    let db = state.db.read().await;
    let repo = FavoriteRepository::new(&db);

    if repo.is_favorite(asset_id)? {
        repo.remove(asset_id)?;
        Ok(false)
    } else {
        repo.add(asset_id)?;
        Ok(true)
    }
}

/// Check if asset is favorite
#[tauri::command]
pub async fn is_favorite(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<bool, MediaMindError> {
    let db = state.db.read().await;
    let repo = FavoriteRepository::new(&db);
    repo.is_favorite(asset_id)
}

/// Get all favorite asset IDs
#[tauri::command]
pub async fn get_favorites(state: State<'_, Arc<AppState>>) -> Result<Vec<i64>, MediaMindError> {
    let db = state.db.read().await;
    let repo = FavoriteRepository::new(&db);
    repo.list()
}

/// Batch add/remove favorites (used by multi-select in the grid).
#[tauri::command]
pub async fn set_favorites(
    state: State<'_, Arc<AppState>>,
    asset_ids: Vec<i64>,
    favorite: bool,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let repo = FavoriteRepository::new(&db);
    for id in asset_ids {
        if favorite {
            repo.add(id)?;
        } else {
            repo.remove(id)?;
        }
    }
    Ok(())
}

/// Get timeline data - assets grouped by date
#[derive(Debug, Serialize)]
pub struct TimelineGroup {
    pub date: String,
    pub asset_ids: Vec<i64>,
    pub count: i64,
}

#[tauri::command]
pub async fn get_timeline(
    state: State<'_, Arc<AppState>>,
    source_id: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<TimelineGroup>, MediaMindError> {
    let db = state.db.read().await;

    // Paginate by *date*, not by asset: each page returns complete date
    // groups so the frontend can show every asset in a group without
    // needing a second fetch. `limit`/`offset` are in days.
    let sql = r#"
        WITH date_page AS (
            SELECT DISTINCT COALESCE(
                strftime('%Y-%m-%d', datetime(COALESCE(captured_at, modified_at), 'unixepoch')),
                'Unknown'
            ) as date
            FROM media_asset
            WHERE status = 'active'
              AND (?1 IS NULL OR source_id = ?1)
              AND (?1 IS NOT NULL OR source_id IN (SELECT id FROM media_source WHERE enabled = 1))
            ORDER BY CASE WHEN date = 'Unknown' THEN 1 ELSE 0 END, date DESC
            LIMIT ?2 OFFSET ?3
        )
        SELECT a.id, COALESCE(a.captured_at, a.modified_at) as asset_time
        FROM media_asset a
        WHERE a.status = 'active'
          AND (?1 IS NULL OR a.source_id = ?1)
          AND (?1 IS NOT NULL OR a.source_id IN (SELECT id FROM media_source WHERE enabled = 1))
          AND COALESCE(
              strftime('%Y-%m-%d', datetime(COALESCE(a.captured_at, a.modified_at), 'unixepoch')),
              'Unknown'
          ) IN (SELECT date FROM date_page)
        ORDER BY asset_time DESC
    "#;

    let conn = db.conn().lock();
    let mut stmt = conn.prepare(sql)?;

    let rows: Vec<(i64, Option<i64>)> = stmt
        .query_map(
            rusqlite::params![source_id, limit.unwrap_or(10), offset.unwrap_or(0)],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?)),
        )?
        .collect::<Result<Vec<_>, _>>()?;

    // Group by date
    let mut groups: std::collections::BTreeMap<String, Vec<i64>> =
        std::collections::BTreeMap::new();

    for (asset_id, timestamp) in rows {
        let date_str = timestamp
            .and_then(|ts| {
                chrono::DateTime::from_timestamp(ts, 0).map(|dt| dt.format("%Y-%m-%d").to_string())
            })
            .unwrap_or_else(|| "Unknown".to_string());

        groups.entry(date_str).or_default().push(asset_id);
    }

    // BTreeMap iterates in ascending key order; reverse to show newest
    // dates first, and push the "Unknown" bucket to the end.
    let mut result: Vec<TimelineGroup> = groups
        .into_iter()
        .map(|(date, asset_ids)| TimelineGroup {
            date,
            count: asset_ids.len() as i64,
            asset_ids,
        })
        .collect();
    result.sort_by(|a, b| match (a.date.as_str(), b.date.as_str()) {
        ("Unknown", "Unknown") => std::cmp::Ordering::Equal,
        ("Unknown", _) => std::cmp::Ordering::Greater,
        (_, "Unknown") => std::cmp::Ordering::Less,
        _ => b.date.cmp(&a.date),
    });

    Ok(result)
}

/// Get assets by IDs
#[tauri::command]
pub async fn get_assets_by_ids(
    state: State<'_, Arc<AppState>>,
    ids: Vec<i64>,
) -> Result<Vec<MediaAsset>, MediaMindError> {
    let db = state.db.read().await;

    if ids.is_empty() {
        return Ok(vec![]);
    }

    let placeholders: Vec<String> = ids.iter().map(|_| "?".to_string()).collect();
    let sql = format!(
        "SELECT * FROM media_asset WHERE id IN ({})",
        placeholders.join(",")
    );

    let conn = db.conn().lock();
    let params: Vec<&dyn rusqlite::ToSql> =
        ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
    let mut stmt = conn.prepare(&sql)?;

    let assets = stmt
        .query_map(rusqlite::params_from_iter(params.into_iter()), |row| {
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
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(assets)
}

/// Per-stage indexing status for a single asset, shown in the detail panel.
#[derive(Debug, Serialize)]
pub struct AssetTaskState {
    pub task_type: String,
    pub status: String,
    pub progress: f64,
    pub error_message: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct AssetIndexStatus {
    pub asset_id: i64,
    pub ai_indexed: bool,
    /// Number of vectors stored for the asset (photos: 1, videos: one per
    /// accepted keyframe).
    pub embedding_count: i64,
    /// Vector dimension, 0 when nothing was embedded.
    pub embedding_dim: i64,
    /// Keyframes kept for this asset.
    pub frame_count: i64,
    /// Subtitle cues stored for this asset.
    pub transcript_count: i64,
    pub tasks: Vec<AssetTaskState>,
}

/// Latest task of each type for one asset (thumbnail / embedding /
/// frame_extraction) plus whether AI indexing is complete.
#[tauri::command]
pub async fn get_asset_index_status(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<AssetIndexStatus, MediaMindError> {
    let db = state.db.read().await;
    let asset = MediaAssetRepository::new(&db)
        .get(asset_id)?
        .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;
    let tasks = TaskRepository::new(&db).latest_by_type_for_asset(asset_id)?;

    // Concrete artifacts the user can inspect, instead of only a boolean.
    let embeddings = EmbeddingRepository::new(&db)
        .get_by_asset(asset_id)
        .unwrap_or_default();
    let frames = FrameRepository::new(&db)
        .get_by_asset(asset_id)
        .unwrap_or_default();
    let transcripts = TranscriptRepository::new(&db)
        .get_by_asset(asset_id)
        .unwrap_or_default();
    let embedding_dim = embeddings
        .first()
        .map(|e| e.vector.len() as i64)
        .unwrap_or(0);

    Ok(AssetIndexStatus {
        asset_id,
        ai_indexed: asset.ai_indexed,
        embedding_count: embeddings.len() as i64,
        embedding_dim,
        frame_count: frames.len() as i64,
        transcript_count: transcripts.len() as i64,
        tasks: tasks
            .into_iter()
            .map(|t| AssetTaskState {
                task_type: t.task_type,
                status: t.status,
                progress: t.progress,
                error_message: t.error_message,
                updated_at: t.updated_at,
            })
            .collect(),
    })
}

/// Get the tags for an asset, each annotated with its source (`ai`/`manual`).
#[tauri::command]
pub async fn get_asset_tags(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<Vec<AssetTag>, MediaMindError> {
    let db = state.db.read().await;
    TagRepository::new(&db).get_with_source(asset_id)
}

/// Replace only the user-edited (manual) tags and return the full list.
/// AI-generated tags are preserved, so the add-tag input never wipes them.
#[tauri::command]
pub async fn set_asset_tags(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
    tags: Vec<String>,
) -> Result<Vec<AssetTag>, MediaMindError> {
    let db = state.db.read().await;
    let repo = TagRepository::new(&db);
    repo.set_manual(asset_id, &tags)?;
    repo.get_with_source(asset_id)
}

/// Remove a single tag (manual or AI) from an asset and return the rest.
#[tauri::command]
pub async fn remove_asset_tag(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
    name: String,
) -> Result<Vec<AssetTag>, MediaMindError> {
    let db = state.db.read().await;
    let repo = TagRepository::new(&db);
    repo.remove_tag(asset_id, &name)?;
    repo.get_with_source(asset_id)
}
