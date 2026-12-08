//! Search commands

use crate::ai::model::ModelManager;
use crate::db::database::Database;
use crate::db::models::SearchResult;
use crate::error::MediaMindError;
use crate::search::hybrid::{HybridSearchEngine, SearchQuery};
use crate::AppState;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: i64,
    pub query: String,
    pub used_semantic: bool,
}

/// Perform a hybrid search
#[tauri::command]
pub async fn search(
    state: State<'_, Arc<AppState>>,
    text: String,
    media_type: Option<String>,
    source_id: Option<String>,
    start_date: Option<i64>,
    end_date: Option<i64>,
    limit: Option<i64>,
) -> Result<SearchResponse, MediaMindError> {
    let db = state.db.read().await.clone();

    let model_dir = PathBuf::from("models");
    let model_manager = Arc::new(ModelManager::new(&model_dir));

    let engine = HybridSearchEngine::new(db, model_manager);

    let query = SearchQuery {
        text: text.clone(),
        media_type,
        source_id,
        start_date,
        end_date,
        limit: limit.unwrap_or(50),
        ..Default::default()
    };

    let results = engine.search(&query)?;
    let total = results.len() as i64;

    Ok(SearchResponse {
        results,
        total,
        query: text,
        used_semantic: false, // No local text embedding model is configured yet
    })
}

/// Get search suggestions as user types
#[tauri::command]
pub async fn suggest(
    state: State<'_, Arc<AppState>>,
    prefix: String,
    limit: Option<i64>,
) -> Result<Vec<String>, MediaMindError> {
    let db = state.db.read().await.clone();
    let model_dir = PathBuf::from("models");
    let model_manager = Arc::new(ModelManager::new(&model_dir));

    let engine = HybridSearchEngine::new(db, model_manager);
    engine.suggest(&prefix, limit.unwrap_or(10))
}

/// Find similar assets to a given asset
#[tauri::command]
pub async fn find_similar(
    state: State<'_, Arc<AppState>>,
    asset_id: i64,
    limit: Option<i64>,
) -> Result<Vec<SearchResult>, MediaMindError> {
    let db = state.db.read().await.clone();
    crate::search::hybrid::find_similar_assets(&db, asset_id, limit.unwrap_or(20))
}
