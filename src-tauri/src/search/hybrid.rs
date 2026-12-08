//! Hybrid search engine
//!
//! Combines:
//! 1. Vector similarity search (semantic, when a text model is available)
//! 2. Keyword matching against filename / relative path
//! 3. Metadata filtering (date, source, type)
//!
//! Ranking deliberately excludes recency and resolution bonuses: an old photo
//! is not less relevant just because it is old. Those can be used as tie
//! breakers later, but they must not suppress semantic/keyword matches.

use crate::ai::embedding::cosine_similarity;
use crate::ai::model::ModelManager;
use crate::db::database::Database;
use crate::db::models::{MatchType, MediaAsset, MediaType, SearchResult};
use crate::db::repository::{
    cosine_similarity as db_cosine, EmbeddingRepository, FrameRepository, FullTextRepository,
    MediaAssetRepository,
};
use crate::error::MediaMindError;
use std::sync::Arc;

/// Search query parameters
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    pub text: String,
    pub media_type: Option<String>, // "photo" | "video" | None
    pub source_id: Option<String>,
    pub start_date: Option<i64>, // Unix timestamp
    pub end_date: Option<i64>,
    pub limit: i64,
    pub min_score: Option<f64>,
    pub include_offline: bool,
}

impl SearchQuery {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            limit: 50,
            ..Default::default()
        }
    }
}

/// Parsed search components
#[derive(Debug, Clone)]
pub struct ParsedQuery {
    pub semantic_text: String,
    pub keywords: Vec<String>,
    pub filters: Vec<FilterToken>,
}

#[derive(Debug, Clone)]
pub enum FilterToken {
    Year(i64),
    Month(i64),
    MediaType(String),
    Source(String),
    Before(i64),
    After(i64),
}

/// Hybrid search engine
pub struct HybridSearchEngine {
    db: Database,
    model_manager: Arc<ModelManager>,
}

impl HybridSearchEngine {
    pub fn new(db: Database, model_manager: Arc<ModelManager>) -> Self {
        Self { db, model_manager }
    }

    /// Execute a hybrid search
    pub fn search(&self, query: &SearchQuery) -> Result<Vec<SearchResult>, MediaMindError> {
        let parsed = parse_query(&query.text);

        // Try semantic text embedding first. When no text model is available we
        // fall back to keyword matching, but we never pretend semantic ran.
        let text_embedding = self.compute_text_embedding(&parsed.semantic_text);

        // Step 1: Build candidate set from metadata + (if no semantic) keywords.
        let candidates = self.filter_candidates(query, &parsed, text_embedding.is_none())?;

        if candidates.is_empty() {
            return Ok(vec![]);
        }

        let emb_repo = EmbeddingRepository::new(&self.db);

        // Step 3: Score each candidate
        let mut results: Vec<SearchResult> = Vec::new();

        for asset in &candidates {
            // Keyword score from filename/path. Works immediately after a scan
            // and does not depend on the optional FTS index being rebuilt.
            let keyword_score = self.compute_metadata_score(asset, &parsed);

            // Semantic score (best matching embedding for this asset). Track
            // which frame produced the best score so a video hit can carry the
            // timestamp to jump to; photo embeddings have frame_id = None.
            let (semantic_score, best_frame_id) = match &text_embedding {
                Some(text_emb) => {
                    let asset_id = asset.id.unwrap_or(0);
                    match emb_repo.get_by_asset(asset_id) {
                        Ok(embeddings) => embeddings
                            .iter()
                            .filter(|e| e.vector.len() == text_emb.len())
                            .map(|e| (cosine_similarity(text_emb, &e.vector) as f64, e.frame_id))
                            .fold((0.0f64, None), |(best_s, best_f), (s, f)| {
                                if s > best_s {
                                    (s, f)
                                } else {
                                    (best_s, best_f)
                                }
                            }),
                        Err(_) => (0.0, None),
                    }
                }
                None => (0.0, None),
            };

            // Resolve the matched frame's timestamp (videos only).
            let frame_timestamp_ms = best_frame_id.and_then(|fid| {
                FrameRepository::new(&self.db)
                    .get(fid)
                    .ok()
                    .flatten()
                    .map(|f| f.timestamp_ms)
            });

            // Ranking: semantic leads when available; otherwise keyword only.
            // Recency/quality are intentionally excluded (see module docs).
            let combined = if text_embedding.is_some() {
                0.8 * semantic_score + 0.2 * keyword_score
            } else {
                keyword_score
            };

            if let Some(min) = query.min_score {
                if combined < min {
                    continue;
                }
            }

            let match_type = if semantic_score > 0.1 && keyword_score > 0.1 {
                MatchType::Hybrid
            } else if semantic_score > 0.1 {
                MatchType::Semantic
            } else if keyword_score > 0.1 {
                MatchType::Text
            } else {
                MatchType::Metadata
            };

            results.push(SearchResult {
                asset_id: asset.id.unwrap_or(0),
                score: combined,
                asset: Some(asset.clone()),
                frame_timestamp_ms,
                match_type,
            });
        }

        // Sort by score descending
        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Limit results
        results.truncate(query.limit as usize);

        Ok(results)
    }

    /// Filter candidates based on query parameters.
    ///
    /// `apply_keyword_filter` restricts candidates to those whose filename or
    /// path contains a keyword. This is used when semantic search is
    /// unavailable; when a text embedding exists, all metadata-filtered
    /// candidates are ranked semantically instead of being pre-filtered.
    fn filter_candidates(
        &self,
        query: &SearchQuery,
        parsed: &ParsedQuery,
        apply_keyword_filter: bool,
    ) -> Result<Vec<MediaAsset>, MediaMindError> {
        // Start building filter conditions
        let mut sql = String::from("SELECT * FROM media_asset WHERE 1=1");
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if !query.include_offline {
            sql.push_str(" AND status = 'active'");
        }

        if let Some(ref mt) = query.media_type {
            sql.push_str(" AND media_type = ?");
            params.push(Box::new(mt.clone()));
        }

        if let Some(ref sid) = query.source_id {
            sql.push_str(" AND source_id = ?");
            params.push(Box::new(sid.clone()));
        }

        if let Some(start) = query.start_date {
            sql.push_str(" AND COALESCE(captured_at, modified_at) >= ?");
            params.push(Box::new(start));
        }

        if let Some(end) = query.end_date {
            sql.push_str(" AND COALESCE(captured_at, modified_at) <= ?");
            params.push(Box::new(end));
        }

        // Parse year/month filters from query text
        for filter in &parsed.filters {
            match filter {
                FilterToken::Year(year) => {
                    let start = chrono::NaiveDate::from_ymd_opt(*year as i32, 1, 1)
                        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap())
                        .and_hms_opt(0, 0, 0)
                        .unwrap()
                        .and_utc()
                        .timestamp();
                    let end = chrono::NaiveDate::from_ymd_opt(*year as i32, 12, 31)
                        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2024, 12, 31).unwrap())
                        .and_hms_opt(23, 59, 59)
                        .unwrap()
                        .and_utc()
                        .timestamp();
                    sql.push_str(" AND COALESCE(captured_at, modified_at) BETWEEN ? AND ?");
                    params.push(Box::new(start));
                    params.push(Box::new(end));
                }
                FilterToken::Month(month) => {
                    // Filter by month of year regardless of year
                    sql.push_str(" AND strftime('%m', datetime(COALESCE(captured_at, modified_at), 'unixepoch')) = ?");
                    params.push(Box::new(format!("{:02}", month)));
                }
                FilterToken::MediaType(mt) => {
                    sql.push_str(" AND media_type = ?");
                    params.push(Box::new(mt.clone()));
                }
                FilterToken::Before(ts) => {
                    sql.push_str(" AND COALESCE(captured_at, modified_at) <= ?");
                    params.push(Box::new(*ts));
                }
                FilterToken::After(ts) => {
                    sql.push_str(" AND COALESCE(captured_at, modified_at) >= ?");
                    params.push(Box::new(*ts));
                }
                _ => {}
            }
        }

        // Match keywords against the filename or relative path. Without this,
        // every query returned the same most-recent assets even when nothing
        // matched. Any keyword may match; scoring below ranks the best ones.
        if apply_keyword_filter && !parsed.keywords.is_empty() {
            sql.push_str(" AND (");
            for (index, keyword) in parsed.keywords.iter().enumerate() {
                if index > 0 {
                    sql.push_str(" OR ");
                }
                sql.push_str("(LOWER(filename) LIKE ? OR LOWER(relative_path) LIKE ?)");
                let pattern = format!("%{}%", like_keyword(keyword));
                params.push(Box::new(pattern.clone()));
                params.push(Box::new(pattern));
            }
            sql.push_str(")");
        }

        // Limit initial candidate pool
        let limit = 5000; // Initial candidate limit for reranking
        sql.push_str(" ORDER BY COALESCE(captured_at, modified_at) DESC LIMIT ?");
        params.push(Box::new(limit));

        let conn = self.db.conn().lock();
        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        let mut stmt = conn.prepare(&sql)?;
        let candidates = stmt
            .query_map(rusqlite::params_from_iter(params_refs.iter()), |row| {
                Ok(MediaAsset {
                    id: row.get(0)?,
                    source_id: row.get(1)?,
                    relative_path: row.get(2)?,
                    filename: row.get(3)?,
                    extension: row.get(4)?,
                    media_type: row.get(5)?,
                    file_size: row.get(6)?,
                    modified_at: row.get(7)?,
                    captured_at: row.get(8)?,
                    width: row.get(9)?,
                    height: row.get(10)?,
                    duration_ms: row.get(11)?,
                    file_hash: row.get(12)?,
                    perceptual_hash: row.get(13)?,
                    thumbnail_path: row.get(14)?,
                    status: row.get(15)?,
                    ai_indexed: row.get(16)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(candidates)
    }

    /// Compute text embedding if model is available
    fn compute_text_embedding(&self, text: &str) -> Option<Vec<f32>> {
        #[cfg(feature = "ai")]
        {
            use crate::ai::embedding::EmbeddingGenerator;
            if text.trim().is_empty() {
                return None;
            }
            let generator = EmbeddingGenerator::new(self.model_manager.clone());
            if !generator.can_generate_text_embeddings() {
                return None;
            }
            generator.generate_text_embedding(text).ok()
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = text;
            let _ = &self.model_manager;
            // No ONNX inference compiled in; keyword search is the fallback.
            None
        }
    }

    /// Compute metadata matching score
    fn compute_metadata_score(&self, asset: &MediaAsset, parsed: &ParsedQuery) -> f64 {
        let mut score = 0.0f64;
        let filename_lower = asset.filename.to_lowercase();
        let path_lower = asset.relative_path.to_lowercase();

        // Check keyword matches
        for keyword in &parsed.keywords {
            let kw_lower = keyword.to_lowercase();
            if filename_lower.contains(&kw_lower) {
                score += 0.3;
            }
            if path_lower.contains(&kw_lower) {
                score += 0.2;
            }
        }

        score.min(1.0)
    }

    /// Quick search for autocomplete suggestions
    pub fn suggest(&self, prefix: &str, limit: i64) -> Result<Vec<String>, MediaMindError> {
        let fts_repo = FullTextRepository::new(&self.db);
        let results = fts_repo.search(prefix, limit)?;
        let asset_repo = MediaAssetRepository::new(&self.db);

        let mut suggestions = Vec::new();
        for r in results {
            if let Ok(Some(asset)) = asset_repo.get(r.asset_id) {
                suggestions.push(asset.filename);
                if suggestions.len() as i64 >= limit {
                    break;
                }
            }
        }

        Ok(suggestions)
    }
}

/// Normalize a user keyword for a parameterized LIKE expression. Percent and
/// underscore are removed so user input cannot act as a SQL wildcard.
fn like_keyword(keyword: &str) -> String {
    keyword
        .to_lowercase()
        .chars()
        .filter(|c| *c != '%' && *c != '_')
        .collect()
}

/// Parse search query into components
pub fn parse_query(text: &str) -> ParsedQuery {
    let mut filters = Vec::new();
    let mut keywords = Vec::new();
    let mut semantic_words = Vec::new();

    let now = chrono::Utc::now();

    for word in text.split_whitespace() {
        // Try to parse year (4 digits)
        if let Ok(year) = word.parse::<i64>() {
            if (1970..=2100).contains(&year) {
                filters.push(FilterToken::Year(year));
                continue;
            }
        }

        // Check for before/after date patterns
        let word_lower = word.to_lowercase();
        if word_lower == "before:" || word_lower == "before" {
            continue;
        }
        if word_lower == "after:" || word_lower == "after" {
            continue;
        }

        // Media type keywords
        if word_lower == "video" || word_lower == "videos" {
            filters.push(FilterToken::MediaType("video".to_string()));
            continue;
        }
        if word_lower == "photo"
            || word_lower == "photos"
            || word_lower == "picture"
            || word_lower == "pictures"
        {
            filters.push(FilterToken::MediaType("photo".to_string()));
            continue;
        }

        semantic_words.push(word.to_string());
        keywords.push(word.to_string());
    }

    ParsedQuery {
        semantic_text: semantic_words.join(" "),
        keywords,
        filters,
    }
}

/// Get similar assets (more-like-this)
pub fn find_similar_assets(
    db: &Database,
    asset_id: i64,
    limit: i64,
) -> Result<Vec<SearchResult>, MediaMindError> {
    let emb_repo = EmbeddingRepository::new(db);
    let asset_repo = MediaAssetRepository::new(db);

    // Get query embeddings
    let query_embs = emb_repo.get_by_asset(asset_id)?;
    if query_embs.is_empty() {
        return Ok(vec![]);
    }

    // Get all assets with embeddings
    let conn = db.conn().lock();
    let mut stmt = conn
        .prepare("SELECT DISTINCT asset_id FROM media_embedding WHERE asset_id != ?1 LIMIT 500")?;
    let candidate_ids: Vec<i64> = stmt
        .query_map(rusqlite::params![asset_id], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut results: Vec<SearchResult> = Vec::new();

    for cand_id in candidate_ids {
        let cand_embs = emb_repo.get_by_asset(cand_id)?;
        let mut max_sim = 0.0f64;

        for q_emb in &query_embs {
            for c_emb in &cand_embs {
                let sim = db_cosine(&q_emb.vector, &c_emb.vector);
                if sim > max_sim {
                    max_sim = sim;
                }
            }
        }

        if max_sim > 0.5 {
            let asset = asset_repo
                .get(cand_id)?
                .unwrap_or_else(|| MediaAsset::new("", "", "", MediaType::Photo));
            results.push(SearchResult {
                asset_id: cand_id,
                score: max_sim,
                asset: Some(asset),
                frame_timestamp_ms: None,
                match_type: MatchType::Semantic,
            });
        }
    }

    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(limit as usize);

    Ok(results)
}
