//! System commands

use crate::db::database::DbStats;
use crate::error::MediaMindError;
use crate::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;

/// Storage locations shown in Settings → Storage so the user can see where
/// their cache, DB, and model files actually live — and how big they are.
#[derive(Debug, Serialize)]
pub struct StoragePaths {
    pub data_dir: String,
    pub db_path: String,
    pub db_size_bytes: u64,
    pub thumbnails_dir: String,
    pub thumbnails_size_bytes: u64,
    pub models_dir: String,
    pub models_size_bytes: u64,
    pub config_path: String,
}

/// The directory every runtime cache (DB, thumbnails, models) lives under.
/// Mirrors `default_db_path()` in lib.rs.
fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MediaMind-AI")
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    let Some(rd) = std::fs::read_dir(path).ok() else {
        return 0;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() {
            total += p.metadata().map(|m| m.len()).unwrap_or(0);
        } else if p.is_dir() {
            total += dir_size(&p);
        }
    }
    total
}

#[tauri::command]
pub async fn get_storage_paths(
    state: State<'_, Arc<AppState>>,
) -> Result<StoragePaths, MediaMindError> {
    let data_dir = app_data_dir();
    let db_path = data_dir.join("mediamind.db");
    // Use the same helpers the caches themselves use, so the paths shown here
    // are exactly where files are written.
    let thumbnails_dir = crate::thumbnail::thumbnail::default_thumbnail_dir();
    let models_dir = crate::ai::model::default_model_dir();
    let config_path = PathBuf::from(&state.config_path);

    let db_size = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let thumbs_size = if thumbnails_dir.exists() {
        dir_size(&thumbnails_dir)
    } else {
        0
    };
    let models_size = if models_dir.exists() {
        dir_size(&models_dir)
    } else {
        0
    };

    Ok(StoragePaths {
        data_dir: data_dir.to_string_lossy().to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        db_size_bytes: db_size,
        thumbnails_dir: thumbnails_dir.to_string_lossy().to_string(),
        thumbnails_size_bytes: thumbs_size,
        models_dir: models_dir.to_string_lossy().to_string(),
        models_size_bytes: models_size,
        config_path: config_path.to_string_lossy().to_string(),
    })
}

/// Delete orphaned DB rows and cache files that reference assets which are
/// no longer in the library (removed via "Remove source" or file delete).
/// Reports what was removed so the user knows what changed.
#[derive(Debug, Serialize)]
pub struct CleanupReport {
    pub orphan_frames_deleted: i64,
    pub orphan_embeddings_deleted: i64,
    pub orphan_transcripts_deleted: i64,
    pub orphan_movie_meta_deleted: i64,
    pub orphan_thumb_files_deleted: i64,
    pub completed_tasks_deleted: i64,
}

#[tauri::command]
pub async fn cleanup_orphans(
    state: State<'_, Arc<AppState>>,
) -> Result<CleanupReport, MediaMindError> {
    let db = state.db.read().await;
    let conn = db.conn();
    let mut out = CleanupReport {
        orphan_frames_deleted: 0,
        orphan_embeddings_deleted: 0,
        orphan_transcripts_deleted: 0,
        orphan_movie_meta_deleted: 0,
        orphan_thumb_files_deleted: 0,
        completed_tasks_deleted: 0,
    };

    // 1. DB rows pointing at assets that no longer exist.
    out.orphan_frames_deleted = conn.lock().execute(
        "DELETE FROM media_frame WHERE asset_id NOT IN (SELECT id FROM media_asset)",
        [],
    )? as i64;
    out.orphan_embeddings_deleted = conn.lock().execute(
        "DELETE FROM media_embedding WHERE asset_id NOT IN (SELECT id FROM media_asset)",
        [],
    )? as i64;
    out.orphan_transcripts_deleted = conn.lock().execute(
        "DELETE FROM media_transcript WHERE asset_id NOT IN (SELECT id FROM media_asset)",
        [],
    )? as i64;
    out.orphan_movie_meta_deleted = conn.lock().execute(
        "DELETE FROM media_movie_meta WHERE asset_id NOT IN (SELECT id FROM media_asset)",
        [],
    )? as i64;
    out.completed_tasks_deleted =
        conn.lock()
            .execute("DELETE FROM media_task WHERE status = 'completed'", [])? as i64;

    // 2. Thumbnail files on disk that are no longer referenced. We can't
    //    reliably match every file — the table stores relative paths, not the
    //    thumbnail basenames — so we delete any file inside the cache
    //    directory whose asset_id prefix is not present in media_asset.
    let dir = crate::thumbnail::thumbnail::default_thumbnail_dir();
    if dir.is_dir() {
        let asset_ids: std::collections::HashSet<i64> = {
            let guard = conn.lock();
            let mut stmt = guard.prepare("SELECT id FROM media_asset")?;
            let rows = stmt.query_map([], |row| row.get::<_, i64>(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };

        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if let Some(prefix) = name.split('_').next() {
                    if let Ok(id) = prefix.parse::<i64>() {
                        if !asset_ids.contains(&id) {
                            let _ = std::fs::remove_file(entry.path());
                            out.orphan_thumb_files_deleted += 1;
                        }
                    }
                }
            }
        }
    }

    Ok(out)
}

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
    let found = match crate::ffmpeg::probe() {
        Some(path) => path,
        None => return Ok(false),
    };

    // Drop a managed binary that no longer runs so it does not shadow the
    // working system install on every later ffmpeg call.
    if let Some(managed) = crate::ffmpeg::local_binary("ffmpeg") {
        if managed != found {
            let _ = std::fs::remove_file(&managed);
        }
    }

    Ok(true)
}

/// Check if ffprobe is available
#[tauri::command]
pub async fn check_ffprobe() -> Result<bool, MediaMindError> {
    Ok(crate::process::command("ffprobe")
        .args(["-version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false))
}

/// Download and install a static FFmpeg build into the app data directory, so
/// video features work without the user opening a terminal.
#[tauri::command]
pub async fn install_ffmpeg() -> Result<crate::ffmpeg::FfmpegInstallResult, MediaMindError> {
    crate::ffmpeg::install().await
}

/// Get available AI models info
#[tauri::command]
pub async fn get_model_info() -> Result<ModelInfo, MediaMindError> {
    let model_dir = crate::ai::model::default_model_dir();
    let manager = crate::ai::model::ModelManager::new(&model_dir);
    let missing = manager.check_prerequisites()?;
    let tokenizer_installed = model_dir.join("tokenizer.json").is_file();
    let (runtime_state, runtime_error) = crate::ai::runtime::current_state(&model_dir);

    Ok(ModelInfo {
        model_dir: model_dir.to_string_lossy().to_string(),
        ai_enabled: cfg!(feature = "ai"),
        runtime_state: runtime_state.as_str().to_string(),
        runtime_error,
        missing_models: missing.clone(),
        models_available: missing.is_empty() && tokenizer_installed,
        models: manager.statuses(),
        tokenizer_installed,
    })
}

#[derive(Debug, serde::Serialize)]
pub struct ModelInfo {
    pub model_dir: String,
    /// Whether this build includes the ONNX inference runtime (`--features ai`).
    /// Without it the app can only produce thumbnails, no embeddings.
    pub ai_enabled: bool,
    /// `disabled` | `not_installed` | `ready` | `error`.
    pub runtime_state: String,
    /// Why the runtime failed to initialize/load, when `runtime_state` is `error`.
    pub runtime_error: Option<String>,
    pub missing_models: Vec<String>,
    pub models_available: bool,
    pub models: Vec<crate::ai::model::ModelFileStatus>,
    pub tokenizer_installed: bool,
}

/// Import a model file (.onnx) chosen by the user into the models directory.
#[tauri::command]
pub async fn import_model_file(
    model_id: String,
    source_path: String,
) -> Result<String, MediaMindError> {
    let manager = crate::ai::model::ModelManager::new(&crate::ai::model::default_model_dir());
    let dest = manager.import_model_file(&model_id, std::path::Path::new(&source_path))?;
    Ok(dest.to_string_lossy().to_string())
}

/// Import a tokenizer.json chosen by the user into the models directory.
#[tauri::command]
pub async fn import_tokenizer_file(source_path: String) -> Result<String, MediaMindError> {
    let manager = crate::ai::model::ModelManager::new(&crate::ai::model::default_model_dir());
    let dest = manager.import_tokenizer(std::path::Path::new(&source_path))?;
    Ok(dest.to_string_lossy().to_string())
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

/// Reveal a file in the system file manager (select it where supported).
///
/// "Open" alone launches the default app; this is the "show me where this file
/// lives" action the detail panel's Explore button needs.
#[tauri::command]
pub async fn reveal_in_file_manager(path: String) -> Result<(), MediaMindError> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(MediaMindError::NotFound(format!(
            "File not found: {}",
            path
        )));
    }

    #[cfg(target_os = "windows")]
    {
        // explorer frequently returns a non-zero exit code even on success, so
        // we only care that the process launched.
        crate::process::command("explorer")
            .arg("/select,")
            .arg(&path)
            .spawn()
            .map_err(|e| MediaMindError::Config(format!("Failed to open Explorer: {}", e)))?;
    }
    #[cfg(target_os = "macos")]
    {
        crate::process::command("open")
            .arg("-R")
            .arg(&path)
            .spawn()
            .map_err(|e| MediaMindError::Config(format!("Failed to open Finder: {}", e)))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = p
            .parent()
            .map(|d| d.to_path_buf())
            .unwrap_or_else(|| p.to_path_buf());
        crate::process::command("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| MediaMindError::Config(format!("Failed to open file manager: {}", e)))?;
    }

    Ok(())
}

/// Open a file with the system default app, or with a specific executable when
/// `program` is provided (configured per media type in Settings).
#[tauri::command]
pub async fn open_path_with(path: String, program: Option<String>) -> Result<(), MediaMindError> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(MediaMindError::NotFound(format!(
            "File not found: {}",
            path
        )));
    }

    let program = program.as_deref().map(str::trim).filter(|s| !s.is_empty());

    // On macOS an "app" is a .app bundle directory, which cannot be executed
    // directly with the file as an argument — it must be launched via
    // `open -a <bundle> <file>`. This is the fix for choosing an app from
    // /Applications in Settings and having nothing happen.
    #[cfg(target_os = "macos")]
    {
        if let Some(prog) = program {
            let is_bundle =
                std::path::Path::new(prog).is_dir() || prog.to_lowercase().ends_with(".app");
            let mut cmd = if is_bundle {
                let mut c = crate::process::command("open");
                c.arg("-a").arg(prog);
                c
            } else {
                crate::process::command(prog)
            };
            cmd.arg(&path).spawn().map_err(|e| {
                MediaMindError::Config(format!("Failed to launch '{}': {}", prog, e))
            })?;
        } else {
            crate::process::command("open")
                .arg(&path)
                .spawn()
                .map_err(|e| MediaMindError::Config(format!("Failed to open file: {}", e)))?;
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        match program {
            Some(prog) => {
                crate::process::command(prog)
                    .arg(&path)
                    .spawn()
                    .map_err(|e| {
                        MediaMindError::Config(format!("Failed to launch '{}': {}", prog, e))
                    })?;
            }
            None => {
                #[cfg(target_os = "windows")]
                {
                    crate::process::command("explorer")
                        .arg(&path)
                        .spawn()
                        .map_err(|e| {
                            MediaMindError::Config(format!("Failed to open file: {}", e))
                        })?;
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    crate::process::command("xdg-open")
                        .arg(&path)
                        .spawn()
                        .map_err(|e| {
                            MediaMindError::Config(format!("Failed to open file: {}", e))
                        })?;
                }
            }
        }
    }

    Ok(())
}
