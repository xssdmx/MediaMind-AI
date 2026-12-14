//! Data models for MediaMind AI
//!
//! These structs map to database tables and are used throughout the application.

use serde::{Deserialize, Serialize};

/// Media source - represents a directory or volume
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSource {
    pub id: String,
    pub root_path: String,
    pub volume_id: Option<String>,
    pub display_name: Option<String>,
    pub source_type: String,
    pub status: String,
    pub created_at: i64,
    pub last_scan_at: Option<i64>,
    /// When false the source is hidden from browse, search, and timeline.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl MediaSource {
    pub fn new(id: &str, root_path: &str) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            id: id.to_string(),
            root_path: root_path.to_string(),
            volume_id: None,
            display_name: None,
            source_type: "local".to_string(),
            status: "online".to_string(),
            created_at: now,
            last_scan_at: None,
            enabled: true,
        }
    }
}

/// Media type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaType {
    Photo,
    Video,
    Audio,
}

impl std::fmt::Display for MediaType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MediaType::Photo => write!(f, "photo"),
            MediaType::Video => write!(f, "video"),
            MediaType::Audio => write!(f, "audio"),
        }
    }
}

impl MediaType {
    pub fn from_extension(ext: &str) -> Option<Self> {
        let ext = ext.to_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tiff" | "tif" | "gif" | "heic" | "heif"
            | "avif" => Some(MediaType::Photo),
            "mp4" | "mov" | "avi" | "mkv" | "wmv" | "flv" | "webm" | "m4v" | "3gp" | "ts"
            | "mts" | "m2ts" | "vob" | "ogv" => Some(MediaType::Video),
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => Some(MediaType::Audio),
            _ => None,
        }
    }
}

/// Media asset - an individual file in the library
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Option<i64>,
    pub source_id: String,
    pub relative_path: String,
    pub filename: String,
    pub extension: Option<String>,
    pub media_type: String,
    pub file_size: Option<i64>,
    pub modified_at: Option<i64>,
    pub captured_at: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub file_hash: Option<String>,
    pub perceptual_hash: Option<String>,
    pub thumbnail_path: Option<String>,
    pub status: String,
    pub ai_indexed: bool,
}

impl MediaAsset {
    pub fn new(
        source_id: &str,
        relative_path: &str,
        filename: &str,
        media_type: MediaType,
    ) -> Self {
        let ext = std::path::Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase());

        Self {
            id: None,
            source_id: source_id.to_string(),
            relative_path: relative_path.to_string(),
            filename: filename.to_string(),
            extension: ext,
            media_type: media_type.to_string(),
            file_size: None,
            modified_at: None,
            captured_at: None,
            width: None,
            height: None,
            duration_ms: None,
            file_hash: None,
            perceptual_hash: None,
            thumbnail_path: None,
            status: "active".to_string(),
            ai_indexed: false,
        }
    }

    pub fn full_path(&self, source_root: &str) -> String {
        crate::fs::join_path(source_root, &self.relative_path)
    }
}

/// Media frame - a key frame extracted from video
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFrame {
    pub id: Option<i64>,
    pub asset_id: i64,
    pub timestamp_ms: i64,
    pub thumbnail_path: Option<String>,
}

/// One detected face. Coordinates are normalized (0..1) to the asset's
/// intrinsic frame; `frame_timestamp_ms` is only populated by read queries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFace {
    pub id: Option<i64>,
    pub asset_id: i64,
    pub frame_id: Option<i64>,
    #[serde(default)]
    pub frame_timestamp_ms: Option<i64>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub det_score: f32,
    pub person_id: Option<i64>,
    pub ignored: bool,
    pub model_id: String,
    pub created_at: i64,
}

/// A cluster of faces believed to be the same person.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub cover_face_id: Option<i64>,
    pub face_count: i64,
    /// Manual position in the People grid; 0 means "not sorted yet", which
    /// falls back to the face-count order.
    #[serde(default)]
    pub sort_order: i64,
    pub created_at: i64,
}

/// Rules that decide which assets belong to a smart collection.
///
/// Every field is optional: an empty rule set matches the whole library. All
/// conditions are combined with AND, so "images tagged beach from 2020-2026"
/// is simply three populated fields.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmartCollectionRules {
    /// Media types to include, e.g. `image` / `video`.
    #[serde(default)]
    pub media_types: Vec<String>,
    /// User tags; matching is case-insensitive.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Inclusive capture-date range, in Unix seconds.
    #[serde(default)]
    pub date_from: Option<i64>,
    #[serde(default)]
    pub date_to: Option<i64>,
    /// Relative folder prefix inside a source.
    #[serde(default)]
    pub folder: Option<String>,
    /// Assets must contain at least one face of any of these people.
    #[serde(default)]
    pub person_ids: Vec<i64>,
    /// Require every tag instead of any of them.
    #[serde(default)]
    pub tag_match_all: bool,
    /// Only assets with a transcript.
    #[serde(default)]
    pub has_subtitles: bool,
}

/// A rule-driven collection. `auto_update` collections are evaluated live;
/// the others keep a snapshot in `smart_collection_item`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartCollection {
    pub id: String,
    pub name: String,
    pub rules: SmartCollectionRules,
    pub auto_update: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// One tag attached to an asset, annotated with whether the user added it by
/// hand (`manual`) or the CLIP zero-shot tagger generated it (`ai`). Both
/// sources live in the same `tag` / `asset_tag` tables so search and smart
/// collections can use them without any special handling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetTag {
    pub name: String,
    pub source: String,
}

impl AssetTag {
    pub fn is_auto(&self) -> bool {
        self.source == "ai"
    }
}

/// Media embedding - AI-generated vector for semantic search
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaEmbedding {
    pub id: Option<i64>,
    pub asset_id: i64,
    pub frame_id: Option<i64>,
    pub model_id: String,
    pub vector: Vec<f32>,
}

/// One subtitle/transcript cue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaTranscript {
    pub id: Option<i64>,
    pub asset_id: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub content: String,
}

/// Movie-level metadata shown in the asset detail panel.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MovieMeta {
    pub asset_id: i64,
    pub title: Option<String>,
    pub year: Option<i64>,
    pub actors: Vec<String>,
    pub director: Option<String>,
    pub plot: Option<String>,
    pub source: Option<String>,
}

/// Search result with score
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub asset_id: i64,
    /// Final ranking score shown to the UI.
    pub score: f64,
    /// Component scores behind `score`, exposed for debugging and for the
    /// "why did this match" view.
    pub semantic_score: f64,
    pub text_score: f64,
    pub metadata_score: f64,
    pub asset: Option<MediaAsset>,
    pub frame_timestamp_ms: Option<i64>,
    pub match_type: MatchType,
}

/// A recorded search, listed in the search box so a query can be re-run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHistoryEntry {
    pub id: i64,
    pub query: String,
    /// JSON blob of the filters that were active (media type, source, range).
    pub filters: Option<String>,
    pub result_count: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchType {
    Semantic,
    Metadata,
    Text,
    Hybrid,
}

/// Task type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    Thumbnail,
    Embedding,
    FrameExtraction,
    FaceDetect,
    FaceCluster,
}

impl TaskType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskType::Thumbnail => "thumbnail",
            TaskType::Embedding => "embedding",
            TaskType::FrameExtraction => "frame_extraction",
            TaskType::FaceDetect => "face_detect",
            TaskType::FaceCluster => "face_cluster",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "thumbnail" => Some(TaskType::Thumbnail),
            "embedding" => Some(TaskType::Embedding),
            "frame_extraction" => Some(TaskType::FrameExtraction),
            "face_detect" => Some(TaskType::FaceDetect),
            "face_cluster" => Some(TaskType::FaceCluster),
            _ => None,
        }
    }
}

/// Background task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaTask {
    pub id: Option<i64>,
    pub asset_id: Option<i64>,
    pub source_id: Option<String>,
    pub task_type: String,
    pub status: String,
    pub retry_count: i64,
    pub max_retries: i64,
    pub error_message: Option<String>,
    pub progress: f64,
    pub payload: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Collection - user-defined group of assets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: i64,
}

/// Scan progress information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub source_id: String,
    pub total_files: i64,
    pub processed: i64,
    pub new_files: i64,
    pub updated_files: i64,
    pub skipped_files: i64,
    pub failed_files: i64,
    pub current_file: Option<String>,
    pub phase: String,
    pub percentage: f64,
}

/// Index progress information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexProgress {
    pub total_assets: i64,
    pub indexed_assets: i64,
    pub pending_assets: i64,
    pub current_task: Option<String>,
    pub current_file: Option<String>,
    pub percentage: f64,
    pub is_running: bool,
}

/// Media source with additional stats
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSourceInfo {
    pub source: MediaSource,
    pub asset_count: i64,
    pub photo_count: i64,
    pub video_count: i64,
    pub total_size: i64,
    pub indexed_count: i64,
}

/// AI model registry entry
///
/// Tracks the embedding model that produced vectors so that a future model
/// upgrade can identify which assets need re-embedding instead of mixing
/// incompatible vectors in search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiModel {
    pub id: String,
    pub model_name: String,
    pub model_version: String,
    pub embedding_dim: i64,
    pub preprocessing_version: String,
    pub model_path: Option<String>,
    pub checksum: Option<String>,
    /// not_installed | downloading | ready | error
    pub status: String,
    pub created_at: i64,
}
