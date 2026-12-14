//! Task management commands

use crate::db::models::{IndexProgress, MediaTask};
use crate::db::repository::{MediaAssetRepository, TaskRepository};
use crate::error::MediaMindError;
use crate::task::performance::{self, PerformanceInfo, PerformanceMode, PerformanceSettings};
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

/// Start the indexing task queue
#[tauri::command]
pub async fn start_indexing(state: State<'_, Arc<AppState>>) -> Result<i64, MediaMindError> {
    let queued = state.task_engine.queue_indexing()?;
    state.task_engine.start().await;
    Ok(queued)
}

/// Start indexing with optional filters so the user can scope the queue to a
/// single source, specific assets, or only certain stages.
///
/// Any filter may be null. `asset_ids` takes precedence over `source_id` when
/// both are supplied. `force = true` recreates tasks that already exist —
/// useful for per-asset "re-index" actions.
#[tauri::command]
pub async fn queue_indexing_range(
    state: State<'_, Arc<AppState>>,
    source_id: Option<String>,
    asset_ids: Option<Vec<i64>>,
    only_types: Option<Vec<String>>,
    force: Option<bool>,
    start_engine: Option<bool>,
) -> Result<i64, MediaMindError> {
    let queued = state.task_engine.queue_indexing_with(
        source_id.as_deref(),
        asset_ids.as_deref(),
        only_types.as_deref(),
        force,
    )?;
    if start_engine.unwrap_or(true) {
        state.task_engine.start().await;
    }
    Ok(queued)
}

/// Convenience: queue a single asset for re-indexing (both thumbnail + AI
/// work, regardless of media type). Used by the Asset detail panel's
/// "Re-index" button.
#[tauri::command]
pub async fn queue_single_asset(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
    force: Option<bool>,
) -> Result<i64, MediaMindError> {
    // Refuse to queue work for a file whose folder was deleted or moved;
    // otherwise the user just gets another failure row.
    {
        let db = state.db.read().await;
        let asset = MediaAssetRepository::new(&db)
            .get(asset_id)?
            .ok_or_else(|| MediaMindError::NotFound(format!("Asset {} not found", asset_id)))?;
        if asset.status == "offline" {
            return Err(MediaMindError::Task(
                "This file is offline (its folder was moved or deleted). Rescan the source first."
                    .to_string(),
            ));
        }
    }

    let ids = [asset_id];
    let queued = state.task_engine.queue_indexing_with(
        None,
        Some(&ids[..]),
        None,
        Some(force.unwrap_or(true)),
    )?;
    state.task_engine.start().await;
    Ok(queued)
}

/// Stop (pause) the indexing task queue. Pending tasks are kept so indexing
/// can be resumed later.
#[tauri::command]
pub async fn stop_indexing(state: State<'_, Arc<AppState>>) -> Result<(), MediaMindError> {
    state.task_engine.stop().await;
    Ok(())
}

/// Cancel the queue: stop the engine and delete all pending tasks. Already
/// completed work is preserved.
#[tauri::command]
pub async fn cancel_indexing(state: State<'_, Arc<AppState>>) -> Result<i64, MediaMindError> {
    state.task_engine.stop().await;
    let db = state.db.read().await;
    TaskRepository::new(&db).delete_pending()
}

/// Reset every failed task back to pending so it gets retried by the running
/// engine (or when the engine is next started).
#[tauri::command]
pub async fn retry_failed_tasks(state: State<'_, Arc<AppState>>) -> Result<i64, MediaMindError> {
    let db = state.db.read().await;
    TaskRepository::new(&db).retry_all_failed()
}

/// Dismiss a single failed task so it no longer appears in the failure list
/// or blocks bulk retries.
#[tauri::command]
pub async fn dismiss_failed_task(
    state: State<'_, Arc<AppState>>,
    task_id: i64,
) -> Result<bool, MediaMindError> {
    let db = state.db.read().await;
    TaskRepository::new(&db).dismiss_failed_task(task_id)
}

/// Retry a single failed task.
#[tauri::command]
pub async fn retry_failed_task(
    state: State<'_, Arc<AppState>>,
    task_id: i64,
) -> Result<bool, MediaMindError> {
    let db = state.db.read().await;
    TaskRepository::new(&db).retry_failed_task(task_id)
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

/// Per-stage task counts for the task center.
#[derive(Debug, Serialize)]
pub struct TaskStageStat {
    pub task_type: String,
    pub pending: i64,
    pub running: i64,
    pub completed: i64,
    pub failed: i64,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct CurrentTask {
    pub task_type: String,
    pub asset_id: Option<i64>,
    pub filename: Option<String>,
    pub progress: f64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct TaskCenter {
    pub is_running: bool,
    pub paused_types: Vec<String>,
    pub stages: Vec<TaskStageStat>,
    /// The row currently marked `running`, if any. This is what the Task
    /// Center's "Current activity" panel shows so the user can see exactly
    /// which file is being processed right now.
    pub current: Option<CurrentTask>,
    /// Failed rows across every stage. Kept separate from `stages` so the UI
    /// can badge the failure list without summing client-side.
    pub failed_total: i64,
}

/// Pause or resume a single task type without stopping the whole queue.
#[tauri::command]
pub async fn set_task_type_paused(
    state: State<'_, Arc<AppState>>,
    task_type: String,
    paused: bool,
) -> Result<(), MediaMindError> {
    state.task_engine.set_paused(&task_type, paused).await;

    // Resuming a stage used to only clear an in-memory flag. If the engine was
    // idle (app restart, previous run finished, global pause) the pending rows
    // stayed pending forever, which looked like "resume did nothing".
    if !paused {
        let pending = {
            let db = state.db.read().await;
            TaskRepository::new(&db).queue_count()?
        };
        if pending > 0 {
            state.task_engine.start().await;
        }
    }
    Ok(())
}

/// Aggregate every task type's counts by status. Returns one entry per known
/// stage (even with zero counts) so the UI can render a stable list.
#[tauri::command]
pub async fn get_task_center(
    state: State<'_, Arc<AppState>>,
) -> Result<TaskCenter, MediaMindError> {
    let is_running = state.task_engine.is_running().await;
    let paused_types = state.task_engine.paused_types().await;
    let db = state.db.read().await;

    let current = TaskRepository::new(&db)
        .current_running()
        .ok()
        .flatten()
        .map(|t| {
            let filename = t.asset_id.and_then(|id| {
                crate::db::repository::MediaAssetRepository::new(&db)
                    .get(id)
                    .ok()
                    .flatten()
                    .map(|a| a.filename)
            });
            CurrentTask {
                task_type: t.task_type,
                asset_id: t.asset_id,
                filename,
                progress: t.progress,
                updated_at: t.updated_at,
            }
        });

    // Task types the engine actually executes, in pipeline order.
    let known = [
        "thumbnail",
        "embedding",
        "frame_extraction",
        "face_detect",
        "face_cluster",
    ];
    let mut stages: Vec<TaskStageStat> = known
        .iter()
        .map(|t| TaskStageStat {
            task_type: t.to_string(),
            pending: 0,
            running: 0,
            completed: 0,
            failed: 0,
            total: 0,
        })
        .collect();

    let conn = db.conn().lock();
    let mut stmt = conn.prepare(
        "SELECT task_type, status, COUNT(*) FROM media_task t \
                  WHERE t.asset_id IS NULL \
                     OR EXISTS (SELECT 1 FROM media_asset a \
                                JOIN media_source s ON s.id = a.source_id \
                                WHERE a.id = t.asset_id AND s.enabled = 1) \
                  GROUP BY task_type, status",
    )?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    for (task_type, status, count) in rows {
        let idx = match stages.iter().position(|s| s.task_type == task_type) {
            Some(i) => i,
            None => {
                stages.push(TaskStageStat {
                    task_type: task_type.clone(),
                    pending: 0,
                    running: 0,
                    completed: 0,
                    failed: 0,
                    total: 0,
                });
                stages.len() - 1
            }
        };
        let stage = &mut stages[idx];
        match status.as_str() {
            "pending" => stage.pending += count,
            "running" => stage.running += count,
            "completed" => stage.completed += count,
            "failed" => stage.failed += count,
            _ => {}
        }
        stage.total += count;
    }

    Ok(TaskCenter {
        is_running,
        paused_types,
        failed_total: stages.iter().map(|s| s.failed).sum(),
        stages,
        current,
    })
}

/// A single task row as shown in the Task Center's "recent" / "failed" list.
///
/// Error messages are deliberately surfaced so the user can tell why a file
/// did not index (missing ffmpeg? onnx model absent? filesystem gone?).
#[derive(Debug, Serialize)]
pub struct TaskRow {
    pub id: i64,
    pub asset_id: Option<i64>,
    pub task_type: String,
    pub status: String,
    pub progress: f64,
    pub error_message: Option<String>,
    pub retry_count: i64,
    pub updated_at: i64,
}

/// A failed task with the file name attached, as shown in the Task Center's
/// "Failed items" list. `error_message` is the reason that was persisted when
/// the task failed (missing ffmpeg, unwritable cache, unreadable file, …).
#[derive(Debug, Serialize)]
pub struct FailedTaskRow {
    pub id: i64,
    pub asset_id: Option<i64>,
    pub filename: Option<String>,
    pub task_type: String,
    pub error_message: Option<String>,
    pub retry_count: i64,
    pub updated_at: i64,
}

/// Failed tasks, newest first. This is the list the user asked for after a
/// run: every file that could not be indexed, with the reason.
#[tauri::command]
pub async fn list_failed_tasks(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
) -> Result<Vec<FailedTaskRow>, MediaMindError> {
    let db = state.db.read().await;
    let limit = limit.unwrap_or(100).min(500);
    let rows = TaskRepository::new(&db).list_failed(limit)?;
    Ok(rows
        .into_iter()
        .map(|(task, filename)| FailedTaskRow {
            id: task.id.unwrap_or(0),
            asset_id: task.asset_id,
            filename,
            task_type: task.task_type,
            error_message: task.error_message,
            retry_count: task.retry_count,
            updated_at: task.updated_at,
        })
        .collect())
}

/// Recent tasks ordered by most-recent-first. The limit is capped at 200 so
/// even a long history stays cheap.
#[tauri::command]
pub async fn list_recent_tasks(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
) -> Result<Vec<TaskRow>, MediaMindError> {
    let db = state.db.read().await;
    let limit = limit.unwrap_or(50).min(200);
    let rows = TaskRepository::new(&db).list_recent(limit)?;
    Ok(rows
        .into_iter()
        .map(|t: MediaTask| TaskRow {
            id: t.id.unwrap_or(0),
            asset_id: t.asset_id,
            task_type: t.task_type,
            status: t.status,
            progress: t.progress,
            error_message: t.error_message,
            retry_count: t.retry_count,
            updated_at: t.updated_at,
        })
        .collect())
}

/// Return the current performance mode plus the worker counts each mode would
/// yield on this machine, so the Settings page can show what each option does.
#[tauri::command]
pub async fn get_performance_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<PerformanceInfo, MediaMindError> {
    let db = state.db.read().await;
    Ok(performance::info(&db))
}

/// Switch the performance mode. The worker pool is rebuilt immediately (the
/// engine is stopped and restarted if it was running) so the new concurrency
/// applies without waiting for the next indexing session.
#[tauri::command]
pub async fn set_performance_mode(
    state: State<'_, Arc<AppState>>,
    mode: String,
) -> Result<PerformanceInfo, MediaMindError> {
    let mode = match mode.as_str() {
        "eco" => PerformanceMode::Eco,
        "turbo" => PerformanceMode::Turbo,
        _ => PerformanceMode::Balanced,
    };

    {
        let db = state.db.read().await;
        performance::save(&db, &PerformanceSettings { mode })?;
    }

    let was_running = state.task_engine.is_running().await;
    if was_running {
        state.task_engine.stop().await;
        state.task_engine.start().await;
    }

    let db = state.db.read().await;
    Ok(performance::info(&db))
}
