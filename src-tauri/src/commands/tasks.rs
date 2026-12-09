//! Task management commands

use crate::db::models::IndexProgress;
use crate::db::repository::TaskRepository;
use crate::error::MediaMindError;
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
pub struct TaskCenter {
    pub is_running: bool,
    pub paused_types: Vec<String>,
    pub stages: Vec<TaskStageStat>,
}

/// Pause or resume a single task type without stopping the whole queue.
#[tauri::command]
pub async fn set_task_type_paused(
    state: State<'_, Arc<AppState>>,
    task_type: String,
    paused: bool,
) -> Result<(), MediaMindError> {
    state.task_engine.set_paused(&task_type, paused).await;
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

    // Known stages in pipeline order.
    let known = [
        "scan",
        "thumbnail",
        "metadata",
        "embedding",
        "frame_extraction",
        "ocr",
        "transcription",
        "duplicate_detection",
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
    let mut stmt = conn
        .prepare("SELECT task_type, status, COUNT(*) FROM media_task GROUP BY task_type, status")?;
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
        // Find (or append) the stage for this task type. Using an index keeps
        // the immutable lookup borrow separate from the later mutable update.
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
        stages,
    })
}
