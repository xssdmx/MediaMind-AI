//! Source management commands

use crate::db::models::{MediaSource, MediaSourceInfo};
use crate::db::repository::MediaSourceRepository;
use crate::error::MediaMindError;
use crate::fs::volume::{generate_source_id, get_volume_id};
use crate::scanner::scanner::{MediaScanner, ScanConfig};
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::{Emitter, State};

#[derive(Debug, Serialize)]
pub struct AddSourceResult {
    pub success: bool,
    pub source_id: Option<String>,
    pub message: String,
}

/// Add a new media source (directory to scan)
#[tauri::command]
pub async fn add_source(
    state: State<'_, Arc<AppState>>,
    path: String,
    display_name: Option<String>,
) -> Result<AddSourceResult, MediaMindError> {
    let path_exists = std::path::Path::new(&path).exists();
    if !path_exists {
        return Ok(AddSourceResult {
            success: false,
            source_id: None,
            message: format!("Path does not exist: {}", path),
        });
    }

    // Generate unique source ID
    let source_id = generate_source_id(&path);
    let volume_id = get_volume_id(std::path::Path::new(&path));

    let source = MediaSource {
        id: source_id.clone(),
        root_path: path,
        volume_id,
        display_name,
        source_type: "local".to_string(),
        status: "online".to_string(),
        created_at: chrono::Utc::now().timestamp(),
        last_scan_at: None,
        enabled: true,
    };

    let db = state.db.read().await;
    let repo = MediaSourceRepository::new(&db);

    // Check if source already exists
    if repo.get(&source_id)?.is_some() {
        return Ok(AddSourceResult {
            success: false,
            source_id: Some(source_id),
            message: "This directory has already been added as a source".to_string(),
        });
    }

    repo.insert(&source)?;

    Ok(AddSourceResult {
        success: true,
        source_id: Some(source_id),
        message: "Source added successfully".to_string(),
    })
}

/// List all media sources
#[tauri::command]
pub async fn list_sources(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<MediaSourceInfo>, MediaMindError> {
    let db = state.db.read().await;
    let repo = MediaSourceRepository::new(&db);
    let mut sources = repo.list_with_info()?;

    // Reflect the actual availability of each source's root path. A USB drive
    // that has been ejected must not keep showing as "online" just because the
    // row was created while it was mounted.
    for info in &mut sources {
        let online = std::path::Path::new(&info.source.root_path).exists();
        let new_status = if online { "online" } else { "offline" };
        if info.source.status != new_status {
            info.source.status = new_status.to_string();
            let _ = db.with_conn(|conn| {
                conn.execute(
                    "UPDATE media_source SET status = ?1 WHERE id = ?2",
                    rusqlite::params![new_status, info.source.id],
                )
            });
        }
    }

    Ok(sources)
}

/// Remove a media source
#[tauri::command]
pub async fn remove_source(
    state: State<'_, Arc<AppState>>,
    source_id: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    // Remove the source's assets first so stats/grids stay consistent.
    crate::db::repository::MediaAssetRepository::new(&db).delete_by_source(&source_id)?;
    let repo = MediaSourceRepository::new(&db);
    repo.delete(&source_id)
}

/// Toggle whether a source is included in browse/search/timeline.
#[tauri::command]
pub async fn toggle_source_enabled(
    state: State<'_, Arc<AppState>>,
    source_id: String,
    enabled: bool,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE media_source SET enabled = ?1 WHERE id = ?2",
            rusqlite::params![enabled as i64, source_id],
        )?;
        Ok(())
    })?;

    // Disabling a source means its files are out of scope. Drop the pending
    // work for it so the task engine stops trying to read a volume that may
    // already be ejected — otherwise the user just accumulates failure rows.
    if !enabled {
        let _ = crate::db::repository::TaskRepository::new(&db)
            .delete_pending_by_source(&source_id);
    }
    Ok(())
}

/// Start scanning a source directory
#[tauri::command]
pub async fn scan_source(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    source_id: String,
) -> Result<(), MediaMindError> {
    // Clone what we need for the async task
    let source_id_clone = source_id.clone();
    let db = state.db.read().await.clone();
    let task_engine = state.task_engine.clone();
    let scanner = MediaScanner::new(db.clone(), ScanConfig::default());

    // Get source info
    let source_root = {
        let repo = MediaSourceRepository::new(&db);
        let source = repo
            .get(&source_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Source {} not found", source_id)))?;
        source.root_path
    };

    // Run scan asynchronously
    tokio::spawn(async move {
        let app_clone = app.clone();
        let db_for_update = db;

        // Emit scan start event
        let _ = app_clone.emit("scan-started", &source_id_clone);

        let result = scanner.scan_directory(
            &source_id_clone,
            &source_root,
            Some(&|progress| {
                let _ = app_clone.emit("scan-progress", &progress);
            }),
        );

        // Record scan completion time on the source.
        if result.is_ok() {
            if let Ok(Some(mut source)) =
                MediaSourceRepository::new(&db_for_update).get(&source_id_clone)
            {
                source.last_scan_at = Some(chrono::Utc::now().timestamp());
                let _ = MediaSourceRepository::new(&db_for_update).update(&source);
            }

            // Queue thumbnail/metadata/embedding work for anything new or
            // changed and start the engine so the grid gets cached thumbnails
            // automatically instead of loading original files.
            if let Ok(queued) = task_engine.queue_indexing() {
                if queued > 0 {
                    task_engine.start().await;
                }
            }
        }

        let _ = app_clone.emit("scan-completed", &result.map(|_| "success".to_string()));
    });

    Ok(())
}

/// Check if a path exists and is accessible
#[tauri::command]
pub async fn check_path(path: String) -> Result<bool, MediaMindError> {
    Ok(std::path::Path::new(&path).exists())
}

/// Get directory contents for browser
#[tauri::command]
pub async fn list_directory(path: String) -> Result<Vec<DirEntry>, MediaMindError> {
    let mut entries = Vec::new();
    let root = std::path::Path::new(&path);

    if !root.exists() {
        return Err(MediaMindError::NotFound(format!(
            "Path not found: {}",
            path
        )));
    }

    for entry in std::fs::read_dir(root)? {
        if let Ok(entry) = entry {
            let file_type = entry.file_type()?;
            let is_dir = file_type.is_dir();
            let name = entry.file_name().to_string_lossy().to_string();
            let full_path = entry.path().to_string_lossy().to_string();
            let metadata = entry.metadata().ok();
            let size = metadata.as_ref().map(|m| m.len() as i64).unwrap_or(0);
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);

            entries.push(DirEntry {
                name,
                full_path,
                is_dir,
                size,
                modified,
            });
        }
    }

    // Sort: directories first, then alphabetically
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

#[derive(Debug, Serialize)]
pub struct DirEntry {
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub size: i64,
    pub modified: Option<i64>,
}
