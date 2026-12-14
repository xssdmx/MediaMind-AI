// MediaMind AI Type Definitions

export interface MediaSource {
  id: string;
  root_path: string;
  volume_id: string | null;
  display_name: string | null;
  source_type: string;
  status: string;
  created_at: number;
  last_scan_at: number | null;
  enabled: boolean;
}

export interface MediaSourceInfo {
  source: MediaSource;
  asset_count: number;
  photo_count: number;
  video_count: number;
  total_size: number;
  indexed_count: number;
}

export interface MediaAsset {
  id: number | null;
  source_id: string;
  relative_path: string;
  filename: string;
  extension: string | null;
  media_type: string;
  file_size: number | null;
  modified_at: number | null;
  captured_at: number | null;
  width: number | null;
  height: number | null;
  duration_ms: number | null;
  file_hash: string | null;
  perceptual_hash: string | null;
  thumbnail_path: string | null;
  status: string;
  ai_indexed: boolean;
}

export interface FaceStats {
  total_faces: number;
  assets_with_faces: number;
  person_count: number;
  pending: number;
  queued: number;
  clustering: boolean;
  failed: number;
  enabled: boolean;
  model_available: boolean;
}

export interface PersonSummary {
  id: number;
  name: string | null;
  face_count: number;
  cover_face_id: number | null;
  cover_path: string | null;
}

export interface PersonDetail extends PersonSummary {
  asset_count: number;
}

export interface MediaFace {
  id: number | null;
  asset_id: number;
  frame_id: number | null;
  frame_timestamp_ms: number | null;
  x: number;
  y: number;
  w: number;
  h: number;
  det_score: number;
  person_id: number | null;
  ignored: boolean;
  model_id: string;
  created_at: number;
}

export interface FaceAnalysisSettings {
  enabled: boolean;
  eps: number;
  min_samples: number;
}

/** One tag on an asset. `source` is `'ai'` (zero-shot CLIP) or `'manual'`. */
export interface AssetTag {
  name: string;
  source: 'ai' | 'manual';
}

/** One candidate vocabulary entry for zero-shot tagging. */
export interface AutoTagCandidate {
  label: string;
  prompt: string;
}

/** User-tunable settings for AI auto-tagging. */
export interface AutoTagSettings {
  enabled: boolean;
  candidates: AutoTagCandidate[];
  min_score: number;
  max_tags: number;
}

export type PerformanceMode = 'eco' | 'balanced' | 'turbo';

export interface PerformanceInfo {
  mode: PerformanceMode;
  cores: number;
  workers: number;
  eco_workers: number;
  balanced_workers: number;
  turbo_workers: number;
}

export interface SearchQuery {
  text: string;
  media_type?: string;
  source_id?: string;
  start_date?: number;
  end_date?: number;
  limit?: number;
  min_score?: number;
  /** Record this query in the search history (explicit submissions only). */
  record_history?: boolean;
}

export type MatchType = 'semantic' | 'metadata' | 'text' | 'hybrid';

export interface SearchResult {
  asset_id: number;
  score: number;
  /** Component scores behind `score` (joint semantic / keyword / metadata ranking). */
  semantic_score?: number;
  text_score?: number;
  metadata_score?: number;
  asset: MediaAsset | null;
  frame_timestamp_ms: number | null;
  match_type: MatchType;
}

/** A condition the parser recognised, e.g. 「去年」 or `in:旅行`. */
export interface AppliedSearchFilter {
  kind: 'date' | 'type' | 'folder' | 'subtitle' | string;
  /** Display value: "2024", "photo", "旅行", … */
  label: string;
  /** Raw snippet from the query, removed when the chip is dismissed. */
  token: string;
}

export interface SearchResponse {
  results: SearchResult[];
  total: number;
  query: string;
  used_semantic: boolean;
  applied_filters: AppliedSearchFilter[];
  parsed_text: string;
}

export interface SearchHistoryEntry {
  id: number;
  query: string;
  filters: string | null;
  result_count: number;
  created_at: number;
}

export interface Collection {
  id: string;
  name: string;
  description: string | null;
  created_at: number;
}

export interface CollectionWithCount {
  collection: Collection;
  item_count: number;
}

/** Rules that decide which assets a smart collection contains. */
export interface SmartCollectionRules {
  media_types: string[];
  tags: string[];
  /** Inclusive capture-date range, in Unix seconds. */
  date_from: number | null;
  date_to: number | null;
  folder: string | null;
  person_ids: number[];
  /** Require every tag instead of any of them. */
  tag_match_all: boolean;
  has_subtitles: boolean;
}

export interface SmartCollection {
  id: string;
  name: string;
  rules: SmartCollectionRules;
  auto_update: boolean;
  created_at: number;
  updated_at: number;
}

export interface SmartCollectionWithCount {
  collection: SmartCollection;
  item_count: number;
}

export interface SmartCollectionAssets {
  assets: MediaAsset[];
  total: number;
}

export interface TimelineGroup {
  date: string;
  asset_ids: number[];
  count: number;
}

export interface IndexProgress {
  total_assets: number;
  indexed_assets: number;
  pending_assets: number;
  current_task: string | null;
  current_file: string | null;
  percentage: number;
  is_running: boolean;
}

export interface TaskStageStat {
  task_type: string;
  pending: number;
  running: number;
  completed: number;
  failed: number;
  total: number;
}

export interface CurrentTask {
  task_type: string;
  asset_id: number | null;
  filename: string | null;
  progress: number;
  updated_at: number;
}

export interface TaskCenter {
  is_running: boolean;
  paused_types: string[];
  stages: TaskStageStat[];
  current: CurrentTask | null;
  failed_total: number;
}

export interface TaskRow {
  id: number;
  asset_id: number | null;
  task_type: string;
  status: string;
  progress: number;
  error_message: string | null;
  retry_count: number;
  updated_at: number;
}

export interface FailedTask {
  id: number;
  asset_id: number | null;
  filename: string | null;
  task_type: string;
  error_message: string | null;
  retry_count: number;
  updated_at: number;
}

/** One line in the in-app terminal (mirrors the backend `app-log` event). */
export interface LogEntry {
  seq: number;
  ts: string;
  level: string;
  target: string;
  message: string;
}

export interface AssetTaskState {
  task_type: string;
  status: string;
  progress: number;
  error_message: string | null;
  updated_at: number;
}

export interface AssetIndexStatus {
  asset_id: number;
  ai_indexed: boolean;
  embedding_count: number;
  embedding_dim: number;
  frame_count: number;
  transcript_count: number;
  tasks: AssetTaskState[];
}

export interface StoragePaths {
  data_dir: string;
  db_path: string;
  db_size_bytes: number;
  thumbnails_dir: string;
  thumbnails_size_bytes: number;
  models_dir: string;
  models_size_bytes: number;
  config_path: string;
}

export interface CleanupReport {
  orphan_frames_deleted: number;
  orphan_embeddings_deleted: number;
  orphan_transcripts_deleted: number;
  orphan_movie_meta_deleted: number;
  orphan_thumb_files_deleted: number;
  completed_tasks_deleted: number;
}

export interface ScanProgress {
  source_id: string;
  total_files: number;
  processed: number;
  new_files: number;
  updated_files: number;
  skipped_files: number;
  failed_files: number;
  current_file: string | null;
  phase: string;
  percentage: number;
}

export interface DbStats {
  asset_count: number;
  photo_count: number;
  video_count: number;
  source_count: number;
  indexed_count: number;
}

export interface ExportResult {
  exported: number;
  failed: number;
  errors: string[];
}

export interface ModelFileStatus {
  model_id: string;
  name: string;
  filename: string;
  installed: boolean;
  size_bytes: number;
  path: string;
}

export interface CatalogFile {
  name: string;
  filename: string;
  url: string;
  sha256: string;
  size: number;
  installed: boolean;
  size_bytes: number;
  partial_bytes: number;
}

export interface CatalogModel {
  id: string;
  version: string;
  display_name: string;
  description: string;
  license: string;
  license_url: string;
  source_url: string;
  model_card_url: string;
  files: CatalogFile[];
  total_size: number;
  installed: boolean;
  has_urls: boolean;
}

export interface ModelCatalog {
  manifest_path: string;
  models: CatalogModel[];
}

export interface ModelDownloadEvent {
  model_id: string;
  filename: string;
  downloaded: number;
  total: number;
  percent: number;
  status: 'downloading' | 'verifying' | 'retrying' | 'error' | 'done' | string;
  error: string | null;
}

export interface ModelInfo {
  model_dir: string;
  ai_enabled: boolean;
  runtime_state: 'disabled' | 'not_installed' | 'ready' | 'error';
  runtime_error: string | null;
  missing_models: string[];
  models_available: boolean;
  models: ModelFileStatus[];
  tokenizer_installed: boolean;
}

export interface DirEntry {
  name: string;
  full_path: string;
  is_dir: boolean;
  size: number;
  modified: number | null;
}

export type VideoIndexMode = 'fast' | 'scene';

export interface VideoIndexSettings {
  mode: VideoIndexMode;
  max_frames: number;
  min_interval_ms: number;
  frame_width: number;
  dedup_threshold: number;
  scene_threshold: number;
  keep_frames: boolean;
  low_priority: boolean;
}

export interface MovieMeta {
  asset_id: number;
  title: string | null;
  year: number | null;
  actors: string[];
  director: string | null;
  plot: string | null;
  source: string | null;
}
