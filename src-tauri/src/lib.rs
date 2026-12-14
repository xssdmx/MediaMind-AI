//! MediaMind AI - Rust Backend Library
//!
//! Core modules for local-first AI media management:
//! - db: SQLite database layer with schema and repositories
//! - scanner: File system scanning and incremental detection
//! - metadata: EXIF and media metadata extraction
//! - thumbnail: Image/video thumbnail generation
//! - ai: AI inference layer (CLIP embeddings via ONNX Runtime)
//! - search: Hybrid search engine (vector + metadata + text)
//! - task: Background task engine for indexing
//! - fs: File system utilities and multi-volume support
//! - commands: Tauri IPC commands exposed to frontend

pub mod ai;
pub mod commands;
pub mod db;
pub mod error;
pub mod ffmpeg;
pub mod fs;
pub mod logging;
pub mod metadata;
pub mod process;
pub mod scanner;
pub mod search;
pub mod task;
pub mod thumbnail;
pub mod video;

pub use error::MediaMindError;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Emitter, Manager};
use tracing_subscriber::prelude::*;
use tracing_subscriber::EnvFilter;
/// Shared application state
pub struct AppState {
    pub db: Arc<tokio::sync::RwLock<db::database::Database>>,
    pub task_engine: Arc<task::engine::TaskEngine>,
    pub config_path: String,
}

impl AppState {
    pub fn new(db_path: &str, config_path: &str) -> Result<Self, MediaMindError> {
        let db = db::database::Database::new(db_path)?;

        // Crash recovery: any task left `running` by a previous session goes
        // back to `pending` so it can be resumed on the next start.
        if let Err(e) = db::repository::TaskRepository::new(&db).reset_running() {
            tracing::warn!("Failed to reset running tasks on startup: {}", e);
        }

        let task_engine = task::engine::TaskEngine::new(db.clone());

        Ok(Self {
            db: Arc::new(tokio::sync::RwLock::new(db)),
            task_engine: Arc::new(task_engine),
            config_path: config_path.to_string(),
        })
    }
}

/// Get default database path
fn default_db_path() -> PathBuf {
    let data_dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let app_dir = data_dir.join("MediaMind-AI");
    std::fs::create_dir_all(&app_dir).ok();
    app_dir.join("mediamind.db")
}

/// Get default config path
fn default_config_path() -> PathBuf {
    let data_dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let app_dir = data_dir.join("MediaMind-AI");
    std::fs::create_dir_all(&app_dir).ok();
    app_dir.join("config.json")
}

/// Tauri application entry point
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize tracing. The registry keeps the usual stderr output (useful
    // with `RUST_LOG` and during development) and adds a ring-buffer layer
    // that streams the same events into the Task Center terminal, so a
    // packaged build can still show why something failed.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .with(logging::AppLogLayer::new())
        .try_init();

    // Get paths
    let db_path = default_db_path();
    let config_path = default_config_path();

    tracing::info!("Starting MediaMind AI");
    tracing::info!("Database: {}", db_path.display());

    // Create app state
    let app_state = AppState::new(
        db_path.to_string_lossy().as_ref(),
        config_path.to_string_lossy().as_ref(),
    )
    .expect("Failed to initialize app state");

    let shared_state = Arc::new(app_state);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .manage(shared_state.clone())
        .setup(|app| {
            #[cfg(debug_assertions)]
            {
                let window = app.get_webview_window("main").unwrap();
                window.open_devtools();
            }

            // Stream log lines to the Task Center terminal.
            logging::attach(app.handle().clone());

            // Forward background task events (including per-frame video
            // progress) to the webview. Without this the engine's broadcast
            // channel has no consumer.
            let app_handle = app.handle().clone();
            let state = app.state::<Arc<AppState>>().inner().clone();
            let mut events = state.task_engine.event_receiver();
            tauri::async_runtime::spawn(async move {
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            let _ = app_handle.emit("task-event", &event);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Source management
            commands::sources::add_source,
            commands::sources::list_sources,
            commands::sources::remove_source,
            commands::sources::scan_source,
            commands::sources::toggle_source_enabled,
            commands::sources::check_path,
            commands::sources::list_directory,
            // Asset management
            commands::assets::get_assets,
            commands::assets::get_asset,
            commands::assets::get_asset_path,
            commands::assets::get_asset_count,
            commands::assets::get_asset_folders,
            commands::assets::get_duplicates,
            commands::assets::toggle_favorite,
            commands::assets::is_favorite,
            commands::assets::get_favorites,
            commands::assets::set_favorites,
            commands::models::get_model_catalog,
            commands::models::download_model,
            commands::models::remove_model,
            commands::models::verify_model,
            commands::models::reload_manifest,
            commands::assets::get_timeline,
            commands::assets::get_assets_by_ids,
            commands::assets::get_asset_index_status,
            commands::assets::get_asset_tags,
            commands::assets::set_asset_tags,
            commands::assets::remove_asset_tag,
            // AI auto-tagging
            commands::tags::get_auto_tag_settings,
            commands::tags::save_auto_tag_settings,
            commands::tags::start_auto_tagging,
            commands::tags::regenerate_auto_tags,
            // Face analysis
            commands::face::start_face_analysis,
            commands::face::get_face_settings,
            commands::face::save_face_settings,
            commands::face::get_face_stats,
            commands::face::list_people,
            commands::face::get_person,
            commands::face::get_person_assets,
            commands::face::merge_people,
            commands::face::remove_face_from_person,
            commands::face::ignore_face,
            commands::face::get_asset_faces,
            commands::face::recluster_faces,
            commands::face::rename_person,
            commands::face::move_person,
            // Search
            commands::search::search,
            commands::search::suggest,
            commands::search::find_similar,
            commands::search::list_search_history,
            commands::search::clear_search_history,
            commands::search::delete_search_history,
            // Tasks
            commands::tasks::start_indexing,
            commands::tasks::stop_indexing,
            commands::tasks::cancel_indexing,
            commands::tasks::queue_indexing_range,
            commands::tasks::queue_single_asset,
            commands::tasks::retry_failed_tasks,
            commands::tasks::dismiss_failed_task,
            commands::tasks::retry_failed_task,
            commands::tasks::get_index_progress,
            commands::tasks::is_indexing,
            commands::tasks::get_task_center,
            commands::tasks::set_task_type_paused,
            commands::tasks::list_recent_tasks,
            commands::tasks::list_failed_tasks,
            commands::tasks::get_performance_settings,
            commands::tasks::set_performance_mode,
            // Diagnostics
            logging::get_logs,
            logging::clear_logs,
            // Video indexing
            commands::video::get_video_settings,
            commands::video::set_video_settings,
            commands::video::get_movie_meta,
            commands::video::reindex_video,
            // Collections
            commands::collections::create_collection,
            commands::collections::list_collections,
            commands::collections::delete_collection,
            commands::collections::rename_collection,
            commands::collections::get_collection,
            commands::collections::add_to_collection,
            commands::collections::add_assets_to_collection,
            commands::collections::remove_from_collection,
            commands::collections::get_collection_items,
            commands::collections::export_assets,
            // Smart collections
            commands::collections::create_smart_collection,
            commands::collections::update_smart_collection,
            commands::collections::delete_smart_collection,
            commands::collections::list_smart_collections,
            commands::collections::get_smart_collection,
            commands::collections::list_smart_collection_assets,
            commands::collections::refresh_smart_collection,
            commands::collections::preview_smart_collection,
            // System
            commands::system::get_stats,
            commands::system::get_app_data_dir,
            commands::system::check_ffmpeg,
            commands::system::install_ffmpeg,
            commands::system::check_ffprobe,
            commands::system::get_model_info,
            commands::system::import_model_file,
            commands::system::import_tokenizer_file,
            commands::system::backup_database,
            commands::system::get_storage_paths,
            commands::system::cleanup_orphans,
            commands::system::reveal_in_file_manager,
            commands::system::open_path_with,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
