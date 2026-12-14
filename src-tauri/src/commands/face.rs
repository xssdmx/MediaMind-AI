//! Face analysis and people (clustered faces) commands.

use crate::ai::cluster::{dbscan, ClusterConfig};
use crate::ai::face_settings::{self, FaceAnalysisSettings};
use crate::db::models::MediaAsset;
use crate::db::repository::{FaceRepository, MediaAssetRepository, PersonRepository};
use crate::error::MediaMindError;
use crate::task::engine::TaskEvent;
use crate::AppState;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

/// Prevents stacking multiple event bridges if the user re-starts analysis.
static BRIDGE_ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Serialize)]
pub struct FaceStats {
    pub total_faces: i64,
    pub assets_with_faces: i64,
    pub person_count: i64,
    /// Assets that still need analysis (not processed yet).
    pub pending: i64,
    /// Face tasks actually queued or running right now.
    pub queued: i64,
    /// Whether a clustering pass is queued/running.
    pub clustering: bool,
    pub failed: i64,
    pub enabled: bool,
    pub model_available: bool,
}

#[derive(Debug, Serialize)]
pub struct PersonSummary {
    pub id: i64,
    pub name: Option<String>,
    pub face_count: i64,
    pub cover_face_id: Option<i64>,
    /// Absolute path of the 112×112 aligned crop, when it was written.
    pub cover_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PersonDetail {
    #[serde(flatten)]
    pub person: PersonSummary,
    pub asset_count: i64,
}

#[derive(Debug, Serialize, Clone)]
struct FaceProgress {
    phase: String,
    progress: f64,
    current_file: Option<String>,
}

fn face_crop_path(face_id: i64) -> Option<String> {
    let path = crate::thumbnail::thumbnail::default_thumbnail_dir()
        .join("faces")
        .join(format!("{}.jpg", face_id));
    if path.exists() {
        Some(path.to_string_lossy().to_string())
    } else {
        None
    }
}

fn to_summary(person: crate::db::models::Person) -> PersonSummary {
    let cover_path = person.cover_face_id.and_then(face_crop_path);
    PersonSummary {
        id: person.id.unwrap_or(0),
        name: person.name,
        face_count: person.face_count,
        cover_face_id: person.cover_face_id,
        cover_path,
    }
}

/// Re-emit engine task events as `face-progress` / `face-completed`, which is
/// what the People UI listens to.
fn ensure_event_bridge(app: AppHandle, engine: Arc<crate::task::engine::TaskEngine>) {
    if BRIDGE_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut rx = engine.event_receiver();
        loop {
            match rx.recv().await {
                Ok(TaskEvent::Progress {
                    task_type,
                    progress,
                    current,
                }) if task_type == "face_detect" || task_type == "face_cluster" => {
                    let _ = app.emit(
                        "face-progress",
                        FaceProgress {
                            phase: task_type,
                            progress,
                            current_file: current,
                        },
                    );
                }
                Ok(TaskEvent::Completed { task_type, .. }) if task_type == "face_cluster" => {
                    let _ = app.emit("face-completed", serde_json::json!({ "phase": task_type }));
                }
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
        BRIDGE_ACTIVE.store(false, Ordering::SeqCst);
    });
}

/// Queue face analysis for every asset that has not been processed yet.
#[tauri::command]
pub async fn start_face_analysis(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    force: Option<bool>,
) -> Result<serde_json::Value, MediaMindError> {
    ensure_event_bridge(app, state.task_engine.clone());
    let queued = state
        .task_engine
        .queue_face_analysis(force.unwrap_or(false))?;
    // Queued tasks only run while the engine is running; without this the
    // People page showed "analyzing" forever with an idle worker. Tasks left
    // pending by a previous session are resumed here too.
    if queued > 0 || state.task_engine.face_work_active()? {
        state.task_engine.start().await;
    }
    Ok(serde_json::json!({ "queued": queued }))
}

#[tauri::command]
pub async fn get_face_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<FaceAnalysisSettings, MediaMindError> {
    let db = state.db.read().await;
    Ok(face_settings::load(&db))
}

#[tauri::command]
pub async fn save_face_settings(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
    eps: Option<f32>,
    min_samples: Option<usize>,
) -> Result<FaceAnalysisSettings, MediaMindError> {
    let db = state.db.read().await;
    let mut settings = face_settings::load(&db);
    settings.enabled = enabled;
    if let Some(eps) = eps {
        settings.eps = eps;
    }
    if let Some(min_samples) = min_samples {
        settings.min_samples = min_samples;
    }
    face_settings::save(&db, &settings)
}

#[tauri::command]
pub async fn get_face_stats(state: State<'_, Arc<AppState>>) -> Result<FaceStats, MediaMindError> {
    let db = state.db.read().await;
    let face_repo = FaceRepository::new(&db);
    let failed: i64 = db.with_conn(|conn| {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM media_task WHERE task_type = 'face_detect' AND status = 'failed'",
            [],
            |row| row.get(0),
        )?)
    })?;
    let queued: i64 = db.with_conn(|conn| {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM media_task
             WHERE task_type = 'face_detect' AND status IN ('pending', 'running')",
            [],
            |row| row.get(0),
        )?)
    })?;
    let clustering: bool = db.with_conn(|conn| {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM media_task
             WHERE task_type = 'face_cluster' AND status IN ('pending', 'running')",
            [],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    })?;

    let model_manager = crate::ai::model::ModelManager::new(&crate::ai::model::default_model_dir());
    let model_available = model_manager.is_available(crate::ai::face::DET_MODEL_ID)
        && model_manager.is_available(crate::ai::face::EMBED_MODEL_ID);

    Ok(FaceStats {
        total_faces: face_repo.count()?,
        assets_with_faces: face_repo.count_assets_with_faces()?,
        person_count: PersonRepository::new(&db).count()?,
        pending: face_repo.pending_count()?,
        queued,
        clustering,
        failed,
        enabled: face_settings::load(&db).enabled,
        model_available: cfg!(feature = "ai") && model_available,
    })
}

#[tauri::command]
pub async fn list_people(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<PersonSummary>, MediaMindError> {
    let db = state.db.read().await;
    let people = PersonRepository::new(&db).list(limit.unwrap_or(40), offset.unwrap_or(0))?;
    Ok(people.into_iter().map(to_summary).collect())
}

#[tauri::command]
pub async fn get_person(
    state: State<'_, Arc<AppState>>,
    person_id: i64,
) -> Result<Option<PersonDetail>, MediaMindError> {
    let db = state.db.read().await;
    let person_repo = PersonRepository::new(&db);
    let Some(person) = person_repo.get(person_id)? else {
        return Ok(None);
    };
    let asset_count = MediaAssetRepository::new(&db).count_by_person(person_id)?;
    Ok(Some(PersonDetail {
        person: to_summary(person),
        asset_count,
    }))
}

#[tauri::command]
pub async fn get_person_assets(
    state: State<'_, Arc<AppState>>,
    person_id: i64,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<MediaAsset>, MediaMindError> {
    let db = state.db.read().await;
    MediaAssetRepository::new(&db).list_by_person(
        person_id,
        limit.unwrap_or(100),
        offset.unwrap_or(0),
    )
}

#[tauri::command]
pub async fn merge_people(
    state: State<'_, Arc<AppState>>,
    source_id: i64,
    target_id: i64,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    PersonRepository::new(&db).merge(source_id, target_id)
}

/// Give a face cluster a display name. An empty name clears it and the UI
/// falls back to "Person N".
#[tauri::command]
pub async fn rename_person(
    state: State<'_, Arc<AppState>>,
    person_id: i64,
    name: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    PersonRepository::new(&db).set_name(person_id, Some(name.as_str()))
}

/// Move a person one slot up or down in the manual ordering.
#[tauri::command]
pub async fn move_person(
    state: State<'_, Arc<AppState>>,
    person_id: i64,
    direction: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    PersonRepository::new(&db).move_person(person_id, &direction)
}

#[tauri::command]
pub async fn remove_face_from_person(
    state: State<'_, Arc<AppState>>,
    face_id: i64,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let face_repo = FaceRepository::new(&db);
    let face = face_repo.get(face_id)?;
    face_repo.set_person(face_id, None)?;
    if let Some(person_id) = face.and_then(|f| f.person_id) {
        PersonRepository::new(&db).recount(person_id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn ignore_face(
    state: State<'_, Arc<AppState>>,
    face_id: i64,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let face_repo = FaceRepository::new(&db);
    let face = face_repo.get(face_id)?;
    face_repo.set_ignored(face_id, true)?;
    if let Some(person_id) = face.and_then(|f| f.person_id) {
        PersonRepository::new(&db).recount(person_id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_asset_faces(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
) -> Result<Vec<crate::db::models::MediaFace>, MediaMindError> {
    let db = state.db.read().await;
    FaceRepository::new(&db).list_for_asset(asset_id)
}

/// Rebuild person groups immediately and return how many people were found.
#[tauri::command]
pub async fn recluster_faces(
    state: State<'_, Arc<AppState>>,
) -> Result<serde_json::Value, MediaMindError> {
    let db = state.db.read().await;
    let rows = FaceRepository::new(&db).list_embeddings()?;
    let ids: Vec<i64> = rows.iter().map(|(id, _)| *id).collect();
    let mut vectors: Vec<Vec<f32>> = rows.into_iter().map(|(_, vector)| vector).collect();
    let settings = face_settings::load(&db);
    let clusters = dbscan(
        &ids,
        &mut vectors,
        ClusterConfig {
            eps: settings.eps,
            min_samples: settings.min_samples,
        },
    );
    let person_count = PersonRepository::new(&db).rebuild_from_clusters(&clusters)?;
    Ok(serde_json::json!({ "person_count": person_count }))
}
