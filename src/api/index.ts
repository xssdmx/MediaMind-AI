// API Layer for Tauri IPC Commands
import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import {
  MediaSourceInfo,
  MediaAsset,
  SearchResponse,
  SearchQuery,
  Collection,
  CollectionWithCount,
  SmartCollectionRules,
  SmartCollectionWithCount,
  SmartCollectionAssets,
  TimelineGroup,
  IndexProgress,
  TaskCenter,
  TaskRow,
  FailedTask,
  LogEntry,
  DbStats,
  ModelInfo,
  ModelCatalog,
  DirEntry,
  ExportResult,
  VideoIndexSettings,
  MovieMeta,
  AssetIndexStatus,
  StoragePaths,
  CleanupReport,
  FaceStats,
  PersonSummary,
  PersonDetail,
  MediaFace,
  FaceAnalysisSettings,
  AssetTag,
  AutoTagSettings,
  PerformanceInfo,
  PerformanceMode,
  SearchHistoryEntry,
} from '../types';

/**
 * Convert a native filesystem path into a URL the Tauri webview can load.
 *
 * `file://` URLs are blocked by Tauri v2's webview security model. The asset
 * protocol (enabled in tauri.conf.json) serves local files through
 * `asset://localhost` / `http://asset.localhost`, and convertFileSrc handles
 * Windows backslashes and drive letters correctly.
 */
export function fileUrl(path: string | null | undefined): string {
  if (!path) return '';
  return convertFileSrc(path);
}

export type ThumbTier = 'small' | 'medium' | 'large';

const TIER_PX: Record<ThumbTier, number> = {
  small: 160,
  medium: 480,
  large: 1280,
};

/**
 * Derive a thumbnail URL for a given tier from the asset's stored (medium)
 * thumbnail path. Thumbnails are cached as `{assetId}_{px}.{ext}` in a shared
 * directory, so the other tiers are the same path with the pixel suffix swapped
 * — no extra IPC round-trip per card.
 *
 * Falls back to the stored path if it does not match the naming scheme (e.g.
 * a legacy single-tier cache).
 */
export function thumbUrl(
  asset: MediaAsset | null | undefined,
  tier: ThumbTier,
): string {
  if (!asset?.thumbnail_path) return '';
  const m = /^(.*)_(160|320|480|640|1280)\.(webp|jpe?g)$/i.exec(asset.thumbnail_path);
  if (!m) return fileUrl(asset.thumbnail_path);
  const px = TIER_PX[tier];
  return fileUrl(`${m[1]}_${px}.${m[3]}`);
}

// Source Management
export async function addSource(path: string, displayName?: string) {
  return invoke<{ success: boolean; source_id: string | null; message: string }>(
    'add_source',
    { path, displayName },
  );
}

export async function listSources(): Promise<MediaSourceInfo[]> {
  return invoke('list_sources');
}

export async function removeSource(sourceId: string) {
  return invoke('remove_source', { sourceId });
}

export async function scanSource(sourceId: string) {
  return invoke('scan_source', { sourceId });
}

export async function toggleSourceEnabled(sourceId: string, enabled: boolean) {
  return invoke('toggle_source_enabled', { sourceId, enabled });
}

export async function checkPath(path: string): Promise<boolean> {
  return invoke('check_path', { path });
}

export async function listDirectory(path: string): Promise<DirEntry[]> {
  return invoke('list_directory', { path });
}

export async function pickDirectory(): Promise<string | null> {
  return open({ directory: true, multiple: false }) as Promise<string | null>;
}

// Asset Management
export type AssetSortBy = 'captured' | 'modified' | 'imported' | 'name' | 'size' | 'folder';

export async function getAssets(params: {
  sourceId?: string;
  mediaType?: string;
  folder?: string;
  hasFace?: boolean;
  sortBy?: AssetSortBy;
  sortOrder?: 'asc' | 'desc';
  limit?: number;
  offset?: number;
}): Promise<MediaAsset[]> {
  return invoke('get_assets', {
    sourceId: params.sourceId ?? null,
    mediaType: params.mediaType ?? null,
    folder: params.folder ?? null,
    hasFace: params.hasFace ?? null,
    sortBy: params.sortBy ?? 'captured',
    sortOrder: params.sortOrder ?? 'desc',
    limit: params.limit ?? 100,
    offset: params.offset ?? 0,
  });
}

export async function getAsset(assetId: number): Promise<MediaAsset | null> {
  return invoke('get_asset', { assetId });
}

export async function getAssetPath(assetId: number): Promise<string> {
  return invoke('get_asset_path', { assetId });
}

export interface FolderInfo {
  path: string;
  count: number;
}

export async function getAssetFolders(sourceId?: string): Promise<FolderInfo[]> {
  return invoke('get_asset_folders', { sourceId: sourceId ?? null });
}

export async function getAssetCount(
  sourceId?: string,
  mediaType?: string,
  folder?: string,
  hasFace?: boolean,
): Promise<number> {
  return invoke('get_asset_count', {
    sourceId: sourceId ?? null,
    mediaType: mediaType ?? null,
    folder: folder ?? null,
    hasFace: hasFace ?? null,
  });
}

export async function getDuplicates(): Promise<MediaAsset[][]> {
  return invoke('get_duplicates');
}

export async function toggleFavorite(assetId: number): Promise<boolean> {
  return invoke('toggle_favorite', { assetId });
}

export async function isFavorite(assetId: number): Promise<boolean> {
  return invoke('is_favorite', { assetId });
}

export async function getFavorites(): Promise<number[]> {
  return invoke('get_favorites');
}

/** Batch add or remove favorites for multi-select. */
export async function setFavorites(assetIds: number[], favorite: boolean): Promise<void> {
  return invoke('set_favorites', { assetIds, favorite });
}

/** Timeline groups, paginated by date. `limit`/`offset` are in days. */
export async function getTimeline(
  sourceId?: string,
  limit?: number,
  offset?: number,
): Promise<TimelineGroup[]> {
  return invoke('get_timeline', {
    sourceId: sourceId ?? null,
    limit: limit ?? 10,
    offset: offset ?? 0,
  });
}

export async function getAssetsByIds(ids: number[]): Promise<MediaAsset[]> {
  return invoke('get_assets_by_ids', { ids });
}

// Search
export async function search(params: SearchQuery): Promise<SearchResponse> {
  return invoke('search', {
    text: params.text,
    mediaType: params.media_type ?? null,
    sourceId: params.source_id ?? null,
    startDate: params.start_date ?? null,
    endDate: params.end_date ?? null,
    limit: params.limit ?? 50,
    minScore: params.min_score ?? null,
    recordHistory: params.record_history ?? false,
  });
}

export async function suggest(prefix: string, limit?: number): Promise<string[]> {
  return invoke('suggest', { prefix, limit: limit ?? 10 });
}

export async function findSimilar(assetId: number, limit?: number): Promise<any[]> {
  return invoke('find_similar', { assetId, limit: limit ?? 20 });
}

// Search history
export async function listSearchHistory(limit?: number): Promise<SearchHistoryEntry[]> {
  return invoke('list_search_history', { limit: limit ?? 10 });
}

export async function clearSearchHistory(): Promise<void> {
  return invoke('clear_search_history');
}

export async function deleteSearchHistory(id: number): Promise<boolean> {
  return invoke('delete_search_history', { id });
}

// Indexing Tasks
export async function startIndexing(): Promise<number> {
  return invoke('start_indexing');
}

export async function queueIndexingRange(params: {
  sourceId?: string | null;
  assetIds?: number[] | null;
  onlyTypes?: string[] | null;
  force?: boolean | null;
  startEngine?: boolean | null;
}): Promise<number> {
  return invoke('queue_indexing_range', {
    sourceId: params.sourceId ?? null,
    assetIds: params.assetIds ?? null,
    onlyTypes: params.onlyTypes ?? null,
    force: params.force ?? null,
    startEngine: params.startEngine ?? null,
  });
}

export async function queueSingleAsset(
  assetId: number,
  force?: boolean,
): Promise<number> {
  return invoke('queue_single_asset', { assetId, force: force ?? null });
}

export async function retryFailedTasks(): Promise<number> {
  return invoke('retry_failed_tasks');
}

export async function listRecentTasks(limit?: number): Promise<TaskRow[]> {
  return invoke('list_recent_tasks', { limit: limit ?? null });
}

/** Failed tasks with the file name and the persisted reason. */
export async function listFailedTasks(limit?: number): Promise<FailedTask[]> {
  return invoke('list_failed_tasks', { limit: limit ?? null });
}

/** Dismiss a single failed task (remove it from the failure list). */
export async function dismissFailedTask(taskId: number): Promise<boolean> {
  return invoke('dismiss_failed_task', { taskId });
}

/** Retry a single failed task. */
export async function retryFailedTask(taskId: number): Promise<boolean> {
  return invoke('retry_failed_task', { taskId });
}

/** Buffered backend log lines (oldest first) for the Task Center terminal. */
export async function getLogs(limit?: number, level?: string): Promise<LogEntry[]> {
  return invoke('get_logs', { limit: limit ?? null, level: level ?? null });
}

export async function clearLogs(): Promise<void> {
  return invoke('clear_logs');
}

export async function stopIndexing() {
  return invoke('stop_indexing');
}

export async function cancelIndexing(): Promise<number> {
  return invoke('cancel_indexing');
}

export async function getTaskCenter(): Promise<TaskCenter> {
  return invoke('get_task_center');
}

export async function setTaskTypePaused(taskType: string, paused: boolean) {
  return invoke('set_task_type_paused', { taskType, paused });
}

export async function getIndexProgress(): Promise<IndexProgress> {
  return invoke('get_index_progress');
}

export async function isIndexing(): Promise<boolean> {
  return invoke('is_indexing');
}

// Storage / privacy
export async function getStoragePaths(): Promise<StoragePaths> {
  return invoke('get_storage_paths');
}

export async function cleanupOrphans(): Promise<CleanupReport> {
  return invoke('cleanup_orphans');
}

// Per-asset indexing status + editable tags
export async function getAssetIndexStatus(assetId: number): Promise<AssetIndexStatus> {
  return invoke('get_asset_index_status', { assetId });
}

export async function getAssetTags(assetId: number): Promise<AssetTag[]> {
  return invoke('get_asset_tags', { assetId });
}

export async function setAssetTags(assetId: number, tags: string[]): Promise<AssetTag[]> {
  return invoke('set_asset_tags', { assetId, tags });
}

export async function removeAssetTag(assetId: number, name: string): Promise<AssetTag[]> {
  return invoke('remove_asset_tag', { assetId, name });
}

export async function getAutoTagSettings(): Promise<AutoTagSettings> {
  return invoke('get_auto_tag_settings');
}

export async function saveAutoTagSettings(settings: AutoTagSettings): Promise<AutoTagSettings> {
  return invoke('save_auto_tag_settings', { settings });
}

export async function startAutoTagging(
  force = false,
): Promise<{ queued: number; available: number }> {
  return invoke('start_auto_tagging', { force });
}

export async function regenerateAutoTags(assetId: number): Promise<number> {
  return invoke('regenerate_auto_tags', { assetId });
}

// Collections
export async function createCollection(name: string, description?: string): Promise<Collection> {
  return invoke('create_collection', { name, description: description ?? null });
}

export async function listCollections(): Promise<CollectionWithCount[]> {
  return invoke('list_collections');
}

export async function deleteCollection(collectionId: string) {
  return invoke('delete_collection', { collectionId });
}

export async function renameCollection(collectionId: string, name: string) {
  return invoke('rename_collection', { collectionId, name });
}

export async function getCollection(collectionId: string): Promise<Collection | null> {
  return invoke('get_collection', { collectionId });
}

export async function addToCollection(collectionId: string, assetId: number) {
  return invoke('add_to_collection', { collectionId, assetId });
}

export async function addAssetsToCollection(
  collectionId: string,
  assetIds: number[],
): Promise<number> {
  return invoke('add_assets_to_collection', { collectionId, assetIds });
}

export async function removeFromCollection(collectionId: string, assetId: number) {
  return invoke('remove_from_collection', { collectionId, assetId });
}

export async function getCollectionItems(collectionId: string): Promise<number[]> {
  return invoke('get_collection_items', { collectionId });
}

// Smart collections
export async function listSmartCollections(): Promise<SmartCollectionWithCount[]> {
  return invoke('list_smart_collections');
}

export async function getSmartCollection(
  smartCollectionId: string,
): Promise<SmartCollectionWithCount | null> {
  return invoke('get_smart_collection', { smartCollectionId });
}

export async function createSmartCollection(
  name: string,
  rules: SmartCollectionRules,
  autoUpdate: boolean,
): Promise<SmartCollectionWithCount> {
  return invoke('create_smart_collection', { name, rules, autoUpdate });
}

export async function updateSmartCollection(
  smartCollectionId: string,
  name: string,
  rules: SmartCollectionRules,
  autoUpdate: boolean,
): Promise<SmartCollectionWithCount> {
  return invoke('update_smart_collection', { smartCollectionId, name, rules, autoUpdate });
}

export async function deleteSmartCollection(smartCollectionId: string): Promise<void> {
  return invoke('delete_smart_collection', { smartCollectionId });
}

export async function listSmartCollectionAssets(
  smartCollectionId: string,
  limit = 200,
  offset = 0,
): Promise<SmartCollectionAssets> {
  return invoke('list_smart_collection_assets', { smartCollectionId, limit, offset });
}

export async function refreshSmartCollection(
  smartCollectionId: string,
): Promise<SmartCollectionWithCount> {
  return invoke('refresh_smart_collection', { smartCollectionId });
}

export async function previewSmartCollection(rules: SmartCollectionRules): Promise<number> {
  return invoke('preview_smart_collection', { rules });
}

export async function exportAssets(assetIds: number[], targetDir: string): Promise<ExportResult> {
  return invoke('export_assets', { assetIds, targetDir });
}

// System
export async function getStats(): Promise<DbStats> {
  return invoke('get_stats');
}

export async function getAppDataDir(): Promise<string> {
  return invoke('get_app_data_dir');
}

export async function checkFfmpeg(): Promise<boolean> {
  return invoke('check_ffmpeg');
}

export async function installFfmpeg(): Promise<{
  ffmpeg: string;
  ffprobe: string | null;
}> {
  return invoke('install_ffmpeg');
}

export async function checkFfprobe(): Promise<boolean> {
  return invoke('check_ffprobe');
}

export async function getModelInfo(): Promise<ModelInfo> {
  return invoke('get_model_info');
}

export async function importModelFile(modelId: string, sourcePath: string): Promise<string> {
  return invoke('import_model_file', { modelId, sourcePath });
}

export async function importTokenizerFile(sourcePath: string): Promise<string> {
  return invoke('import_tokenizer_file', { sourcePath });
}

// ---- Model distribution ----
export async function getModelCatalog(): Promise<ModelCatalog> {
  return invoke('get_model_catalog');
}

export async function downloadModel(modelId: string): Promise<void> {
  return invoke('download_model', { modelId });
}

export async function removeModel(modelId: string): Promise<void> {
  return invoke('remove_model', { modelId });
}

export async function verifyModel(
  modelId: string,
): Promise<{ filename: string; ok: boolean; expected_sha256: string }[]> {
  return invoke('verify_model', { modelId });
}

export async function reloadManifest(manifestUrl?: string): Promise<ModelCatalog> {
  return invoke('reload_manifest', { manifestUrl: manifestUrl || null });
}

// ---- Video indexing ----
export async function getVideoSettings(): Promise<VideoIndexSettings> {
  return invoke('get_video_settings');
}

export async function setVideoSettings(
  settings: VideoIndexSettings,
): Promise<VideoIndexSettings> {
  return invoke('set_video_settings', { settings });
}

export async function getMovieMeta(assetId: number): Promise<MovieMeta | null> {
  return invoke('get_movie_meta', { assetId });
}

export async function reindexVideo(assetId: number): Promise<number> {
  return invoke('reindex_video', { assetId });
}

// ---- Face analysis / people ----
export async function startFaceAnalysis(force = false): Promise<{ queued: number }> {
  return invoke('start_face_analysis', { force });
}

export async function getFaceStats(): Promise<FaceStats> {
  return invoke('get_face_stats');
}

export async function getFaceSettings(): Promise<FaceAnalysisSettings> {
  return invoke('get_face_settings');
}

export async function saveFaceSettings(
  settings: FaceAnalysisSettings,
): Promise<FaceAnalysisSettings> {
  return invoke('save_face_settings', {
    enabled: settings.enabled,
    eps: settings.eps,
    minSamples: settings.min_samples,
  });
}

export async function getPerformanceSettings(): Promise<PerformanceInfo> {
  return invoke('get_performance_settings');
}

export async function setPerformanceMode(mode: PerformanceMode): Promise<PerformanceInfo> {
  return invoke('set_performance_mode', { mode });
}

export async function listPeople(
  limit = 40,
  offset = 0,
): Promise<PersonSummary[]> {
  return invoke('list_people', { limit, offset });
}

export async function getPerson(personId: number): Promise<PersonDetail | null> {
  return invoke('get_person', { personId });
}

export async function getPersonAssets(
  personId: number,
  limit = 100,
  offset = 0,
): Promise<MediaAsset[]> {
  return invoke('get_person_assets', { personId, limit, offset });
}

export async function mergePeople(sourceId: number, targetId: number): Promise<void> {
  return invoke('merge_people', { sourceId, targetId });
}

export async function removeFaceFromPerson(faceId: number): Promise<void> {
  return invoke('remove_face_from_person', { faceId });
}

export async function ignoreFace(faceId: number): Promise<void> {
  return invoke('ignore_face', { faceId });
}

export async function getAssetFaces(assetId: number): Promise<MediaFace[]> {
  return invoke('get_asset_faces', { assetId });
}

export async function reclusterFaces(): Promise<{ person_count: number }> {
  return invoke('recluster_faces');
}

/** Rename a face cluster. An empty name clears it. */
export async function renamePerson(personId: number, name: string): Promise<void> {
  return invoke('rename_person', { personId, name });
}

/** Move a person one slot up or down in the manual order. */
export async function movePerson(personId: number, direction: 'up' | 'down'): Promise<void> {
  return invoke('move_person', { personId, direction });
}

export async function backupDatabase(backupPath: string) {
  return invoke('backup_database', { backupPath });
}

// Open file/shell
/** Open a file with the system default app, or a specific program. */
export async function openPathWith(path: string, program: string | null) {
  return invoke('open_path_with', { path, program: program || null });
}

/** Reveal a file in the OS file manager (select it where supported). */
export async function revealInFileManager(path: string) {
  return invoke('reveal_in_file_manager', { path });
}

/** Pick a single file (e.g. an external program executable). */
export async function pickFile(): Promise<string | null> {
  return open({ directory: false, multiple: false }) as Promise<string | null>;
}
