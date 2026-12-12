//! Media file scanner
//!
//! Walks directory trees, detects media files, and performs incremental updates.

use crate::db::database::Database;
use crate::db::models::{MediaAsset, MediaType, ScanProgress};
use crate::db::repository::{MediaAssetRepository, TaskRepository};
use crate::error::MediaMindError;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use walkdir::WalkDir;

/// Scanner configuration
#[derive(Debug, Clone)]
pub struct ScanConfig {
    pub follow_symlinks: bool,
    pub max_depth: Option<usize>,
    pub skip_hidden: bool,
    pub skip_system_dirs: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            follow_symlinks: false,
            max_depth: None,
            skip_hidden: true,
            skip_system_dirs: true,
        }
    }
}

/// Media scanner
pub struct MediaScanner {
    db: Database,
    config: ScanConfig,
}

impl MediaScanner {
    pub fn new(db: Database, config: ScanConfig) -> Self {
        Self { db, config }
    }

    /// Scan a source directory and return scan progress
    pub fn scan_directory(
        &self,
        source_id: &str,
        root_path: &str,
        on_progress: Option<&dyn Fn(ScanProgress)>,
    ) -> Result<ScanProgress, MediaMindError> {
        let start_time = Instant::now();

        let mut progress = ScanProgress {
            source_id: source_id.to_string(),
            total_files: 0,
            processed: 0,
            new_files: 0,
            updated_files: 0,
            skipped_files: 0,
            failed_files: 0,
            current_file: None,
            phase: "discovering".to_string(),
            percentage: 0.0,
        };

        let notify = |p: &ScanProgress, cb: Option<&dyn Fn(ScanProgress)>| {
            if let Some(cb) = cb {
                cb(p.clone());
            }
        };

        // Phase 1: Discover all media files
        progress.phase = "discovering".to_string();
        notify(&progress, on_progress);

        let (media_files, walk_had_errors) = self.discover_media_files(root_path)?;
        progress.total_files = media_files.len() as i64;
        progress.phase = "scanning".to_string();
        notify(&progress, on_progress);

        // Phase 2: Load existing assets (including offline) for incremental
        // comparison. Keyed by relative_path, the logical identity of a file.
        let asset_repo = MediaAssetRepository::new(&self.db);
        let existing_assets: std::collections::HashMap<String, MediaAsset> = asset_repo
            .list_all(source_id)?
            .into_iter()
            .map(|a| (a.relative_path.clone(), a))
            .collect();

        // Phase 2b: Drop rows that the filters below would no longer discover
        // (hidden folders, macOS packages, IDE resource trees). Files indexed
        // before those filters existed would otherwise keep failing to decode
        // forever and clutter the failure list.
        if let Err(e) = self.purge_ignored_assets(source_id) {
            tracing::warn!("Could not purge non-media assets: {}", e);
        }

        // Phase 3: Process files in batches. A file is skipped only when both
        // its size and modification time match the database. Changed files get
        // refreshed metadata and their derived data (thumbnail, AI vectors)
        // invalidated so the next indexing pass regenerates them.
        //
        // Rows land in small batches: a folder of multi-GB videos takes minutes
        // to hash over USB, and writing nothing until the very end (or losing
        // everything on an interrupted scan) makes it look like no files were
        // found at all.
        let mut batch = Vec::new();
        let batch_size = 50;
        let flush_interval = std::time::Duration::from_secs(5);
        let mut last_flush = Instant::now();
        let mut processed = 0i64;
        let mut new_count = 0i64;
        let mut updated_count = 0i64;
        let mut skipped_count = 0i64;

        for (relative_path, full_path, media_type, file_size, modified_at) in &media_files {
            progress.current_file = Some(relative_path.clone());

            let existing = existing_assets.get(relative_path);
            match existing {
                Some(asset) if !file_changed(asset, *file_size, *modified_at) => {
                    // Unchanged content. If it was offline (e.g. a drive was
                    // unplugged and reconnected), bring it back online.
                    if asset.status == "offline" {
                        if let Some(id) = asset.id {
                            let _ = asset_repo.set_status(id, "active");
                        }
                    }
                    skipped_count += 1;
                    progress.skipped_files = skipped_count;
                }
                Some(asset) => {
                    // File changed: refresh metadata and invalidate derived
                    // data. Hash is recomputed only for changed files.
                    let hash = crate::metadata::metadata::compute_file_hash(full_path).ok();
                    if let Some(id) = asset.id {
                        asset_repo.apply_file_change(
                            id,
                            *file_size,
                            *modified_at,
                            hash.as_deref(),
                        )?;
                        // Drop vectors/frames from the old content so search
                        // never returns stale results.
                        let _ = crate::db::repository::EmbeddingRepository::new(&self.db)
                            .delete_by_asset(id);
                        let _ = crate::db::repository::FrameRepository::new(&self.db)
                            .delete_by_asset(id);
                    }
                    updated_count += 1;
                    progress.updated_files = updated_count;
                }
                None => {
                    // New file: hash it once for duplicate detection.
                    let hash = crate::metadata::metadata::compute_file_hash(full_path).ok();
                    let filename = Path::new(relative_path)
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("unknown");

                    batch.push(MediaAsset {
                        id: None,
                        source_id: source_id.to_string(),
                        relative_path: relative_path.clone(),
                        filename: filename.to_string(),
                        extension: Path::new(filename)
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_lowercase()),
                        media_type: media_type.to_string(),
                        file_size: Some(*file_size),
                        modified_at: Some(*modified_at),
                        captured_at: None,
                        width: None,
                        height: None,
                        duration_ms: None,
                        file_hash: hash,
                        perceptual_hash: None,
                        thumbnail_path: None,
                        status: "active".to_string(),
                        ai_indexed: false,
                    });
                    new_count += 1;
                    progress.new_files = new_count;

                    if batch.len() >= batch_size || last_flush.elapsed() >= flush_interval {
                        self.flush_batch(&mut batch)?;
                        last_flush = Instant::now();
                    }
                }
            }

            processed += 1;
            progress.processed = processed;
            progress.percentage = if progress.total_files > 0 {
                (processed as f64 / progress.total_files as f64) * 100.0
            } else {
                0.0
            };
            notify(&progress, on_progress);
        }

        // Insert remaining batch
        if !batch.is_empty() {
            self.flush_batch(&mut batch)?;
        }

        // Phase 4: Mark files as offline if they were in DB but not discovered
        // on disk. Discovery already failed hard if the root was unreadable, so
        // we never reach here for a failed scan. If the walk skipped some
        // entries (permission errors, unreadable subdirs), do NOT mark anything
        // offline — those files may simply be temporarily inaccessible.
        progress.phase = "finalizing".to_string();
        notify(&progress, on_progress);

        if walk_had_errors {
            tracing::warn!(
                "Scan of source {} had unreadable entries; skipping offline marking",
                source_id
            );
        } else {
            let _ = self.mark_missing_files_offline(source_id, &media_files);
        }

        // Rebuild the full-text index once for the whole scan.
        let _ = crate::db::repository::FullTextRepository::new(&self.db).sync();

        progress.phase = "complete".to_string();
        progress.percentage = 100.0;
        notify(&progress, on_progress);

        tracing::info!(
            "Scan completed in {:?}: {} files, {} new, {} updated, {} skipped",
            start_time.elapsed(),
            progress.total_files,
            progress.new_files,
            progress.updated_files,
            progress.skipped_files
        );

        Ok(progress)
    }

    /// Insert a batch of new assets. Full-text indexing is rebuilt once at the
    /// end of the scan (see `FullTextRepository::sync`) instead of per row,
    /// which keeps large imports cheap.
    fn flush_batch(&self, batch: &mut Vec<MediaAsset>) -> Result<(), MediaMindError> {
        let asset_repo = MediaAssetRepository::new(&self.db);
        asset_repo.insert_many(batch)?;
        batch.clear();
        Ok(())
    }

    /// Discover media files in a directory.
    ///
    /// Returns the discovered files plus a flag indicating whether the walk
    /// skipped any entries (permission problems, unreadable subdirectories).
    /// The flag lets the caller avoid marking files offline after a partial
    /// scan, which would otherwise make an entire directory look missing.
    fn discover_media_files(
        &self,
        root_path: &str,
    ) -> Result<(Vec<(String, PathBuf, MediaType, i64, i64)>, bool), MediaMindError> {
        let root = Path::new(root_path);
        if !root.exists() {
            return Err(MediaMindError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Path not found: {}", root_path),
            )));
        }

        let mut results = Vec::new();
        let root_path_buf = root.to_path_buf();
        let mut had_errors = false;

        let mut walker = WalkDir::new(root_path);
        walker = walker.follow_links(self.config.follow_symlinks);
        if let Some(depth) = self.config.max_depth {
            walker = walker.max_depth(depth);
        }

        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => {
                    had_errors = true;
                    continue; // Skip inaccessible entries
                }
            };

            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();

            // Relative path is the logical identity of the file and the only
            // thing path filters should look at: a source the user pointed
            // *directly* at e.g. a photos library still gets scanned.
            let relative_path = match path.strip_prefix(&root_path_buf) {
                Ok(rel) => rel.to_string_lossy().to_string(),
                Err(_) => continue,
            };

            // Hidden files *and* hidden directories. macOS keeps AppleDouble
            // sidecars (`._IMG_0001.JPG`) that carry a media extension but are
            // not images, and app caches/photos libraries live under dot-dirs.
            if self.config.skip_hidden && has_hidden_component(Path::new(&relative_path)) {
                continue;
            }

            // OS metadata, app bundles and IDE resource trees: no user media
            // ever lives there, but they are full of JPEG/WebP icons.
            if self.config.skip_system_dirs && is_system_path(Path::new(&relative_path)) {
                continue;
            }

            // Check if it's a media file
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .unwrap_or_default();

            let media_type = match MediaType::from_extension(&ext) {
                Some(mt) => mt,
                None => continue,
            };

            // Get file metadata
            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            let file_size = metadata.len() as i64;
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            results.push((
                relative_path,
                path.to_path_buf(),
                media_type,
                file_size,
                modified_at,
            ));
        }

        Ok((results, had_errors))
    }

    /// Mark files not found during scan as offline
    fn mark_missing_files_offline(
        &self,
        source_id: &str,
        discovered: &[(String, PathBuf, MediaType, i64, i64)],
    ) -> Result<(), MediaMindError> {
        let repo = MediaAssetRepository::new(&self.db);
        let discovered_paths: HashSet<&String> =
            discovered.iter().map(|(p, _, _, _, _)| p).collect();

        let existing = repo.list(Some(source_id), None, i64::MAX, 0)?;
        let mut offline_ids: Vec<i64> = Vec::new();

        for asset in &existing {
            if !discovered_paths.contains(&asset.relative_path) && asset.status == "active" {
                if let Some(asset_id) = asset.id {
                    repo.set_status(asset_id, "offline")?;
                    offline_ids.push(asset_id);
                }
            }
        }

        // Queued/failed tasks for these assets would keep failing on files that
        // no longer exist, leaving the task panel stuck on a deleted folder.
        if !offline_ids.is_empty() {
            match TaskRepository::new(&self.db).delete_open_for_assets(&offline_ids) {
                Ok(removed) => {
                    tracing::info!(
                        "Removed {} stale task(s) for {} offline asset(s) in source {}",
                        removed,
                        offline_ids.len(),
                        source_id
                    );
                }
                Err(e) => tracing::warn!("Failed to clean tasks for offline assets: {}", e),
            }
        }

        Ok(())
    }

    /// Delete assets whose relative path is no longer considered media.
    ///
    /// Runs at the start of every scan so a library indexed before these
    /// filters existed cleans itself up instead of keeping thousands of
    /// permanently failing rows (app icons, `.photoslibrary` derivatives, …).
    fn purge_ignored_assets(&self, source_id: &str) -> Result<usize, MediaMindError> {
        let asset_repo = MediaAssetRepository::new(&self.db);
        let junk: Vec<i64> = asset_repo
            .list_all(source_id)?
            .into_iter()
            .filter(|asset| is_ignored_path(&asset.relative_path))
            .filter_map(|asset| asset.id)
            .collect();

        if junk.is_empty() {
            return Ok(0);
        }

        // Tasks first: `media_task.asset_id` is ON DELETE SET NULL, so leaving
        // rows behind would show asset-less failures in the Task Center.
        if let Err(e) = TaskRepository::new(&self.db).delete_all_for_assets(&junk) {
            tracing::warn!("Could not delete tasks for removed assets: {}", e);
        }
        let removed = asset_repo.delete_by_ids(&junk)?;
        tracing::info!(
            "Removed {} non-media asset(s) (hidden/system paths) from source {}",
            removed,
            source_id
        );
        Ok(removed)
    }

    /// Quick check if a file exists
    pub fn file_exists(&self, source_root: &str, relative_path: &str) -> bool {
        let full_path = Path::new(source_root).join(relative_path);
        full_path.exists()
    }
}

/// Whether a file's on-disk size or modification time differs from what is
/// stored in the database. Both must match for the file to be skipped.
fn file_changed(asset: &MediaAsset, file_size: i64, modified_at: i64) -> bool {
    asset.file_size != Some(file_size) || asset.modified_at != Some(modified_at)
}

/// Directory names that never hold the user's photos or videos.
const IGNORED_DIR_NAMES: &[&str] = &[
    "node_modules",
    "$recycle.bin",
    "system volume information",
    "lost+found",
];

/// macOS package bundles and asset catalogs.
///
/// A Photos library alone contains tens of thousands of derivative/preview
/// JPEGs, and `.app` bundles are full of PNG/WebP icons. Descending into them
/// produced a wave of "failed to open image" tasks.
const IGNORED_DIR_SUFFIXES: &[&str] = &[
    ".photoslibrary",
    ".photolibrary",
    ".migratedphotolibrary",
    ".aplibrary",
    ".lrlibrary",
    ".lrdata",
    ".imovielibrary",
    ".tvlibrary",
    ".fcpbundle",
    ".app",
    ".appex",
    ".bundle",
    ".framework",
    ".xcassets",
];

/// True when any component of `path` is hidden (starts with `.`).
///
/// Applies to files and directories alike, so everything under `.git`,
/// `.Trash`, `.android`, `.thumbnails` … is skipped. macOS also writes
/// AppleDouble files (`._IMG_0001.JPG`) that look like images by extension.
fn has_hidden_component(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().as_encoded_bytes().first() == Some(&b'.'))
}

/// True for OS metadata, application resources and IDE build trees.
///
/// Matched per path component against the *relative* path, so a source the
/// user pointed directly at such a folder is still scanned normally.
fn is_system_path(path: &Path) -> bool {
    let mut prev: Option<String> = None;
    for component in path.components() {
        let name = component.as_os_str().to_string_lossy().to_lowercase();
        if name.is_empty() {
            continue;
        }
        if IGNORED_DIR_NAMES.contains(&name.as_str()) {
            return true;
        }
        if IGNORED_DIR_SUFFIXES
            .iter()
            .any(|suffix| name.ends_with(suffix))
        {
            return true;
        }
        // Android/IDE resource trees: `res/mipmap-hdpi/ic_launcher_foreground.webp`.
        if prev.as_deref() == Some("res")
            && (name.starts_with("drawable") || name.starts_with("mipmap"))
        {
            return true;
        }
        prev = Some(name);
    }
    false
}

/// True when a relative path should never become a library asset.
///
/// Shared with the task engine so rows queued before these filters existed are
/// dropped quietly instead of failing on every decode.
pub fn is_ignored_path(relative_path: &str) -> bool {
    let path = Path::new(relative_path);
    has_hidden_component(path) || is_system_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_macos_and_os_junk_paths() {
        assert!(has_hidden_component(Path::new(".DS_Store")));
        assert!(has_hidden_component(Path::new("._IMG_0001.JPG")));
        assert!(has_hidden_component(Path::new(".Trash/IMG_0001.JPG")));
        assert!(is_system_path(Path::new(
            "Photos Library.photoslibrary/resources/derivatives/1/IMG.JPG"
        )));
        assert!(is_system_path(Path::new(
            "Xcode.app/Contents/Resources/icon.png"
        )));
        assert!(is_system_path(Path::new(
            "proj/app/src/main/res/mipmap-hdpi/ic_launcher_foreground.webp"
        )));
        assert!(is_system_path(Path::new("proj/res/drawable/btn.png")));
        assert!(is_system_path(Path::new("node_modules/pkg/logo.png")));
        assert!(is_system_path(Path::new("$RECYCLE.BIN/S-1/photo.jpg")));
    }

    #[test]
    fn keeps_real_media_paths() {
        assert!(!has_hidden_component(Path::new("2024/IMG_0001.JPG")));
        assert!(!is_system_path(Path::new("2024/IMG_0001.JPG")));
        assert!(!is_system_path(Path::new("旅行/海边日落.jpg")));
        // A folder literally named `res` is only junk inside a resource tree.
        assert!(!is_system_path(Path::new("photos/res/beach.jpg")));
        assert!(!is_system_path(Path::new("movies/holiday.mp4")));
    }
}

/// Format file size to human-readable string
pub fn format_file_size(bytes: i64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Common image extensions
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "heic", "heif", "avif",
];

/// Common video extensions
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "avi", "mkv", "wmv", "flv", "webm", "m4v", "3gp", "ts", "mts", "m2ts", "vob",
    "ogv",
];
