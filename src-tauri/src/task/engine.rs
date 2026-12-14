//! Background task engine
//!
//! Manages async processing of indexing tasks: thumbnails, embeddings, etc.

use crate::db::database::Database;
use crate::db::models::{AiModel, IndexProgress, MediaTask};
use crate::db::repository::{
    AiModelRepository, EmbeddingRepository, FaceRepository, FrameRepository, MediaAssetRepository,
    MediaSourceRepository, PersonRepository, TagRepository, TaskRepository,
};
use crate::error::MediaMindError;
use crate::search::vector_store::{SqliteVectorStore, VectorStore};
use crate::task::performance;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use tokio::sync::RwLock;

/// Unix timestamp of the last incremental clustering pass. Detection refreshes
/// the person grid at most every `FACE_CLUSTER_INTERVAL_SECS`.
static LAST_FACE_CLUSTER_TS: AtomicI64 = AtomicI64::new(0);
const FACE_CLUSTER_INTERVAL_SECS: i64 = 15;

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
    /// Task types temporarily disabled by the user (paused individually).
    paused_types: std::collections::HashSet<String>,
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

    /// Fresh receiver for forwarding task events to the UI.
    pub fn event_receiver(&self) -> broadcast::Receiver<TaskEvent> {
        self.event_tx.subscribe()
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

        // Photos are independent, so several workers process the queue in
        // parallel instead of strictly one file at a time. claim_next() runs in
        // a transaction, so two workers can never claim the same row. The
        // worker count comes from the user's chosen performance mode.
        let mode = performance::load(&self.db).mode;
        let workers = performance::worker_count(mode);
        for _ in 0..workers {
            let db_main = db.clone();
            let state_main = state.clone();
            let events_main = event_tx.clone();
            tokio::spawn(async move {
                Self::worker_loop(db_main, state_main, events_main, None).await;
            });
        }

        // Dedicated video worker: a 2-hour movie must not block thumbnails or
        // photo embeddings behind it in the queue.
        tokio::spawn(async move {
            Self::worker_loop(db, state, event_tx, Some("frame_extraction")).await;
        });
    }

    /// One worker loop. `only_type = Some("frame_extraction")` runs the video
    /// worker; `None` runs everything else.
    async fn worker_loop(
        db: Database,
        state: Arc<RwLock<EngineState>>,
        event_tx: broadcast::Sender<TaskEvent>,
        only_type: Option<&'static str>,
    ) {
        loop {
            if !state.read().await.is_running {
                break;
            }

            let paused: Vec<String> = {
                let guard = state.read().await;
                guard.paused_types.iter().cloned().collect()
            };

            if let Some(task_type) = only_type {
                if paused.iter().any(|paused_type| paused_type == task_type) {
                    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                    continue;
                }
            }

            // The main worker leaves frame extraction to the video worker.
            let mut exclude = paused.clone();
            if only_type.is_none() {
                exclude.push("frame_extraction".to_string());
            }

            match TaskRepository::new(&db).claim_next(only_type, &exclude) {
                Ok(Some(task)) => {
                    // Run each task in its own tokio task so a panic inside a
                    // single file (bad image, malformed ffmpeg output, …) can
                    // be contained. Without this, one panic unwinds the whole
                    // long-lived worker, leaving the claimed row stuck in
                    // `running` and stalling every later task — which looks
                    // exactly like "indexing froze on the first file".
                    let task_id = task.id.unwrap_or(0);
                    let task_type = task.task_type.clone();
                    let asset_id = task.asset_id;
                    let db_task = db.clone();
                    let state_task = state.clone();
                    let events_task = event_tx.clone();
                    let handle = tokio::spawn(async move {
                        Self::process_task(&db_task, &task, &events_task, &state_task).await
                    });

                    match handle.await {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => {
                            // process_task already persisted the failure.
                            tracing::warn!("Task {} failed: {}", task_id, e);
                        }
                        Err(join_err) => {
                            tracing::error!("Task {} crashed: {}", task_id, join_err);
                            let msg = "Task crashed with an internal error".to_string();
                            let _ = TaskRepository::new(&db).update_status(
                                task_id,
                                "failed",
                                Some(&msg),
                            );
                            let _ = event_tx.send(TaskEvent::Failed {
                                task_type,
                                asset_id,
                                error: msg,
                            });
                            // Clear the stale current task so the top bar
                            // does not report progress for a dead worker.
                            let mut s = state.write().await;
                            s.current_task = None;
                        }
                    }
                }
                Ok(None) => {
                    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                }
                Err(e) => {
                    tracing::warn!("Failed to claim task: {}", e);
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                }
            }
        }
    }

    /// Stop the task engine
    pub async fn stop(&self) {
        let mut state = self.state.write().await;
        state.is_running = false;
        state.current_task = None;
    }

    /// Check if engine is running
    pub async fn is_running(&self) -> bool {
        // `is_running` is set by start() and cleared by stop(). Nothing clears
        // it when the queue simply drains, which left the top bar stuck on
        // "Pause" at 100% after a finished run. An empty queue means idle.
        let open = TaskRepository::new(&self.db).queue_count().unwrap_or(0);
        if open == 0 {
            let mut state = self.state.write().await;
            state.is_running = false;
            state.current_task = None;
            return false;
        }
        self.state.read().await.is_running
    }

    /// Pause or resume a single task type. Pending tasks of that type stay in
    /// the queue and resume in order once re-enabled.
    pub async fn set_paused(&self, task_type: &str, paused: bool) {
        let mut state = self.state.write().await;
        if paused {
            state.paused_types.insert(task_type.to_string());
        } else {
            state.paused_types.remove(task_type);
        }
    }

    /// Task types currently paused individually.
    pub async fn paused_types(&self) -> Vec<String> {
        self.state
            .read()
            .await
            .paused_types
            .iter()
            .cloned()
            .collect()
    }

    /// Which task types are candidates for each media type + feature flag
    /// combination. Kept as a free function so `queue_indexing` and the new
    /// parameterised variant can both share the same rules.
    fn candidate_types(media_type: &str, can_embed: bool, ffmpeg_ok: bool) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = Vec::new();
        if media_type == "photo" {
            v.push("thumbnail");
            if can_embed {
                v.push("embedding");
            }
        } else if media_type == "video" {
            // Both the poster thumbnail and keyframe extraction shell out to
            // ffmpeg. Queuing them without it would only create tasks that are
            // guaranteed to fail.
            if ffmpeg_ok {
                v.push("thumbnail");
                v.push("frame_extraction");
            }
        }
        v
    }

    /// Queue tasks for all unindexed assets.
    ///
    /// Skips assets that already have a pending/running task of the same type so
    /// repeated "start indexing" does not create duplicates.
    pub fn queue_indexing(&self) -> Result<i64, MediaMindError> {
        self.queue_indexing_with(None, None, None, None)
    }

    /// Queue tasks with optional filters. Passing `None` on every filter is
    /// equivalent to `queue_indexing` — everything goes in.
    ///
    /// * `source_id` — only assets from this source
    /// * `asset_ids` — only these specific assets (takes precedence over
    ///   `source_id`)
    /// * `only_types` — only queue these task types (e.g. `["thumbnail",
    ///   "embedding"]`); `None` means "whatever the media type normally needs"
    /// * `force` — if true, recreates a task even when an active one already
    ///   exists (for explicit "re-index this one" actions)
    pub fn queue_indexing_with(
        &self,
        source_id: Option<&str>,
        asset_ids: Option<&[i64]>,
        only_types: Option<&[String]>,
        force: Option<bool>,
    ) -> Result<i64, MediaMindError> {
        let asset_repo = crate::db::repository::MediaAssetRepository::new(&self.db);
        let task_repo = TaskRepository::new(&self.db);
        let force = force.unwrap_or(false);

        let model_manager = Arc::new(crate::ai::model::ModelManager::new(
            &crate::ai::model::default_model_dir(),
        ));
        let can_embed = crate::ai::embedding::EmbeddingGenerator::new(model_manager)
            .can_generate_image_embeddings();
        let ffmpeg_ok = ffmpeg_available();

        let assets = if let Some(ids) = asset_ids {
            if ids.is_empty() {
                return Ok(0);
            }
            asset_repo.get_many(ids)?
        } else if let Some(src) = source_id {
            asset_repo.get_unindexed_by_source(src, i64::MAX)?
        } else {
            asset_repo.get_unindexed(i64::MAX)?
        };

        let mut queued = 0i64;
        for asset in &assets {
            let Some(asset_id) = asset.id else { continue };
            let candidates: Vec<&str> = if let Some(only) = only_types {
                only.iter().map(|s| s.as_str()).collect()
            } else {
                Self::candidate_types(&asset.media_type, can_embed, ffmpeg_ok)
            };

            for tt in candidates {
                // Skip frame_extraction if ffmpeg is missing — we still want
                // to queue the other stages (thumbnail, embedding).
                if tt == "frame_extraction" && !ffmpeg_ok {
                    continue;
                }
                if tt == "embedding" && !can_embed {
                    continue;
                }

                // A single unreadable/corrupt row must not abort the whole
                // queue: log it and move on to the next candidate.
                if !force {
                    match task_repo.active_exists(asset_id, tt) {
                        Ok(true) => continue,
                        Ok(false) => {}
                        Err(e) => {
                            tracing::warn!(
                                "Could not check queue state for asset {} / {}: {} — skipping",
                                asset_id,
                                tt,
                                e
                            );
                            continue;
                        }
                    }
                }
                if force {
                    let _ = task_repo.delete_by_asset_and_type(asset_id, tt);
                }

                // thumbnail task has an extra heuristic: if the asset already
                // has a `_480.` thumbnail, skip it unless we are forcing.
                if tt == "thumbnail" && !force {
                    let needs = match &asset.thumbnail_path {
                        None => true,
                        Some(p) => !p.contains("_480."),
                    };
                    if !needs {
                        continue;
                    }
                }

                let source_str = asset.source_id.as_str();
                let _ = task_repo.create(tt, Some(asset_id), Some(source_str));
                queued += 1;
            }
        }

        Ok(queued)
    }

    /// Queue `face_detect` for every asset that has not been analysed yet.
    ///
    /// `force` clears all face data first, which is what "re-analyse" means to
    /// the user: old boxes/embeddings would otherwise be mixed with new ones.
    pub fn queue_face_analysis(&self, force: bool) -> Result<i64, MediaMindError> {
        let face_repo = FaceRepository::new(&self.db);
        let task_repo = TaskRepository::new(&self.db);

        if force {
            face_repo.reset_all()?;
        }

        let asset_ids = face_repo.pending_asset_ids(i64::MAX)?;
        let mut queued = 0i64;
        for asset_id in asset_ids {
            if force {
                let _ = task_repo.delete_by_asset_and_type(asset_id, "face_detect");
            } else if task_repo.active_exists(asset_id, "face_detect")? {
                continue;
            }
            task_repo.create("face_detect", Some(asset_id), None)?;
            queued += 1;
        }
        Ok(queued)
    }

    /// Queue a single clustering pass unless one is already queued/running.
    pub fn queue_face_cluster(&self) -> Result<i64, MediaMindError> {
        let task_repo = TaskRepository::new(&self.db);
        if task_repo.count_active_by_type("face_cluster")? > 0 {
            return Ok(0);
        }
        task_repo.create("face_cluster", None, None)?;
        Ok(1)
    }

    /// Queue one whole-library auto-tagging pass unless one is already running.
    ///
    /// `force` drops every existing AI tag first so the run re-tags the whole
    /// library from scratch; otherwise only assets without an AI tag are
    /// touched (incremental). The single `tag_auto` task always means "tag all
    /// untagged assets", so it needs no payload.
    pub fn queue_auto_tagging(&self, force: bool) -> Result<i64, MediaMindError> {
        let task_repo = TaskRepository::new(&self.db);
        if task_repo.count_active_by_type("tag_auto")? > 0 {
            return Ok(0);
        }
        if force {
            TagRepository::new(&self.db).clear_auto()?;
        }
        task_repo.create("tag_auto", None, None)?;
        Ok(1)
    }

    /// Whether a tag_auto pass is queued or running right now.
    pub fn auto_tagging_active(&self) -> Result<bool, MediaMindError> {
        Ok(TaskRepository::new(&self.db).count_active_by_type("tag_auto")? > 0)
    }

    /// Whether any face task is queued or running. Used to resume work left
    /// pending by a previous session.
    pub fn face_work_active(&self) -> Result<bool, MediaMindError> {
        let task_repo = TaskRepository::new(&self.db);
        Ok(task_repo.count_active_by_type("face_detect")? > 0
            || task_repo.count_active_by_type("face_cluster")? > 0)
    }

    /// Once the last `face_detect` task finishes, refresh the person groups.
    /// Mid-run we also refresh every `FACE_CLUSTER_INTERVAL_SECS` so the People
    /// page fills in while analysis is still going.
    fn maybe_queue_face_cluster(db: &Database) {
        // Deliberately not gated on the "face analysis" toggle: clustering only
        // reads face rows, and starting analysis from the People page without
        // enabling the setting still has to produce groups.
        let task_repo = TaskRepository::new(db);
        let active_detect = match task_repo.count_active_by_type("face_detect") {
            Ok(n) => n,
            Err(e) => {
                tracing::warn!("Could not inspect face queue state: {}", e);
                return;
            }
        };

        let now = chrono::Utc::now().timestamp();
        let last = LAST_FACE_CLUSTER_TS.load(Ordering::Relaxed);
        if active_detect > 0 && now - last < FACE_CLUSTER_INTERVAL_SECS {
            return;
        }

        if task_repo
            .count_active_by_type("face_cluster")
            .map(|n| n > 0)
            .unwrap_or(true)
        {
            return;
        }
        match task_repo.create("face_cluster", None, None) {
            Ok(_) => LAST_FACE_CLUSTER_TS.store(now, Ordering::Relaxed),
            Err(e) => tracing::warn!("Could not queue face clustering: {}", e),
        }
    }

    /// Get current index progress. Queries the DB directly for the running
    /// task so a fresh client sees a useful `current_task`/`current_file` even
    /// if it missed the broadcast events around claim time.
    pub async fn index_progress(&self) -> Result<IndexProgress, MediaMindError> {
        let asset_repo = crate::db::repository::MediaAssetRepository::new(&self.db);
        let task_repo = TaskRepository::new(&self.db);
        let total = asset_repo.count(None)?;
        let pending = asset_repo.count_unindexed()?;
        let indexed = total - pending;

        let pct = if total > 0 {
            (indexed as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        // Pull whichever task the worker last put into EngineState first — it
        // is the most up-to-date reflection of what's *actually* running
        // (the DB row could already be `running` but the event lagged).
        let (task_type, current_file) = {
            let state = self.state.read().await;
            if let Some(cur) = state.current_task.as_ref() {
                let asset = cur
                    .asset_id
                    .and_then(|id| asset_repo.get(id).ok().flatten());
                let fname = asset.map(|a| a.filename.clone());
                (cur.task_type.clone(), fname)
            } else if let Some(running) = task_repo.current_running().ok().flatten() {
                let asset = running
                    .asset_id
                    .and_then(|id| asset_repo.get(id).ok().flatten());
                let fname = asset.map(|a| a.filename.clone());
                (running.task_type, fname)
            } else {
                (String::new(), None)
            }
        };

        let state = self.state.read().await;

        Ok(IndexProgress {
            total_assets: total,
            indexed_assets: indexed,
            pending_assets: pending,
            current_task: (!task_type.is_empty()).then_some(task_type),
            current_file,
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

        // The file (or its whole source folder) may have been deleted after the
        // task was queued. Retrying can never succeed, so drop the task instead
        // of leaving a permanent "failed" row for a folder the user removed.
        if let Some(asset_id) = task.asset_id {
            let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
            match asset_repo.get(asset_id) {
                Ok(None) => {
                    let _ = task_repo.delete(task_id);
                    tracing::info!("Dropped task {} for deleted asset {}", task_id, asset_id);
                    return Ok(());
                }
                Ok(Some(asset)) if asset.status == "offline" => {
                    let _ = task_repo.delete(task_id);
                    tracing::info!("Dropped task {} for offline asset {}", task_id, asset_id);
                    return Ok(());
                }
                Ok(Some(asset))
                    if crate::scanner::scanner::is_ignored_path(&asset.relative_path) =>
                {
                    // Hidden/system file indexed before the scanner filters
                    // existed (app icons, `.photoslibrary` derivatives, …).
                    // Failing it would only add noise to the failure list.
                    let _ = task_repo.delete(task_id);
                    tracing::info!(
                        "Dropped task {} for non-media path {}",
                        task_id,
                        asset.relative_path
                    );
                    return Ok(());
                }
                _ => {}
            }
        }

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
            "thumbnail" => Self::process_thumbnail(db, task, event_tx).await,
            "embedding" => Self::process_embedding(db, task, event_tx).await,
            "frame_extraction" => Self::process_frame_extraction(db, task, event_tx).await,
            "face_detect" => Self::process_face_detect(db, task, event_tx).await,
            "face_cluster" => Self::process_face_cluster(db, task, event_tx).await,
            "tag_auto" => Self::process_tag_auto(db, task, event_tx).await,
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
                if task.task_type == "face_detect" {
                    Self::maybe_queue_face_cluster(db);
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
    async fn process_thumbnail(
        db: &Database,
        task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        let asset_id = task
            .asset_id
            .ok_or_else(|| MediaMindError::Task("No asset_id for thumbnail task".to_string()))?;

        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
        let source_repo = crate::db::repository::MediaSourceRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "thumbnail".to_string(),
            progress: 10.0,
            current: Some(format!("{} (generating)", asset.filename)),
        });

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

        let mut last_error: Option<String> = None;
        let medium_path = if asset.media_type == "photo" {
            match generator.generate_image_thumbnails(path, asset_id) {
                Ok(thumbs) if !thumbs.is_empty() => {
                    Some(generator.generate_thumbnail_path(asset_id))
                }
                Ok(_) => {
                    last_error = Some("decoder produced no thumbnails".to_string());
                    None
                }
                Err(e) => {
                    last_error = Some(e.to_string());
                    None
                }
            }
        } else if asset.media_type == "video" {
            match generator.generate_video_thumbnails(path, asset_id, None) {
                Ok(p) => Some(p),
                Err(e) => {
                    last_error = Some(e.to_string());
                    None
                }
            }
        } else {
            None
        };

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "thumbnail".to_string(),
            progress: 100.0,
            current: Some(format!("{} (done)", asset.filename)),
        });

        // Only persist the path when the file actually exists. Writing a path
        // to a missing file would make the grid render the original full-size
        // image again, defeating the thumbnail cache.
        match medium_path {
            Some(p) if p.exists() => {
                asset_repo.set_thumbnail(asset_id, &p.to_string_lossy())?;
                Ok(())
            }
            other => {
                // Surface the real reason (missing ffmpeg, unsupported codec,
                // unreadable file, …) instead of a generic "no file", so the
                // task panel is actionable.
                let detail = last_error
                    .or_else(|| other.map(|p| format!("generated file not found: {}", p.display())))
                    .unwrap_or_else(|| "no thumbnail was written".to_string());
                tracing::warn!("Thumbnail failed for asset {}: {}", asset_id, detail);
                Err(MediaMindError::Thumbnail(format!(
                    "Thumbnail generation failed for asset {}: {}",
                    asset_id, detail
                )))
            }
        }
    }

    /// Process embedding task: generate a CLIP image vector and persist it.
    async fn process_embedding(
        db: &Database,
        task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        let asset_id = task
            .asset_id
            .ok_or_else(|| MediaMindError::Task("No asset_id for embedding task".to_string()))?;

        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
        let source_repo = MediaSourceRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "embedding".to_string(),
            progress: 10.0,
            current: Some(format!("{} (encoding)", asset.filename)),
        });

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

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "embedding".to_string(),
            progress: 100.0,
            current: Some(format!("{} (done)", asset.filename)),
        });
        Ok(())
    }

    /// Detect faces and (when possible) embed them for one asset.
    ///
    /// Videos reuse the keyframes extracted earlier — decoding video here
    /// would duplicate work and be far slower. A video whose frames are not
    /// extracted yet is marked as analysed and re-queued by
    /// `process_frame_extraction` once the frames exist.
    async fn process_face_detect(
        db: &Database,
        task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        let asset_id = task.asset_id.ok_or_else(|| {
            MediaMindError::Task("No asset_id for face detection task".to_string())
        })?;

        let asset_repo = MediaAssetRepository::new(db);
        let source_repo = MediaSourceRepository::new(db);
        let face_repo = FaceRepository::new(db);
        let frame_repo = FrameRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        let analyzer = crate::ai::face::FaceAnalyzer::new(Arc::new(
            crate::ai::model::ModelManager::new(&crate::ai::model::default_model_dir()),
        ));
        if !analyzer.is_available() {
            return Err(MediaMindError::Inference(
                "Face models are not installed. Download them in Settings › Models.".to_string(),
            ));
        }

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "face_detect".to_string(),
            progress: 5.0,
            current: Some(format!("{} (faces)", asset.filename)),
        });

        // Re-analysis must replace the old rows instead of duplicating them.
        face_repo.delete_by_asset(asset_id)?;

        if asset.media_type == "video" {
            let frames = frame_repo.get_by_asset(asset_id)?;
            let total_frames = frames.len();
            let mut failed_frames = 0usize;

            for (position, frame) in frames.iter().enumerate() {
                let Some(thumb) = frame.thumbnail_path.as_deref() else {
                    continue;
                };
                let path = std::path::Path::new(thumb);
                if !path.exists() {
                    continue;
                }
                match analyzer.analyze(path) {
                    Ok(faces) => {
                        for analyzed in faces {
                            Self::store_face(&face_repo, asset_id, frame.id, analyzed)?;
                        }
                    }
                    Err(e) => {
                        // One unreadable frame must not fail the whole video.
                        failed_frames += 1;
                        tracing::warn!(
                            "Face analysis failed for frame {} of asset {}: {}",
                            frame.id.unwrap_or(0),
                            asset_id,
                            e
                        );
                    }
                }

                let percent = ((position + 1) as f64 / total_frames.max(1) as f64) * 95.0 + 5.0;
                let _ = event_tx.send(TaskEvent::Progress {
                    task_type: "face_detect".to_string(),
                    progress: percent,
                    current: Some(format!(
                        "{} ({}/{})",
                        asset.filename,
                        position + 1,
                        total_frames
                    )),
                });
            }

            if failed_frames > 0 {
                tracing::warn!(
                    "Face analysis finished for asset {} with {} failed frames",
                    asset_id,
                    failed_frames
                );
            }
        } else {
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

            for analyzed in analyzer.analyze(path)? {
                Self::store_face(&face_repo, asset_id, None, analyzed)?;
            }
        }

        face_repo.mark_indexed(asset_id)?;

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "face_detect".to_string(),
            progress: 100.0,
            current: Some(format!("{} (done)", asset.filename)),
        });
        Ok(())
    }

    /// Persist one analysed face plus its 112×112 crop used as person cover.
    fn store_face(
        face_repo: &FaceRepository<'_>,
        asset_id: i64,
        frame_id: Option<i64>,
        analyzed: crate::ai::face::AnalyzedFace,
    ) -> Result<(), MediaMindError> {
        let now = chrono::Utc::now().timestamp();
        let face = crate::db::models::MediaFace {
            id: None,
            asset_id,
            frame_id,
            frame_timestamp_ms: None,
            x: analyzed.face.x,
            y: analyzed.face.y,
            w: analyzed.face.w,
            h: analyzed.face.h,
            det_score: analyzed.face.score,
            person_id: None,
            ignored: false,
            model_id: crate::ai::face::MODEL_ID.to_string(),
            created_at: now,
        };
        let face_id = face_repo.insert(&face, analyzed.embedding.as_deref())?;
        if let Some(aligned) = analyzed.aligned.as_ref() {
            save_face_crop(face_id, aligned);
        }
        Ok(())
    }

    /// Incrementally rebuild person groups from stored face embeddings.
    ///
    /// Existing groups keep their ids: ungrouped faces first try to join a
    /// person whose centroid they are close enough to, and only the remainder
    /// is clustered from scratch. This lets the People grid update during a
    /// long analysis without the cards jumping around every pass.
    async fn process_face_cluster(
        db: &Database,
        _task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "face_cluster".to_string(),
            progress: 10.0,
            current: Some("clustering faces".to_string()),
        });

        let rows = FaceRepository::new(db).list_face_vectors()?;
        let total_faces = rows.len();
        let settings = crate::ai::face_settings::load(db);
        let cluster_config = crate::ai::cluster::ClusterConfig {
            eps: settings.eps,
            min_samples: settings.min_samples,
        };

        let mut sums: HashMap<i64, Vec<f32>> = HashMap::new();
        let mut counts: HashMap<i64, usize> = HashMap::new();
        let mut unassigned: Vec<(i64, Vec<f32>)> = Vec::new();
        for (face_id, person_id, vector) in rows {
            match person_id {
                Some(pid) => {
                    let entry = sums.entry(pid).or_insert_with(|| vec![0f32; vector.len()]);
                    for (slot, value) in entry.iter_mut().zip(vector.iter()) {
                        *slot += *value;
                    }
                    *counts.entry(pid).or_insert(0) += 1;
                }
                None => unassigned.push((face_id, vector)),
            }
        }

        let centroids: HashMap<i64, Vec<f32>> = sums
            .into_iter()
            .filter_map(|(pid, sum)| {
                let n = *counts.get(&pid)? as f32;
                if n <= 0.0 {
                    return None;
                }
                let average: Vec<f32> = sum.iter().map(|x| x / n).collect();
                Some((pid, crate::ai::face::normalize(&average)))
            })
            .collect();

        // Same criterion as DBSCAN: similarity of at least `1 - eps`.
        let threshold = (1.0 - settings.eps) as f64;
        let mut assignments: Vec<(i64, i64)> = Vec::new();
        let mut leftovers: Vec<(i64, Vec<f32>)> = Vec::new();
        for (face_id, vector) in unassigned {
            let mut best: Option<(i64, f64)> = None;
            for (pid, centroid) in &centroids {
                let similarity = crate::db::repository::cosine_similarity(&vector, centroid);
                if similarity >= threshold
                    && best.map(|(_, score)| similarity > score).unwrap_or(true)
                {
                    best = Some((*pid, similarity));
                }
            }
            match best {
                Some((pid, _)) => assignments.push((face_id, pid)),
                None => leftovers.push((face_id, vector)),
            }
        }

        let leftover_ids: Vec<i64> = leftovers.iter().map(|(id, _)| *id).collect();
        let mut leftover_vectors: Vec<Vec<f32>> = leftovers.into_iter().map(|(_, v)| v).collect();

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "face_cluster".to_string(),
            progress: 50.0,
            current: Some(format!("clustering {} faces…", leftover_ids.len())),
        });

        // DBSCAN is CPU-bound (all-pairs neighbour search). Run it on the
        // blocking pool so it does not stall the tokio worker that would
        // otherwise be available to claim thumbnail/embedding tasks.
        let cluster_config = cluster_config;
        let clusters = tokio::task::spawn_blocking(move || {
            crate::ai::cluster::dbscan(&leftover_ids, &mut leftover_vectors, cluster_config)
        })
        .await
        .unwrap_or_default();

        let person_count = PersonRepository::new(db).apply_incremental(&assignments, &clusters)?;

        tracing::info!(
            "Face clustering: {} of {} faces joined existing groups, {} new groups, {} people total",
            assignments.len(),
            total_faces,
            clusters.len(),
            person_count
        );

        let _ = event_tx.send(TaskEvent::Progress {
            task_type: "face_cluster".to_string(),
            progress: 100.0,
            current: Some(format!("{} people", person_count)),
        });
        Ok(())
    }

    /// Run one whole-library zero-shot CLIP tagging pass.
    ///
    /// Image vectors already exist in `media_embedding` from indexing, so this
    /// only embeds the candidate prompts once and scores every stored vector.
    /// The heavy CPU/ONNX work runs on the blocking pool so it cannot stall the
    /// tokio worker that claims thumbnail/embedding tasks.
    async fn process_tag_auto(
        db: &Database,
        _task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        let settings = crate::ai::tag_settings::load(db);
        if !settings.enabled {
            tracing::info!("Auto-tagging disabled in settings; skipping tag_auto task");
            return Ok(());
        }

        let db = db.clone();
        let event_tx = event_tx.clone();
        let report = tokio::task::spawn_blocking(move || {
            crate::ai::tagger::run_auto_tagging(&db, &settings, false, |p| {
                let _ = event_tx.send(TaskEvent::Progress {
                    task_type: "tag_auto".to_string(),
                    progress: p,
                    current: None,
                });
            })
        })
        .await
        .map_err(|e| MediaMindError::Task(format!("tag_auto task panicked: {e}")))??;

        tracing::info!(
            "Auto-tagging done: {} processed, {} tagged, {} vectors available",
            report.processed,
            report.tagged,
            report.available_vectors
        );
        Ok(())
    }

    /// Process frame extraction for a video.
    ///
    /// Pipeline:
    /// 1. ffprobe — refresh `duration_ms` / width / height on the asset row.
    /// 2. ffmpeg — extract sparse keyframes (bounded count).
    /// 3. dHash — drop near-duplicate consecutive frames.
    /// 4. Persist `media_frame` rows; when an image embedding model is
    ///    available, embed each kept frame scoped under `frame_id` so semantic
    ///    search can match a video and return the timestamp to jump to.
    ///
    /// Without ffmpeg this task is never queued (see `queue_indexing`). Without
    /// an AI model, frames are still extracted/stored but no vectors are
    /// produced and `ai_indexed` is left false — search degrades to keyword
    /// matching honestly rather than pretending semantic ran.
    async fn process_frame_extraction(
        db: &Database,
        task: &MediaTask,
        event_tx: &broadcast::Sender<TaskEvent>,
    ) -> Result<(), MediaMindError> {
        use crate::video::settings::{VideoIndexMode, VideoIndexSettings};

        let asset_id = task.asset_id.ok_or_else(|| {
            MediaMindError::Task("No asset_id for frame extraction task".to_string())
        })?;

        let settings: VideoIndexSettings = crate::video::settings::load(db);
        let task_repo = TaskRepository::new(db);
        let asset_repo = crate::db::repository::MediaAssetRepository::new(db);
        let source_repo = MediaSourceRepository::new(db);
        let frame_repo = FrameRepository::new(db);

        let asset = asset_repo
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;

        if asset.media_type != "video" {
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

        // 1. Probe video metadata and persist just duration/dimensions. A
        //    targeted update avoids clobbering a `thumbnail_path` written
        //    concurrently by the thumbnail task.
        let mut duration_ms = asset.duration_ms;
        if let Ok(meta) = crate::metadata::metadata::extract_video_metadata(path) {
            if meta.duration_ms.is_some() {
                duration_ms = meta.duration_ms;
            }
            if meta.duration_ms.is_some() || meta.width.is_some() || meta.height.is_some() {
                let _ = asset_repo.update_video_metadata(
                    asset_id,
                    meta.duration_ms,
                    meta.width,
                    meta.height,
                );
            }
        }

        // Movie title/actors and subtitles are cheap relative to frame
        // decoding, so collect them even when the video has no usable frames.
        let _ = crate::video::movie::extract_and_store(db, path, asset_id);
        let _ = crate::video::subtitles::extract_and_store(db, path, asset_id);

        // 2. Extract keyframes. Scene mode does one decode pass; fast mode
        //    seeks evenly. Scene detection falls back to even sampling when
        //    ffmpeg reports no cuts or fails.
        let thumb_config = crate::thumbnail::thumbnail::ThumbnailConfig::default();
        let generator = crate::thumbnail::thumbnail::ThumbnailGenerator::new(thumb_config);
        let keyframes = if settings.mode == VideoIndexMode::Scene {
            let scenes = generator.extract_video_scene_frames(
                path,
                asset_id,
                settings.max_frames,
                settings.scene_threshold,
                settings.frame_width,
                duration_ms.unwrap_or(0),
            )?;
            if scenes.is_empty() {
                tracing::info!(
                    "Scene detection found no frames for asset {}; falling back to even sampling",
                    asset_id
                );
                generator.extract_video_keyframes(
                    path,
                    asset_id,
                    settings.max_frames,
                    duration_ms,
                    settings.min_interval_ms,
                    settings.frame_width,
                )?
            } else {
                scenes
            }
        } else {
            generator.extract_video_keyframes(
                path,
                asset_id,
                settings.max_frames,
                duration_ms,
                settings.min_interval_ms,
                settings.frame_width,
            )?
        };

        if keyframes.is_empty() {
            // Unreadable stream / decode failure — not a crash, but the video
            // is not semantically indexable. Leave ai_indexed false.
            tracing::warn!("No keyframes extracted for asset {}", asset_id);
            return Ok(());
        }

        // 3. dHash dedup of consecutive frames. Only frames with a readable
        //    path participate; extract always sets a path on success.
        let hashable: Vec<&crate::thumbnail::thumbnail::KeyframeInfo> = keyframes
            .iter()
            .filter(|k| k.thumbnail_path.is_some())
            .collect();
        let hashes: Vec<String> = hashable
            .iter()
            .filter_map(|k| k.thumbnail_path.as_ref())
            .map(|p| crate::metadata::metadata::compute_difference_hash(p).unwrap_or_default())
            .collect();
        let kept_indices = crate::thumbnail::thumbnail::dedup_consecutive_by_hash(
            &hashable,
            &hashes,
            settings.dedup_threshold,
        );

        // 4. Persist frames + optional per-frame embeddings. Clear any frames
        //    / vectors from a previous run first so re-indexing (e.g. after
        //    adding a model) never accumulates duplicates or orphan vectors.
        //    Embeddings are deleted before frames to avoid the frame FK's
        //    `ON DELETE SET NULL` leaving an asset-level orphan behind.
        let _ = EmbeddingRepository::new(db).delete_by_asset(asset_id);
        let _ = frame_repo.delete_by_asset(asset_id);

        let model_manager = Arc::new(crate::ai::model::ModelManager::new(
            &crate::ai::model::default_model_dir(),
        ));
        let embedding_gen = crate::ai::embedding::EmbeddingGenerator::new(model_manager);
        let can_embed = embedding_gen.can_generate_image_embeddings();
        let store = SqliteVectorStore::new(db);
        let mut embedded_any = false;

        let total_frames = kept_indices.len();
        for (position, &idx) in kept_indices.iter().enumerate() {
            let kf = hashable[idx];
            let thumb_str = if settings.keep_frames {
                kf.thumbnail_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
            } else {
                None
            };
            let frame_id = frame_repo.insert(&crate::db::models::MediaFrame {
                id: None,
                asset_id,
                timestamp_ms: kf.timestamp_ms,
                thumbnail_path: thumb_str,
            })?;

            if can_embed {
                if let Some(frame_path) = &kf.thumbnail_path {
                    match embedding_gen.generate_image_embedding(frame_path) {
                        Ok(vector) => {
                            let _ = store.upsert(
                                asset_id,
                                Some(frame_id),
                                embedding_gen.model_id(),
                                &vector,
                            );
                            embedded_any = true;
                        }
                        Err(e) => {
                            tracing::warn!("Frame {} embedding failed: {}", frame_id, e);
                        }
                    }
                }
            }

            if !settings.keep_frames {
                if let Some(frame_path) = &kf.thumbnail_path {
                    let _ = std::fs::remove_file(frame_path);
                }
            }

            // Report progress and yield periodically so a long movie does not
            // monopolise the worker or the UI.
            if position % 5 == 0 || position + 1 == total_frames {
                let percent = ((position + 1) as f64 / total_frames.max(1) as f64) * 100.0;
                let _ = event_tx.send(TaskEvent::Progress {
                    task_type: "frame_extraction".to_string(),
                    progress: percent,
                    current: Some(format!(
                        "{} ({}/{})",
                        asset.filename,
                        position + 1,
                        total_frames
                    )),
                });
                if let Some(task_id) = task.id {
                    let _ = task_repo.set_progress(task_id, percent);
                }
            }
            if settings.low_priority && position % 10 == 0 {
                tokio::time::sleep(tokio::time::Duration::from_millis(30)).await;
            }
        }

        // Record the producing model (idempotent) and mark the video indexed
        // only when vectors were actually produced.
        if embedded_any {
            let _ = AiModelRepository::new(db).upsert(&AiModel {
                id: embedding_gen.model_id().to_string(),
                model_name: "OpenCLIP ViT-B/32".to_string(),
                model_version: "1.0.0".to_string(),
                embedding_dim: crate::ai::embedding::EMBEDDING_DIM as i64,
                preprocessing_version: embedding_gen.preprocessing_version().to_string(),
                model_path: None,
                checksum: None,
                status: "ready".to_string(),
                created_at: chrono::Utc::now().timestamp(),
            });
            let _ = asset_repo.set_ai_indexed(asset_id, true);
        }

        tracing::info!(
            "Frames for asset {}: extracted={}, kept_after_dedup={}, embedded={}",
            asset_id,
            keyframes.len(),
            kept_indices.len(),
            embedded_any
        );

        // New keyframes invalidate any previous face analysis for this video,
        // so re-queue detection when the feature is enabled.
        if !kept_indices.is_empty() && crate::ai::face_settings::load(db).enabled {
            let face_repo = FaceRepository::new(db);
            let _ = face_repo.delete_by_asset(asset_id);
            let _ = face_repo.mark_pending(asset_id);
            let _ = task_repo.delete_by_asset_and_type(asset_id, "face_detect");
            let _ = task_repo.create("face_detect", Some(asset_id), None);
        }

        Ok(())
    }
}

/// Write the aligned 112×112 face crop used as a person cover image.
fn save_face_crop(face_id: i64, aligned: &image::RgbImage) -> Option<String> {
    let dir = crate::thumbnail::thumbnail::default_thumbnail_dir().join("faces");
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let path = dir.join(format!("{}.jpg", face_id));
    let resized = image::imageops::resize(aligned, 160, 160, image::imageops::FilterType::Triangle);
    if resized.save(&path).is_err() {
        return None;
    }
    Some(path.to_string_lossy().to_string())
}

/// Check whether the `ffmpeg` CLI is on PATH. Used to gate video frame
/// extraction so a missing binary does not produce thousands of failed tasks.
fn ffmpeg_available() -> bool {
    crate::process::command("ffmpeg")
        .args(["-version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
