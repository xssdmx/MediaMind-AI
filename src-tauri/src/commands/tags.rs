//! AI auto-tagging commands: settings, batch run, and per-asset regenerate.
//!
//! The heavy work (loading ONNX, scoring every stored image vector) runs in the
//! background task engine so the UI stays responsive. `start_auto_tagging`
//! enqueues a single `tag_auto` task; `regenerate_auto_tags` re-tags one asset
//! inline for the detail-panel button.

use crate::ai::tag_settings::{self, AutoTagSettings};
use crate::ai::tagger;
use crate::error::MediaMindError;
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct AutoTagStartResult {
    /// Tasks actually queued (0 if a pass was already running).
    pub queued: i64,
    /// Assets that have at least one stored image vector, i.e. are taggable.
    pub available: i64,
}

#[tauri::command]
pub async fn get_auto_tag_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<AutoTagSettings, MediaMindError> {
    let db = state.db.read().await;
    Ok(tag_settings::load(&db))
}

#[tauri::command]
pub async fn save_auto_tag_settings(
    state: State<'_, Arc<AppState>>,
    settings: AutoTagSettings,
) -> Result<AutoTagSettings, MediaMindError> {
    let db = state.db.read().await;
    tag_settings::save(&db, &settings)
}

/// Queue a whole-library auto-tagging pass. With `force`, every existing AI tag
/// is dropped first so the library is re-tagged from scratch; otherwise only
/// assets that still lack an AI tag are processed (incremental).
#[tauri::command]
pub async fn start_auto_tagging(
    state: State<'_, Arc<AppState>>,
    force: Option<bool>,
) -> Result<AutoTagStartResult, MediaMindError> {
    let force = force.unwrap_or(false);
    let queued = state.task_engine.queue_auto_tagging(force)?;
    if queued > 0 || state.task_engine.auto_tagging_active()? {
        state.task_engine.start().await;
    }
    let available = {
        let db = state.db.read().await;
        db.with_conn(|conn| {
            conn.query_row(
                "SELECT COUNT(DISTINCT asset_id) FROM media_embedding WHERE model_id = ?1",
                rusqlite::params![crate::ai::embedding::MODEL_ID],
                |row| row.get(0),
            )
        })?
    };
    Ok(AutoTagStartResult { queued, available })
}

/// Re-run the tagger for a single asset (the "regenerate" button in the detail
/// panel) and return how many AI tags were written.
#[tauri::command]
pub async fn regenerate_auto_tags(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<i64, MediaMindError> {
    let (settings, db) = {
        let guard = state.db.read().await;
        let settings = tag_settings::load(&guard);
        (settings, guard.clone())
    };
    if !settings.enabled {
        return Err(MediaMindError::InvalidInput(
            "Enable AI auto-tagging in Settings first".to_string(),
        ));
    }
    let count = tokio::task::spawn_blocking(move || tagger::retag_asset(&db, asset_id, &settings))
        .await
        .map_err(|e| MediaMindError::Task(format!("regenerate_auto_tags panicked: {e}")))??;
    Ok(count)
}
