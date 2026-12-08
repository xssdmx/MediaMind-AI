//! System commands

use crate::db::database::{Database, DbStats};
use crate::error::MediaMindError;
use crate::AppState;
use std::sync::Arc;
use tauri::State;

/// Get application and database stats
#[tauri::command]
pub async fn get_stats(state: State<'_, Arc<AppState>>) -> Result<DbStats, MediaMindError> {
    let db = state.db.read().await;
    db.stats()
}

/// Get application data directory
#[tauri::command]
pub async fn get_app_data_dir() -> Result<String, MediaMindError> {
    let dirs = dirs::data_dir()
        .ok_or_else(|| MediaMindError::Config("Could not determine data directory".to_string()))?;
    let app_dir = dirs.join("MediaMind-AI");
    Ok(app_dir.to_string_lossy().to_string())
}

/// Check if FFmpeg is available
#[tauri::command]
pub async fn check_ffmpeg() -> Result<bool, MediaMindError> {
    Ok(std::process::Command::new("ffmpeg")
        .args(["-version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false))
}

/// Check if ffprobe is available
#[tauri::command]
pub async fn check_ffprobe() -> Result<bool, MediaMindError> {
    Ok(std::process::Command::new("ffprobe")
        .args(["-version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false))
}

/// Get available AI models info
#[tauri::command]
pub async fn get_model_info() -> Result<ModelInfo, MediaMindError> {
    let model_dir = crate::ai::model::default_model_dir();
    let manager = crate::ai::model::ModelManager::new(&model_dir);
    let missing = manager.check_prerequisites()?;

    Ok(ModelInfo {
        model_dir: model_dir.to_string_lossy().to_string(),
        missing_models: missing.clone(),
        models_available: missing.is_empty(),
    })
}

#[derive(Debug, serde::Serialize)]
pub struct ModelInfo {
    pub model_dir: String,
    pub missing_models: Vec<String>,
    pub models_available: bool,
}

/// Backup database to a file
#[tauri::command]
pub async fn backup_database(
    state: State<'_, Arc<AppState>>,
    backup_path: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    db.backup(&backup_path)
}
