//! Task management commands

use crate::db::models::IndexProgress;
use crate::error::MediaMindError;
use crate::AppState;
use std::sync::Arc;
use tauri::State;

/// Start the indexing task queue
#[tauri::command]
pub async fn start_indexing(state: State<'_, Arc<AppState>>) -> Result<i64, MediaMindError> {
    let queued = state.task_engine.queue_indexing()?;
    state.task_engine.start().await;
    Ok(queued)
}

/// Stop the indexing task queue
#[tauri::command]
pub async fn stop_indexing(state: State<'_, Arc<AppState>>) -> Result<(), MediaMindError> {
    state.task_engine.stop().await;
    Ok(())
}

/// Get current indexing progress
#[tauri::command]
pub async fn get_index_progress(
    state: State<'_, Arc<AppState>>,
) -> Result<IndexProgress, MediaMindError> {
    state.task_engine.index_progress().await
}

/// Check if indexing is currently running
#[tauri::command]
pub async fn is_indexing(state: State<'_, Arc<AppState>>) -> Result<bool, MediaMindError> {
    Ok(state.task_engine.is_running().await)
}
