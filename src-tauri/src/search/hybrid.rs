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
use crate::db::models::{MatchType, MediaAsset, MediaType, MovieMeta, SearchResult};
use crate::db::repository::{
    cosine_similarity as db_cosine, EmbeddingRepository, FrameRepository, FullTextRepository,
    MediaAssetRepository, MovieMetaRepository, TagRepository, TranscriptRepository,
};
use crate::error::MediaMindError;
use chrono::Datelike;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Score for a hit that satisfied only a filter (year/type), not a term.
/// Above the UI's "balanced" cut-off (0.3) so these results stay visible.
const FILTER_ONLY_SCORE: f64 = 0.4;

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
        let mut parsed = parse_query(&query.text);

        // Try semantic text embedding first. When no text model is available we
        // fall back to keyword matching, but we never pretend semantic ran.
        let semantic_text = self.translate_query(&parsed.semantic_text);
        let text_embedding = self.compute_text_embedding(&semantic_text);

        // Step 1: Build candidate set from metadata + (if no semantic) keywords.
        let mut candidates = self.filter_candidates(query, &parsed, text_embedding.is_none())?;

        // A bare year ("2026") is a date filter by default, but it can also be
        // part of a filename. Only after the strict pass finds nothing do we
        // retry with the number treated as a keyword.
        if candidates.is_empty() {
            if let Some(relaxed) = relax_year_filters(&parsed) {
                if let Ok(alt) = self.filter_candidates(query, &relaxed, text_embedding.is_none()) {
                    if !alt.is_empty() {
                        parsed = relaxed;
                        candidates = alt;
                    }
                }
            }
        }

        // A query that is nothing but filters ("2026") has no term to score
        // against, so every candidate ties at zero and the noise floor below
        // drops the entire result set. Date-filtered hits are real matches:
        // keep them at a fixed score and preserve the recency ordering that
        // the candidate query already produced.
        let pure_filter_query = parsed.keywords.is_empty() && parsed.semantic_text.is_empty();

        // Subtitle matches are a separate candidate source: a line of dialogue
        // is strong evidence even when no visual frame matches.
        let subtitle_hits = self.subtitle_matches(&parsed.keywords);
        let subtitle_score = |asset_id: i64| subtitle_hits.get(&asset_id).copied();
        if !subtitle_hits.is_empty() {
            let existing: HashSet<i64> = candidates.iter().filter_map(|a| a.id).collect();
            let missing: Vec<i64> = subtitle_hits
                .keys()
                .filter(|id| !existing.contains(id))
                .copied()
                .collect();
            if !missing.is_empty() {
                if let Ok(extras) = MediaAssetRepository::new(&self.db).get_many(&missing) {
                    for asset in extras {
                        if self.asset_matches_query(&asset, query, &parsed) {
                            candidates.push(asset);
                        }
                    }
                }
            }
        }

        if candidates.is_empty() {
            return Ok(vec![]);
        }

        let emb_repo = EmbeddingRepository::new(&self.db);
        let movie_meta = MovieMetaRepository::new(&self.db)
            .get_many(&candidates.iter().filter_map(|a| a.id).collect::<Vec<_>>())
            .unwrap_or_default();

        let tag_map = TagRepository::new(&self.db)
            .names_by_assets(&candidates.iter().filter_map(|a| a.id).collect::<Vec<_>>())
            .unwrap_or_default();

        // Step 3: Score each candidate
        let mut results: Vec<SearchResult> = Vec::new();
        let mut best_semantic = 0.0f64;
        let mut best_semantic_photo = 0.0f64;
        let mut best_semantic_video = 0.0f64;

        for asset in &candidates {
            let asset_id = asset.id.unwrap_or(0);
            // Keyword score from filename/path, movie title/actors. Works
            // immediately after a scan and does not depend on FTS.
            let keyword_score = self.compute_metadata_score(
                asset,
                &parsed,
                movie_meta.get(&asset_id),
                tag_map.get(&asset_id).map(|v| v.as_slice()),
            );
            let subtitle = subtitle_score(asset_id);
            let text_score = keyword_score.max(subtitle.map(|(score, _)| score).unwrap_or(0.0));

            // Semantic score (best matching embedding for this asset). Track
            // which frame produced the best score so a video hit can carry the
            // timestamp to jump to; photo embeddings have frame_id = None.
            let (semantic_score, best_frame_id) = match &text_embedding {
                Some(text_emb) => match emb_repo.get_by_asset(asset_id) {
                    Ok(embeddings) => {
                        let mut scored: Vec<(f64, Option<i64>)> = embeddings
                            .iter()
                            .filter(|e| e.vector.len() == text_emb.len())
                            .map(|e| (cosine_similarity(text_emb, &e.vector) as f64, e.frame_id))
                            .collect();
                        if scored.is_empty() {
                            (0.0, None)
                        } else {
                            scored.sort_by(|a, b| {
                                b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)
                            });
                            // Average the best 3 frames instead of taking the
                            // single loudest one. A feature-length film has so
                            // many frames that *some* frame scores moderately
                            // for any query; max() therefore made every video
                            // match everything. Photos have one vector, so this
                            // is identical for them.
                            let k = scored.len().min(3);
                            let avg = scored[..k].iter().map(|(s, _)| *s).sum::<f64>() / k as f64;
                            (avg, scored[0].1)
                        }
                    }
                    Err(_) => (0.0, None),
                },
                None => (0.0, None),
            };
            best_semantic = best_semantic.max(semantic_score);
            if asset.media_type == "video" {
                best_semantic_video = best_semantic_video.max(semantic_score);
            } else {
                best_semantic_photo = best_semantic_photo.max(semantic_score);
            }

            // Resolve the matched frame's timestamp (videos only). Subtitle
            // hits provide a timestamp even when no frame vector matched.
            let frame_timestamp_ms = best_frame_id
                .and_then(|fid| {
                    FrameRepository::new(&self.db)
                        .get(fid)
                        .ok()
                        .flatten()
                        .map(|f| f.timestamp_ms)
                })
                .or_else(|| subtitle.map(|(_, start_ms)| start_ms));

            // Ranking: semantic leads when available; otherwise text only.
            // Recency/quality are intentionally excluded (see module docs).
            let combined = if pure_filter_query {
                FILTER_ONLY_SCORE
            } else if text_embedding.is_some() {
                // Keep the cosine scale: the UI's thresholds (0.12 / 0.2 /
                // 0.3) are compared against this value. Scaling pure semantic
                // hits by 0.85 made a cosine of 0.26 the effective Balanced
                // cut-off, so ordinary photo matches were dropped.
                let blended = 0.85 * semantic_score + 0.15 * text_score;
                semantic_score.max(blended).max(text_score * 0.9)
            } else {
                text_score
            };

            if let Some(min) = query.min_score {
                if combined < min {
                    continue;
                }
            }

            let match_type = if semantic_score > 0.1 && text_score > 0.1 {
                MatchType::Hybrid
            } else if semantic_score > 0.1 {
                MatchType::Semantic
            } else if text_score > 0.1 {
                MatchType::Text
            } else {
                MatchType::Metadata
            };

            results.push(SearchResult {
                asset_id,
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

        // Drop noise. With a text model every candidate gets a semantic score,
        // so without a cut-off an unrelated query returns the whole library.
        // CLIP cosine for unrelated content sits around 0.2; keep a floor plus
        // a relative band around the best hit. Keyword-only mode keeps genuine
        // text/subtitle hits.
        //
        // Photos and videos are scored on different scales: a photo has a
        // single embedding, while a video's score is the average of its best
        // frames. Using one global floor lets a high-scoring photo suppress
        // every video, so each type gets its own noise floor.
        if pure_filter_query {
            // No noise floor for pure-filter queries (e.g. "2026").
        } else if text_embedding.is_some() {
            let photo_floor = (best_semantic_photo * 0.8).max(0.18);
            let video_floor = (best_semantic_video * 0.8).max(0.18);
            results.retain(|r| {
                let f = match r.asset.as_ref().map(|a| a.media_type.as_str()) {
                    Some("video") => video_floor,
                    _ => photo_floor,
                };
                r.score >= f
            });
        } else {
            results.retain(|r| r.score >= 0.1);
        }

        // Limit results
        results.truncate(query.limit as usize);

        tracing::info!(
            "search '{}': semantic_available={} best_semantic={:.3} candidates={} kept={}",
            query.text,
            text_embedding.is_some(),
            best_semantic,
            candidates.len(),
            results.len()
        );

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
        } else {
            // No explicit source: skip disabled sources.
            sql.push_str(" AND source_id IN (SELECT id FROM media_source WHERE enabled = 1)");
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
                sql.push_str(
                    "(LOWER(filename) LIKE ? OR LOWER(relative_path) LIKE ? OR EXISTS (
                        SELECT 1 FROM media_movie_meta mm
                        WHERE mm.asset_id = media_asset.id
                          AND (LOWER(COALESCE(mm.title, '')) LIKE ?
                               OR LOWER(COALESCE(mm.actors, '')) LIKE ?))
                     OR EXISTS (
                        SELECT 1 FROM asset_tag at
                          JOIN tag tg ON tg.id = at.tag_id
                         WHERE at.asset_id = media_asset.id
                           AND LOWER(tg.name) LIKE ?))",
                );
                let pattern = format!("%{}%", like_keyword(keyword));
                for _ in 0..5 {
                    params.push(Box::new(pattern.clone()));
                }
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

    /// Translate a Chinese query to English before CLIP encoding.
    ///
    /// Uses the local Opus-MT model when installed; otherwise falls back to the
    /// built-in dictionary so search still works without the extra download.
    fn translate_query(&self, text: &str) -> String {
        let has_cjk = text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        if !has_cjk {
            return text.to_string();
        }

        #[cfg(feature = "ai")]
        {
            use crate::ai::translator::Translator;
            let translator = Translator::new(self.model_manager.model_dir().to_path_buf());
            if translator.is_available() {
                match translator.translate(text) {
                    Ok(english) if !english.trim().is_empty() => {
                        tracing::info!("Translated query '{}' -> '{}'", text, english);
                        return format!("{} {}", english, text);
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!("Query translation failed: {e}"),
                }
            }
        }

        expand_cjk_query(text)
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
            match generator.generate_text_embedding(text) {
                Ok(vector) => Some(vector),
                Err(e) => {
                    tracing::warn!(
                        "Semantic query embedding unavailable, using keyword search only: {e}"
                    );
                    None
                }
            }
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = text;
            let _ = &self.model_manager;
            // No ONNX inference compiled in; keyword search is the fallback.
            None
        }
    }

    /// Compute metadata matching score, including movie title/actors.
    fn compute_metadata_score(
        &self,
        asset: &MediaAsset,
        parsed: &ParsedQuery,
        movie_meta: Option<&MovieMeta>,
        tags: Option<&[String]>,
    ) -> f64 {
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
            if let Some(meta) = movie_meta {
                if meta
                    .title
                    .as_ref()
                    .map(|title| title.to_lowercase().contains(&kw_lower))
                    .unwrap_or(false)
                {
                    score += 0.5;
                }
                if meta
                    .actors
                    .iter()
                    .any(|actor| actor.to_lowercase().contains(&kw_lower))
                {
                    score += 0.35;
                }
            }
        }

        // User tags are explicit evidence; an exact tag match is stronger than
        // a filename substring.
        if let Some(tags) = tags {
            for tag in tags {
                let tag_lower = tag.to_lowercase();
                for keyword in &parsed.keywords {
                    let kw_lower = keyword.to_lowercase();
                    if tag_lower == kw_lower {
                        score += 0.7;
                    } else if tag_lower.contains(&kw_lower) {
                        score += 0.4;
                    }
                }
            }
        }

        score.min(1.0)
    }

    /// Map assets to `(score, timestamp)` for subtitle cues that contain any
    /// query keyword.
    fn subtitle_matches(&self, keywords: &[String]) -> HashMap<i64, (f64, i64)> {
        let repo = TranscriptRepository::new(&self.db);
        let mut hits: HashMap<i64, (f64, i64)> = HashMap::new();

        for keyword in keywords {
            // A single character matches almost every subtitle line and made
            // arbitrary queries return a random video.
            if keyword.chars().count() < 2 {
                continue;
            }
            let Ok(rows) = repo.search(keyword, 100) else {
                continue;
            };
            for (asset_id, start_ms, _) in rows {
                let entry = hits.entry(asset_id).or_insert((0.0, start_ms));
                entry.0 = entry.0.max(0.6);
                if start_ms < entry.1 {
                    entry.1 = start_ms;
                }
            }
        }

        hits
    }

    /// Apply the same type/source/date filters used by the SQL candidate query
    /// to assets discovered through subtitles.
    fn asset_matches_query(
        &self,
        asset: &MediaAsset,
        query: &SearchQuery,
        parsed: &ParsedQuery,
    ) -> bool {
        if !query.include_offline && asset.status != "active" {
            return false;
        }
        if let Some(media_type) = &query.media_type {
            if &asset.media_type != media_type {
                return false;
            }
        }
        if let Some(source_id) = &query.source_id {
            if &asset.source_id != source_id {
                return false;
            }
        } else {
            // Skip disabled sources when no explicit source is selected.
            let enabled = self
                .db
                .with_conn(|conn| {
                    Ok(conn
                        .query_row(
                            "SELECT COALESCE(enabled, 1) FROM media_source WHERE id = ?1",
                            rusqlite::params![asset.source_id],
                            |row| row.get::<_, i64>(0),
                        )
                        .map(|v| v != 0)
                        .unwrap_or(true))
                })
                .unwrap_or(true);
            if !enabled {
                return false;
            }
        }

        let timestamp = asset.captured_at.or(asset.modified_at).unwrap_or(0);
        if let Some(start) = query.start_date {
            if timestamp < start {
                return false;
            }
        }
        if let Some(end) = query.end_date {
            if timestamp > end {
                return false;
            }
        }

        let datetime = chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0)
            .map(|value| value.naive_utc());
        for filter in &parsed.filters {
            match filter {
                FilterToken::Year(year) => {
                    let matches = datetime
                        .map(|dt| dt.year() as i64 == *year)
                        .unwrap_or(false);
                    if !matches {
                        return false;
                    }
                }
                FilterToken::Month(month) => {
                    let matches = datetime
                        .map(|dt| dt.month() as i64 == *month)
                        .unwrap_or(false);
                    if !matches {
                        return false;
                    }
                }
                FilterToken::MediaType(media_type) => {
                    if &asset.media_type != media_type {
                        return false;
                    }
                }
                FilterToken::Before(ts) => {
                    if timestamp > *ts {
                        return false;
                    }
                }
                FilterToken::After(ts) => {
                    if timestamp < *ts {
                        return false;
                    }
                }
                FilterToken::Source(_) => {}
            }
        }
        true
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
/// Map common Chinese query words to English before CLIP text encoding.
///
/// The bundled CLIP text tower was trained on English; feeding Chinese
/// directly yields embeddings that match almost nothing. Translating a small,
/// high-frequency vocabulary makes queries such as “女人” or “脸” work without
/// shipping a second model.
fn expand_cjk_query(text: &str) -> String {
    const MAP: &[(&str, &str)] = &[
        // People
        ("女人", "woman"),
        ("女性", "woman"),
        ("男人", "man"),
        ("男性", "man"),
        ("女孩", "girl"),
        ("男孩", "boy"),
        ("孩子", "child"),
        ("儿童", "child"),
        ("婴儿", "baby"),
        ("老人", "elderly person"),
        ("年轻人", "young person"),
        ("人物", "person"),
        ("人", "person"),
        ("脸", "face"),
        ("人脸", "face"),
        ("侧脸", "profile face"),
        ("眼睛", "eyes"),
        ("头发", "hair"),
        ("手", "hand"),
        ("微笑", "smile"),
        ("背影", "back view"),
        ("自拍", "selfie"),
        ("合影", "group photo"),
        ("全家福", "family photo"),
        // Colours
        ("红衣服", "red clothes"),
        ("红色", "red"),
        ("红", "red"),
        ("蓝", "blue"),
        ("绿", "green"),
        ("黄", "yellow"),
        ("黑", "black"),
        ("白", "white"),
        ("紫", "purple"),
        ("粉", "pink"),
        ("橙", "orange"),
        ("灰", "gray"),
        ("棕", "brown"),
        ("金色", "gold"),
        ("银色", "silver"),
        // Clothing
        ("衣服", "clothes"),
        ("衬衫", "shirt"),
        ("连衣裙", "dress"),
        ("裙子", "skirt"),
        ("西装", "suit"),
        ("帽子", "hat"),
        ("眼镜", "glasses"),
        ("口罩", "mask"),
        ("校服", "school uniform"),
        ("泳衣", "swimsuit"),
        ("泳池", "swimming pool"),
        ("游泳", "swimming"),
        // Places and nature
        ("海边", "beach"),
        ("海滩", "beach"),
        ("沙滩", "beach sand"),
        ("海", "sea"),
        ("湖", "lake"),
        ("河", "river"),
        ("山", "mountain"),
        ("森林", "forest"),
        ("公园", "park"),
        ("街道", "street"),
        ("城市", "city"),
        ("桥", "bridge"),
        ("建筑", "building"),
        ("天空", "sky"),
        ("日落", "sunset"),
        ("日出", "sunrise"),
        ("夜晚", "night"),
        ("雪", "snow"),
        ("雨", "rain"),
        ("花", "flower"),
        ("树", "tree"),
        ("草地", "grass"),
        ("风景", "landscape"),
        ("室内", "indoor"),
        ("室外", "outdoor"),
        ("房间", "room"),
        ("厨房", "kitchen"),
        ("卧室", "bedroom"),
        ("办公室", "office"),
        ("教室", "classroom"),
        ("餐厅", "restaurant"),
        ("商店", "shop"),
        ("车站", "station"),
        ("机场", "airport"),
        ("地铁", "subway"),
        // Transport
        ("汽车", "car"),
        ("自行车", "bicycle"),
        ("摩托车", "motorcycle"),
        ("船", "boat"),
        ("飞机", "airplane"),
        ("火车", "train"),
        // Objects
        ("桌子", "table"),
        ("椅子", "chair"),
        ("电脑", "computer"),
        ("手机", "phone"),
        ("屏幕", "screen"),
        ("书", "book"),
        ("杯子", "cup"),
        ("瓶子", "bottle"),
        ("食物", "food"),
        ("美食", "food"),
        ("蛋糕", "cake"),
        ("咖啡", "coffee"),
        ("啤酒", "beer"),
        ("文档", "document"),
        // Animals
        ("猫", "cat"),
        ("狗", "dog"),
        ("动物", "animal"),
        ("鸟", "bird"),
        ("鱼", "fish"),
        ("马", "horse"),
        ("牛", "cow"),
        ("羊", "sheep"),
        // Actions
        ("跑步", "running"),
        ("走路", "walking"),
        ("坐着", "sitting"),
        ("站着", "standing"),
        ("跳舞", "dancing"),
        ("唱歌", "singing"),
        ("吃饭", "eating"),
        ("喝水", "drinking"),
        ("阅读", "reading"),
        ("工作", "working"),
        ("拍照", "taking photo"),
        ("拥抱", "hugging"),
        ("接吻", "kissing"),
        ("握手", "handshake"),
        ("打架", "fighting"),
        ("哭", "crying"),
        ("笑", "laughing"),
        // Events
        ("婚礼", "wedding"),
        ("生日", "birthday"),
        ("会议", "meeting"),
        ("舞台", "stage"),
        ("演唱会", "concert"),
        ("运动", "sport"),
        ("足球", "soccer"),
        ("篮球", "basketball"),
    ];

    // Longest match first, then remove matched text so "女人" does not also
    // fire "人" and "红衣服" does not also fire "红" + "衣服".
    let mut entries: Vec<&(&str, &str)> = MAP.iter().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.0.chars().count()));

    let mut working = text.to_string();
    let mut extra: Vec<&str> = Vec::new();
    for entry in entries {
        let (zh, en) = (entry.0, entry.1);
        if working.contains(zh) {
            if !extra.contains(&en) {
                extra.push(en);
            }
            working = working.replace(zh, " ");
        }
    }

    if extra.is_empty() {
        text.to_string()
    } else {
        format!("{} {}", text, extra.join(" "))
    }
}

/// Characters that separate query tokens: ASCII/Unicode whitespace plus the
/// punctuation people actually type around Chinese and English keywords.
fn is_query_separator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ',' | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | '"'
                | '\''
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '/'
                | '\\'
                | '|'
                | '+'
                | '='
                | '*'
                | '&'
                | '^'
                | '%'
                | '$'
                | '#'
                | '@'
                | '~'
                | '`'
                | '-'
                | '_'
                | '。'
                | '、'
                | '；'
                | '：'
                | '！'
                | '？'
                | '…'
                | '—'
                | '～'
                | '·'
                | '「'
                | '」'
                | '『'
                | '』'
                | '（'
                | '）'
                | '【'
                | '】'
                | '《'
                | '》'
                | '〈'
                | '〉'
                | '〔'
                | '〕'
                | '“'
                | '”'
                | '‘'
                | '’'
        )
}

/// Normalize a raw query before tokenizing:
///
/// - full-width ASCII (U+FF01..=U+FF5E) becomes half-width, so `２０２３` is a year
/// - the ideographic space (U+3000) becomes a normal space
/// - whitespace runs collapse to a single space
///
/// Only ASCII-compatible forms are folded; Chinese characters are untouched.
fn normalize_query_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_was_space = false;

    for ch in text.chars() {
        let ch = match ch {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(ch as u32 - 0xfee0).unwrap_or(ch),
            other => other,
        };

        if ch.is_whitespace() {
            if !last_was_space && !out.is_empty() {
                out.push(' ');
            }
            last_was_space = true;
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }

    out.trim().to_string()
}

/// Split a normalized query into tokens, dropping punctuation-only fragments.
fn tokenize_query(text: &str) -> Vec<String> {
    normalize_query_text(text)
        .split(is_query_separator)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

/// `2023年` / `２０２３年` -> `Some(2023)`, used for date filters.
fn year_with_suffix(word: &str) -> Option<i64> {
    let prefix = word.strip_suffix('年')?;
    let year = prefix.parse::<i64>().ok()?;
    (1970..=2100).contains(&year).then_some(year)
}

/// Demote `Year` filters back to keywords.
///
/// `2026` alone is ambiguous: it may mean "files from 2026" or "files named
/// 2026". The filter is applied first because it is cheaper, but when it
/// matches nothing the same token is retried as a plain keyword.
fn relax_year_filters(parsed: &ParsedQuery) -> Option<ParsedQuery> {
    let years: Vec<i64> = parsed
        .filters
        .iter()
        .filter_map(|f| match f {
            FilterToken::Year(y) => Some(*y),
            _ => None,
        })
        .collect();

    if years.is_empty() {
        return None;
    }

    let mut relaxed = parsed.clone();
    relaxed
        .filters
        .retain(|f| !matches!(f, FilterToken::Year(_)));
    for year in years {
        let token = year.to_string();
        relaxed.keywords.push(token.clone());
        relaxed.semantic_text = format!("{} {}", relaxed.semantic_text, token)
            .trim()
            .to_string();
    }
    Some(relaxed)
}

pub fn parse_query(text: &str) -> ParsedQuery {
    let mut filters = Vec::new();
    let mut keywords = Vec::new();
    let mut semantic_words = Vec::new();

    for word in tokenize_query(text) {
        // Try to parse year (4 digits), optionally written as `2023年`.
        if let Some(year) = year_with_suffix(&word).or_else(|| {
            word.parse::<i64>()
                .ok()
                .filter(|y| (1970..=2100).contains(y))
        }) {
            filters.push(FilterToken::Year(year));
            continue;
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
        // FTS/LIKE only takes 2+ character tokens (a single character matches
        // almost everything). Keep single characters for the semantic encoder,
        // where "脸" still maps to a useful embedding.
        if word.chars().count() >= 2 {
            keywords.push(word.to_string());
        }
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

#[cfg(test)]
mod query_tests {
    use super::*;

    fn keywords(query: &str) -> Vec<String> {
        parse_query(query).keywords
    }

    fn years(query: &str) -> Vec<i64> {
        parse_query(query)
            .filters
            .iter()
            .filter_map(|f| match f {
                FilterToken::Year(y) => Some(*y),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn fullwidth_text_is_folded_before_tokenizing() {
        // Full-width digits are still a year filter; full-width comma separates.
        assert_eq!(years("２０２３年 海边，日落"), vec![2023]);
        assert_eq!(keywords("２０２３年 海边，日落"), vec!["海边", "日落"]);
    }

    #[test]
    fn chinese_punctuation_separates_keywords() {
        assert_eq!(keywords("海边、沙滩；日落"), vec!["海边", "沙滩", "日落"]);
        assert_eq!(keywords("「海边」"), vec!["海边"]);
    }

    #[test]
    fn whitespace_runs_and_newlines_collapse() {
        assert_eq!(keywords("海边   日落\n沙滩"), vec!["海边", "日落", "沙滩"]);
    }

    #[test]
    fn punctuation_only_query_yields_nothing() {
        assert!(keywords("，。！？ —— …").is_empty());
        assert!(parse_query("   ").semantic_text.is_empty());
    }

    #[test]
    fn media_type_filter_is_case_insensitive() {
        let parsed = parse_query("VIDEO 海边");
        assert!(parsed
            .filters
            .iter()
            .any(|f| matches!(f, FilterToken::MediaType(t) if t == "video")));
        assert_eq!(parsed.keywords, vec!["海边"]);
    }

    #[test]
    fn single_cjk_char_is_semantic_only() {
        // One character matches almost everything in FTS/LIKE, so it is kept
        // only for the semantic encoder.
        let parsed = parse_query("脸");
        assert!(parsed.keywords.is_empty());
        assert_eq!(parsed.semantic_text, "脸");
    }

    #[test]
    fn year_suffix_only_applies_to_numeric_prefix() {
        assert!(years("日落").is_empty());
        assert!(years("生日").is_empty());
        assert_eq!(years("1999年"), vec![1999]);
    }

    #[test]
    fn bare_year_is_also_available_as_keyword_when_relaxed() {
        let parsed = parse_query("2026");
        assert_eq!(years("2026"), vec![2026]);

        let relaxed = relax_year_filters(&parsed).expect("year filter should relax");
        assert!(relaxed.filters.is_empty());
        assert_eq!(relaxed.keywords, vec!["2026"]);
        assert_eq!(relaxed.semantic_text, "2026");
    }

    #[test]
    fn relax_keeps_other_filters_and_keywords() {
        let parsed = parse_query("video 2026 海边");
        let relaxed = relax_year_filters(&parsed).expect("year filter should relax");
        assert!(relaxed
            .filters
            .iter()
            .any(|f| matches!(f, FilterToken::MediaType(t) if t == "video")));
        assert!(relaxed.keywords.contains(&"2026".to_string()));
        assert!(relaxed.keywords.contains(&"海边".to_string()));
    }

    #[test]
    fn relax_is_none_without_year_filter() {
        assert!(relax_year_filters(&parse_query("海边 日落")).is_none());
    }
}
