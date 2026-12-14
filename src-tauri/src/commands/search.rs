//! Search commands

use crate::ai::model::{default_model_dir, ModelManager};
use crate::db::models::{MatchType, SearchHistoryEntry, SearchResult};
use crate::db::repository::SearchHistoryRepository;
use crate::error::MediaMindError;
use crate::search::hybrid::{HybridSearchEngine, SearchQuery};
use crate::search::query_parser::AppliedFilter;
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: i64,
    pub query: String,
    pub used_semantic: bool,
    /// What the parser understood, so the UI can show removable filter chips.
    pub applied_filters: Vec<AppliedFilter>,
    /// The text left for the semantic encoder.
    pub parsed_text: String,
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
    min_score: Option<f64>,
    record_history: Option<bool>,
) -> Result<SearchResponse, MediaMindError> {
    let db = state.db.read().await.clone();

    let model_manager = Arc::new(ModelManager::new(&default_model_dir()));

    let engine = HybridSearchEngine::new(db.clone(), model_manager);

    let query = SearchQuery {
        text: text.clone(),
        media_type: media_type.clone(),
        source_id: source_id.clone(),
        start_date,
        end_date,
        limit: limit.unwrap_or(50),
        min_score,
        ..Default::default()
    };

    let (results, parsed) = engine.search_detailed(&query)?;
    let total = results.len() as i64;
    let used_semantic = results
        .iter()
        .any(|r| matches!(r.match_type, MatchType::Semantic | MatchType::Hybrid));

    // Only explicit submissions ("Enter", a history click, a suggestion click)
    // are recorded; typing would otherwise fill the list with prefixes.
    if record_history.unwrap_or(false) && !text.trim().is_empty() {
        let filters = serde_json::json!({
            "media_type": media_type,
            "source_id": source_id,
            "start_date": start_date,
            "end_date": end_date,
            "parsed": parsed
                .applied
                .iter()
                .map(|filter| format!("{}:{}", filter.kind, filter.label))
                .collect::<Vec<_>>(),
        })
        .to_string();
        let _ = SearchHistoryRepository::new(&db).record(&text, Some(&filters), total);
    }

    Ok(SearchResponse {
        results,
        total,
        query: text,
        used_semantic,
        applied_filters: parsed.applied,
        parsed_text: parsed.semantic_text,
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
    let model_manager = Arc::new(ModelManager::new(&default_model_dir()));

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

/// Recent searches, newest first.
#[tauri::command]
pub async fn list_search_history(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
) -> Result<Vec<SearchHistoryEntry>, MediaMindError> {
    let db = state.db.read().await;
    SearchHistoryRepository::new(&db).list(limit.unwrap_or(10))
}

#[tauri::command]
pub async fn clear_search_history(state: State<'_, Arc<AppState>>) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    SearchHistoryRepository::new(&db).clear()
}

#[tauri::command]
pub async fn delete_search_history(
    state: State<'_, Arc<AppState>>,
    id: i64,
) -> Result<bool, MediaMindError> {
    let db = state.db.read().await;
    SearchHistoryRepository::new(&db).delete(id)
}
