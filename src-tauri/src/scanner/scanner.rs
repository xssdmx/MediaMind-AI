//! Media file scanner
//!
//! Walks directory trees, detects media files, and performs incremental updates.

use crate::db::database::Database;
use crate::db::models::{MediaAsset, MediaType, ScanProgress};
use crate::db::repository::MediaAssetRepository;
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

        let media_files = self.discover_media_files(root_path)?;
        progress.total_files = media_files.len() as i64;
        progress.phase = "scanning".to_string();
        notify(&progress, on_progress);

        // Phase 2: Get existing assets from DB for incremental comparison
        let asset_repo = MediaAssetRepository::new(&self.db);
        let existing_assets: HashSet<String> = asset_repo
            .list(Some(source_id), None, i64::MAX, 0)?
            .into_iter()
            .map(|a| a.relative_path)
            .collect();

        // Phase 3: Process files in batches
        let mut batch = Vec::new();
        let batch_size = 500;
        let mut processed = 0i64;
        let mut new_count = 0i64;
        let mut skipped_count = 0i64;

        for (relative_path, _full_path, media_type, file_size, modified_at) in &media_files {
            progress.current_file = Some(relative_path.clone());

            if existing_assets.contains(relative_path) {
                // Check if file needs update based on modified time
                skipped_count += 1;
                progress.skipped_files = skipped_count;
                processed += 1;
                progress.processed = processed;
                progress.percentage = (processed as f64 / progress.total_files as f64) * 100.0;
                notify(&progress, on_progress);
                continue;
            }

            let filename = Path::new(relative_path)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown");

            let asset = MediaAsset {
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
                file_hash: None,
                perceptual_hash: None,
                thumbnail_path: None,
                status: "active".to_string(),
                ai_indexed: false,
            };

            batch.push(asset);
            new_count += 1;

            if batch.len() >= batch_size {
                let inserted = asset_repo.insert_many(&batch)?;
                // Add to FTS index
                for a in &batch {
                    let _ =
                        crate::db::repository::FullTextRepository::new(&self.db).update_asset(a);
                }
                batch.clear();
                new_count = inserted;
            }

            processed += 1;
            progress.processed = processed;
            progress.new_files = new_count;
            progress.percentage = (processed as f64 / progress.total_files as f64) * 100.0;
            notify(&progress, on_progress);
        }

        // Insert remaining batch
        if !batch.is_empty() {
            let inserted = asset_repo.insert_many(&batch)?;
            for a in &batch {
                let _ = crate::db::repository::FullTextRepository::new(&self.db).update_asset(a);
            }
            new_count += inserted;
        }

        // Phase 4: Mark files as offline if they were in DB but not discovered
        progress.phase = "finalizing".to_string();
        notify(&progress, on_progress);

        let _ = self.mark_missing_files_offline(source_id, &media_files);

        progress.phase = "complete".to_string();
        progress.percentage = 100.0;
        notify(&progress, on_progress);

        tracing::info!(
            "Scan completed in {:?}: {} files, {} new, {} skipped",
            start_time.elapsed(),
            progress.total_files,
            progress.new_files,
            progress.skipped_files
        );

        Ok(progress)
    }

    /// Discover media files in a directory
    fn discover_media_files(
        &self,
        root_path: &str,
    ) -> Result<Vec<(String, PathBuf, MediaType, i64, i64)>, MediaMindError> {
        let root = Path::new(root_path);
        if !root.exists() {
            return Err(MediaMindError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Path not found: {}", root_path),
            )));
        }

        let mut results = Vec::new();
        let root_path_buf = root.to_path_buf();

        let mut walker = WalkDir::new(root_path);
        walker = walker.follow_links(self.config.follow_symlinks);
        if let Some(depth) = self.config.max_depth {
            walker = walker.max_depth(depth);
        }

        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue, // Skip inaccessible files
            };

            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();

            // Skip hidden files
            if self.config.skip_hidden {
                if let Some(name) = path.file_name() {
                    if name.to_string_lossy().starts_with('.') {
                        continue;
                    }
                }
            }

            // Skip system directories
            if self.config.skip_system_dirs {
                let path_str = path.to_string_lossy();
                if path_str.contains("/.Trash/")
                    || path_str.contains("/$RECYCLE.BIN/")
                    || path_str.contains("/System Volume Information/")
                    || path_str.contains("/node_modules/")
                    || path_str.contains(".git/")
                {
                    continue;
                }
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

            // Compute relative path
            let relative_path = match path.strip_prefix(&root_path_buf) {
                Ok(rel) => rel.to_string_lossy().to_string(),
                Err(_) => continue,
            };

            results.push((
                relative_path,
                path.to_path_buf(),
                media_type,
                file_size,
                modified_at,
            ));
        }

        Ok(results)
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
        let mut conn = self.db.conn().lock();

        for asset in &existing {
            if !discovered_paths.contains(&asset.relative_path) && asset.status == "active" {
                conn.execute(
                    "UPDATE media_asset SET status = 'offline' WHERE id = ?1",
                    rusqlite::params![asset.id],
                )?;
            }
        }

        Ok(())
    }

    /// Quick check if a file exists
    pub fn file_exists(&self, source_root: &str, relative_path: &str) -> bool {
        let full_path = Path::new(source_root).join(relative_path);
        full_path.exists()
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
