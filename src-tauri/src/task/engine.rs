//! Background task engine
//!
//! Manages async processing of indexing tasks: thumbnails, embeddings, etc.

use crate::db::database::Database;
use crate::db::models::{AiModel, IndexProgress, MediaTask};
use crate::db::repository::{AiModelRepository, MediaSourceRepository, TaskRepository};
use crate::error::MediaMindError;
use crate::search::vector_store::{SqliteVectorStore, VectorStore};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use tokio::sync::RwLock;

/// Task status event
#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "type")]
pub enum TaskEvent {
    Started {
        task_type: String,
    },
    Progress {
        task_type: String,
        progress: f64,
        current: Option<String>,
    },
    Completed {
        task_type: String,
        asset_id: Option<i64>,
    },
    Failed {
        task_type: String,
        asset_id: Option<i64>,
        error: String,
    },
    IndexState {
        progress: IndexProgress,
    },
}

/// Background task engine
pub struct TaskEngine {
    db: Database,
    state: Arc<RwLock<EngineState>>,
    event_tx: broadcast::Sender<TaskEvent>,
    pub event_rx: broadcast::Receiver<TaskEvent>,
}

#[derive(Debug, Default)]
struct EngineState {
    is_running: bool,
    current_task: Option<TaskInfo>,
    total_processed: i64,
}

#[derive(Debug, Clone)]
struct TaskInfo {
    task_type: String,
    asset_id: Option<i64>,
    started_at: Instant,
}

impl TaskEngine {
    pub fn new(db: Database) -> Self {
        let (event_tx, event_rx) = broadcast::channel(1000);

        Self {
            db,
            state: Arc::new(RwLock::new(EngineState::default())),
            event_tx,
            event_rx,
        }
    }

    pub fn event_sender(&self) -> broadcast::Sender<TaskEvent> {
        self.event_tx.clone()
    }

    /// Start processing tasks (non-blocking - runs in background)
    pub async fn start(&self) {
        {
            let mut state = self.state.write().await;
            if state.is_running {
                return;
            }
            state.is_running = true;
        }

        // Recover any work left `running` by a previous crash/shutdown so it is
        // picked up again instead of being stranded.
        if let Err(e) = TaskRepository::new(&self.db).reset_running() {
            tracing::warn!("Failed to reset running tasks: {}", e);
        }

        let db = self.db.clone();
        let state = self.state.clone();
        let event_tx = self.event_tx.clone();

        tokio::spawn(async move {
            loop {
                let is_running = state.read().await.is_running;
                if !is_running {
                    break;
                }

                // Get next pending task
                let task_repo = TaskRepository::new(&db);
                let next_tasks = match task_repo.get_next(None, 5) {
                    Ok(tasks) if !tasks.is_empty() => tasks,
                    _ => {
                        // No tasks available, sleep a bit
                        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                        continue;
                    }
                };

                for task in next_tasks {
                    let is_running = state.read().await.is_running;
                    if !is_running {
                        break;
                    }

                    let _ = Self::process_task(&db, &task, &event_tx, &state).await;
                }
            }
        });
    }

    /// Stop the task engine
    pub async fn stop(&self) {
        let mut state = self.state.write().await;
        state.is_running = false;
        state.current_task = None;
    }

    /// Check if engine is running
    pub async fn is_running(&self) -> bool {
        self.state.read().await.is_running
    }

    /// Queue tasks for all unindexed assets.
    ///
    /// Skips assets that already have a pending/running task of the same type so
    /// repeated "start indexing" does not create duplicates.
    pub fn queue_indexing(&self) -> Result<i64, MediaMindError> {
        let asset_repo = crate::db::repository::MediaAssetRepository::new(&self.db);
        let task_repo = TaskRepository::new(&self.db);

        // Only queue embedding work when a usable image model exists. Otherwise
        // every photo would fail, which is noisy and misleading.
        let model_manager = Arc::new(crate::ai::model::ModelManager::new(
            &crate::ai::model::default_model_dir(),
        ));
        let can_embed = crate::ai::embedding::EmbeddingGenerator::new(model_manager)
            .can_generate_image_embeddings();

        let unindexed = asset_repo.get_unindexed(i64::MAX)?;
        let mut queued = 0i64;

        for asset in &unindexed {
            let Some(asset_id) = asset.id else { continue };

            // Queue thumbnail task
            if !task_repo.active_exists(asset_id, "thumbnail")? {
                let _ = task_repo.create("thumbnail", Some(asset_id), Some(&asset.source_id));
            }

            // Queue embedding task for photos
            if can_embed
                && asset.media_type == "photo"
                && !task_repo.active_exists(asset_id, "embedding")?
            {
                let _ = task_repo.create("embedding", Some(asset_id), Some(&asset.source_id));
            }

            // Queue frame extraction + embedding for videos
            if asset.media_type == "video" {
                if !task_repo.active_exists(asset_id, "frame_extraction")? {
                    let _ = task_repo.create(
                        "frame_extraction",
                        Some(asset_id),
                        Some(&asset.source_id),
                    );
                }
                if can_embed && !task_repo.active_exists(asset_id, "embedding")? {
                    let _ = task_repo.create("embedding", Some(asset_id), Some(&asset.source_id));
                }
            }

            queued += 1;
        }

        Ok(queued)
    }

    /// Get current index progress
    pub async fn index_progress(&self) -> Result<IndexProgress, MediaMindError> {
        let asset_repo = crate::db::repository::MediaAssetRepository::new(&self.db);
        let total = asset_repo.count(None)?;
        let pending = asset_repo.count_unindexed()?;
        let indexed = total - pending;

        let pct = if total > 0 {
            (indexed as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        let state = self.state.read().await;

        Ok(IndexProgress {
            total_assets: total,
            indexed_assets: indexed,
            pending_assets: pending,
            current_task: state.current_task.as_ref().map(|t| t.task_type.clone()),
            current_file: None,
            percentage: pct,
            is_running: state.is_running,
        })
    }

    /// Process a single task (placeholder - will be filled with actual processing)
    async fn process_task(
        db: &Database,
        task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
        state: &Arc<RwLock<EngineState>>,
    ) -> Result<(), MediaMindError> {
        let task_repo = TaskRepository::new(db);
        let task_id = task.id.unwrap_or(0);

        // Mark task as running
        task_repo.update_status(task_id, "running", None)?;

        // Publish start event
        let _ = event_tx.send(TaskEvent::Started {
            task_type: task.task_type.clone(),
        });

        // Update state
        {
            let mut s = state.write().await;
            s.current_task = Some(TaskInfo {
                task_type: task.task_type.clone(),
                asset_id: task.asset_id,
                started_at: Instant::now(),
            });
        }

        // Execute task based on type
        let result = match task.task_type.as_str() {
            "thumbnail" => Self::process_thumbnail(db, task).await,
            "embedding" => Self::process_embedding(db, task).await,
            "frame_extraction" => Self::process_frame_extraction(db, task).await,
            _ => Ok(()), // Skip unknown task types
        };

        match result {
            Ok(_) => {
                task_repo.update_status(task_id, "completed", None)?;
                task_repo.set_progress(task_id, 100.0)?;

                let _ = event_tx.send(TaskEvent::Completed {
                    task_type: task.task_type.clone(),
                    asset_id: task.asset_id,
                });

                // Mark asset as AI indexed if embedding completed
                if task.task_type == "embedding" {
                    if let Some(asset_id) = task.asset_id {
                        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
                        let _ = asset_repo.set_ai_indexed(asset_id, true);
                    }
                }
            }
            Err(e) => {
                let err_msg = e.to_string();
                task_repo.update_status(task_id, "failed", Some(&err_msg))?;

                let _ = event_tx.send(TaskEvent::Failed {
                    task_type: task.task_type.clone(),
                    asset_id: task.asset_id,
                    error: err_msg,
                });
            }
        }

        // Update total processed
        {
            let mut s = state.write().await;
            s.total_processed += 1;
            s.current_task = None;
        }

        Ok(())
    }

    /// Process thumbnail task
    async fn process_thumbnail(db: &Database, task: &MediaTask) -> Result<(), MediaMindError> {
        let asset_id = task
            .asset_id
            .ok_or_else(|| MediaMindError::Task("No asset_id for thumbnail task".to_string()))?;

        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
        let source_repo = crate::db::repository::MediaSourceRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        let source = source_repo.get(&asset.source_id)?.ok_or_else(|| {
            MediaMindError::NotFound(format!("Source {} not found", asset.source_id))
        })?;

        let full_path = crate::fs::join_path(&source.root_path, &asset.relative_path);

        let path = std::path::Path::new(&full_path);
        if !path.exists() {
            return Err(MediaMindError::Task(format!(
                "File not found: {}",
                full_path
            )));
        }

        let thumb_config = crate::thumbnail::thumbnail::ThumbnailConfig::default();
        let generator = crate::thumbnail::thumbnail::ThumbnailGenerator::new(thumb_config);

        let thumb_path = generator.generate_thumbnail_path(asset_id);

        if asset.media_type == "photo" {
            let _ = generator.generate_image_thumbnails(path, asset_id);
        } else if asset.media_type == "video" {
            let _ = generator.generate_video_thumbnail(path, asset_id, None);
        }

        let thumb_path_str = thumb_path.to_string_lossy().to_string();
        asset_repo.set_thumbnail(asset_id, &thumb_path_str)?;

        Ok(())
    }

    /// Process embedding task: generate a CLIP image vector and persist it.
    async fn process_embedding(db: &Database, task: &MediaTask) -> Result<(), MediaMindError> {
        let asset_id = task
            .asset_id
            .ok_or_else(|| MediaMindError::Task("No asset_id for embedding task".to_string()))?;

        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
        let source_repo = MediaSourceRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        // Only photos are embedded here; video frames are handled separately.
        if asset.media_type != "photo" {
            return Ok(());
        }

        let source = source_repo.get(&asset.source_id)?.ok_or_else(|| {
            MediaMindError::NotFound(format!("Source {} not found", asset.source_id))
        })?;

        let full_path = crate::fs::join_path(&source.root_path, &asset.relative_path);
        let path = std::path::Path::new(&full_path);
        if !path.exists() {
            return Err(MediaMindError::Task(format!(
                "File not found: {}",
                full_path
            )));
        }

        let model_manager = Arc::new(crate::ai::model::ModelManager::new(
            &crate::ai::model::default_model_dir(),
        ));
        let generator = crate::ai::embedding::EmbeddingGenerator::new(model_manager);

        if !generator.can_generate_image_embeddings() {
            return Err(MediaMindError::Inference(
                "Image embedding model not available. Add clip_vit_b32_image.onnx to the models \
                 directory and rebuild with `--features ai`."
                    .to_string(),
            ));
        }

        let vector = generator.generate_image_embedding(path)?;

        // Persist the vector under the model id so future model upgrades never
        // mix incompatible vectors.
        SqliteVectorStore::new(db).upsert(asset_id, None, generator.model_id(), &vector)?;

        // Record the producing model in the registry.
        let _ = AiModelRepository::new(db).upsert(&AiModel {
            id: generator.model_id().to_string(),
            model_name: "OpenCLIP ViT-B/32".to_string(),
            model_version: "1.0.0".to_string(),
            embedding_dim: vector.len() as i64,
            preprocessing_version: generator.preprocessing_version().to_string(),
            model_path: None,
            checksum: None,
            status: "ready".to_string(),
            created_at: chrono::Utc::now().timestamp(),
        });

        tracing::info!("Embedded asset {} ({} dims)", asset_id, vector.len());
        Ok(())
    }

    /// Process frame extraction task
    async fn process_frame_extraction(
        db: &Database,
        task: &MediaTask,
    ) -> Result<(), MediaMindError> {
        let asset_id = task.asset_id.ok_or_else(|| {
            MediaMindError::Task("No asset_id for frame extraction task".to_string())
        })?;

        // Similar to embedding - this requires ffmpeg to be available
        tracing::info!(
            "Frame extraction for asset {} skipped (ffmpeg check)",
            asset_id
        );

        Ok(())
    }
}
