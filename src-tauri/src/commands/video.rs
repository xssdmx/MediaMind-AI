//! Video indexing commands: settings, movie metadata and re-indexing.

use std::sync::Arc;

use tauri::State;

use crate::db::models::MovieMeta;
use crate::db::repository::{
    EmbeddingRepository, FrameRepository, MediaAssetRepository, MovieMetaRepository,
    TaskRepository, TranscriptRepository,
};
use crate::error::MediaMindError;
use crate::video::settings::{self, VideoIndexSettings};
use crate::AppState;

#[tauri::command]
pub async fn get_video_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<VideoIndexSettings, MediaMindError> {
    let db = state.db.read().await;
    Ok(settings::load(&db))
}

#[tauri::command]
pub async fn set_video_settings(
    state: State<'_, Arc<AppState>>,
    settings: VideoIndexSettings,
) -> Result<VideoIndexSettings, MediaMindError> {
    let db = state.db.read().await;
    crate::video::settings::save(&db, &settings)
}

#[tauri::command]
pub async fn get_movie_meta(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<Option<MovieMeta>, MediaMindError> {
    let db = state.db.read().await;
    MovieMetaRepository::new(&db).get(asset_id)
}

/// Drop derived video data (frames, vectors, subtitles) and queue the video
/// again. Metadata (title/actors) is refreshed by the task itself.
#[tauri::command]
pub async fn reindex_video(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<i64, MediaMindError> {
    let task_id = {
        let db = state.db.read().await;
        let asset = MediaAssetRepository::new(&db)
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;
        if asset.media_type != "video" {
            return Err(MediaMindError::InvalidInput(
                "Only videos can be re-indexed".into(),
            ));
        }
        if TaskRepository::new(&db).active_exists(asset_id, "frame_extraction")? {
            return Err(MediaMindError::InvalidInput(
                "This video is already queued or being indexed".into(),
            ));
        }

        let _ = EmbeddingRepository::new(&db).delete_by_asset(asset_id);
        let _ = FrameRepository::new(&db).delete_by_asset(asset_id);
        let _ = TranscriptRepository::new(&db).replace_for_asset(asset_id, &[]);
        let _ = MediaAssetRepository::new(&db).set_ai_indexed(asset_id, false);

        TaskRepository::new(&db).create(
            "frame_extraction",
            Some(asset_id),
            Some(asset.source_id.as_str()),
        )?
    };

    state.task_engine.start().await;
    Ok(task_id)
}
