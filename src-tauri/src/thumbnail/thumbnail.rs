//! Thumbnail generation for images and video key frames

use crate::error::MediaMindError;
use image::{GenericImageView, ImageFormat};
use std::path::{Path, PathBuf};

/// Thumbnail size presets
#[derive(Debug, Clone, Copy)]
pub enum ThumbnailSize {
    Small,  // 160px
    Medium, // 320px
    Large,  // 640px
}

impl ThumbnailSize {
    pub fn pixels(&self) -> u32 {
        match self {
            ThumbnailSize::Small => 160,
            ThumbnailSize::Medium => 320,
            ThumbnailSize::Large => 640,
        }
    }
}

/// Thumbnail generator configuration
#[derive(Debug, Clone)]
pub struct ThumbnailConfig {
    pub sizes: Vec<ThumbnailSize>,
    pub output_dir: PathBuf,
    pub jpeg_quality: u8,
    pub use_webp: bool,
}

impl Default for ThumbnailConfig {
    fn default() -> Self {
        Self {
            sizes: vec![ThumbnailSize::Medium],
            output_dir: default_thumbnail_dir(),
            jpeg_quality: 85,
            use_webp: true,
        }
    }
}

/// Directory where generated thumbnails are cached.
///
/// Uses the platform app-data dir (e.g. `~/.local/share/MediaMind-AI/thumbnails`)
/// rather than a path relative to the process CWD, so thumbnails survive
/// launches and are never written into the program directory.
pub fn default_thumbnail_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MediaMind-AI")
        .join("thumbnails")
}

/// Thumbnail generator
pub struct ThumbnailGenerator {
    config: ThumbnailConfig,
}

impl ThumbnailGenerator {
    pub fn new(config: ThumbnailConfig) -> Self {
        Self { config }
    }

    /// Generate thumbnails for an image file
    pub fn generate_image_thumbnails(
        &self,
        source_path: &Path,
        asset_id: i64,
    ) -> Result<Vec<(ThumbnailSize, PathBuf)>, MediaMindError> {
        // Ensure output directory exists
        std::fs::create_dir_all(&self.config.output_dir)?;

        let img = image::open(source_path)
            .map_err(|e| MediaMindError::Image(format!("Failed to open image: {}", e)))?;

        let (width, height) = img.dimensions();
        let orientation = get_exif_orientation(source_path);

        // Apply EXIF orientation
        let img = apply_orientation(img, orientation);

        let mut results = Vec::new();

        for size in &self.config.sizes {
            let max_dim = size.pixels();

            // Calculate new dimensions maintaining aspect ratio
            let new_dims = calculate_thumbnail_dims(width, height, max_dim);
            let thumb = img.resize(
                new_dims.0,
                new_dims.1,
                image::imageops::FilterType::Lanczos3,
            );

            // Generate output path
            let ext = if self.config.use_webp { "webp" } else { "jpg" };
            let filename = format!("{}_{}.{}", asset_id, size.pixels(), ext);
            let output_path = self.config.output_dir.join(&filename);

            // Save thumbnail
            if self.config.use_webp {
                thumb
                    .save_with_format(&output_path, ImageFormat::WebP)
                    .map_err(|e| {
                        MediaMindError::Thumbnail(format!("Failed to save webp: {}", e))
                    })?;
            } else {
                use image::codecs::jpeg::JpegEncoder;
                let file = std::fs::File::create(&output_path)?;
                let mut encoder = JpegEncoder::new_with_quality(file, self.config.jpeg_quality);
                let rgb = thumb.to_rgb8();
                encoder
                    .encode(
                        rgb.as_raw(),
                        rgb.width(),
                        rgb.height(),
                        image::ExtendedColorType::Rgb8,
                    )
                    .map_err(|e| {
                        MediaMindError::Thumbnail(format!("Failed to encode jpeg: {}", e))
                    })?;
            }

            results.push((*size, output_path));
        }

        Ok(results)
    }

    /// Generate a single thumbnail path (convenience method)
    pub fn generate_thumbnail_path(&self, asset_id: i64) -> PathBuf {
        if self.config.use_webp {
            self.config
                .output_dir
                .join(format!("{}_320.webp", asset_id))
        } else {
            self.config.output_dir.join(format!("{}_320.jpg", asset_id))
        }
    }

    /// Generate thumbnails for video key frames using ffmpeg
    pub fn generate_video_thumbnail(
        &self,
        video_path: &Path,
        asset_id: i64,
        timestamp_secs: Option<f64>,
    ) -> Result<PathBuf, MediaMindError> {
        std::fs::create_dir_all(&self.config.output_dir)?;

        let output_path = self.generate_thumbnail_path(asset_id);
        let timestamp = timestamp_secs.unwrap_or(0.0);

        let result = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-ss",
                &timestamp.to_string(),
                "-i",
                video_path.to_string_lossy().as_ref(),
                "-vframes",
                "1",
                "-vf",
                "scale=320:-1",
                "-q:v",
                "2",
                output_path.to_string_lossy().as_ref(),
            ])
            .output();

        match result {
            Ok(output) if output.status.success() => Ok(output_path),
            Ok(output) => Err(MediaMindError::Thumbnail(format!(
                "ffmpeg failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ))),
            Err(e) => Err(MediaMindError::Thumbnail(format!(
                "Failed to run ffmpeg: {} (is ffmpeg installed?)",
                e
            ))),
        }
    }

    /// Extract key frames from a video for semantic indexing.
    ///
    /// Timestamps are chosen by [`select_keyframe_timestamps`]. Pass a real
    /// `duration_ms` (from ffprobe) for even coverage; when it is unknown the
    /// scheduler falls back to one frame every 5s up to `max_frames`.
    ///
    /// Each frame is written as a 320px JPEG next to the thumbnails, which is
    /// good enough both as a poster preview and as CLIP embedding input.
    pub fn extract_video_keyframes(
        &self,
        video_path: &Path,
        asset_id: i64,
        max_frames: usize,
        duration_ms: Option<i64>,
    ) -> Result<Vec<KeyframeInfo>, MediaMindError> {
        std::fs::create_dir_all(&self.config.output_dir)?;

        let timestamps = select_keyframe_timestamps(duration_ms.unwrap_or(0), max_frames);
        let mut keyframes = Vec::with_capacity(timestamps.len());

        for (idx, ts_ms) in timestamps.iter().enumerate() {
            let frame_path = self
                .config
                .output_dir
                .join(format!("{}_frame_{}.jpg", asset_id, idx));

            let timestamp_secs = (*ts_ms as f64) / 1000.0;
            let result = std::process::Command::new("ffmpeg")
                .args([
                    "-y",
                    "-ss",
                    &timestamp_secs.to_string(),
                    "-i",
                    video_path.to_string_lossy().as_ref(),
                    "-vframes",
                    "1",
                    "-vf",
                    "scale=320:-1",
                    "-q:v",
                    "2",
                    frame_path.to_string_lossy().as_ref(),
                ])
                .output();

            if let Ok(output) = result {
                if output.status.success() && frame_path.exists() {
                    keyframes.push(KeyframeInfo {
                        timestamp_ms: *ts_ms,
                        thumbnail_path: Some(frame_path),
                    });
                }
            }
        }

        Ok(keyframes)
    }

    /// Clean up thumbnails for an asset
    pub fn cleanup(&self, asset_id: i64) -> Result<(), MediaMindError> {
        let pattern = format!("{}_", asset_id);
        if let Ok(entries) = std::fs::read_dir(&self.config.output_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with(&pattern) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct KeyframeInfo {
    pub timestamp_ms: i64,
    pub thumbnail_path: Option<PathBuf>,
}

/// Calculate thumbnail dimensions maintaining aspect ratio
fn calculate_thumbnail_dims(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    if width <= max_dim && height <= max_dim {
        return (width, height);
    }

    let ratio = if width > height {
        max_dim as f64 / width as f64
    } else {
        max_dim as f64 / height as f64
    };

    let new_w = (width as f64 * ratio) as u32;
    let new_h = (height as f64 * ratio) as u32;

    (new_w.max(1), new_h.max(1))
}

/// Get EXIF orientation tag value
fn get_exif_orientation(path: &Path) -> u8 {
    if let Ok(file) = std::fs::File::open(path) {
        let mut exif_reader = exif::Reader::new();
        if let Ok(exif) = exif_reader.read_from_container(&mut std::io::BufReader::new(file)) {
            if let Some(orient) = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY) {
                if let Some(val) = orient.value.get_uint(0) {
                    return val as u8;
                }
            }
        }
    }
    1
}

/// Apply EXIF orientation to image
fn apply_orientation(img: image::DynamicImage, orientation: u8) -> image::DynamicImage {
    match orientation {
        1 => img, // Normal
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

/// Pick evenly-spaced keyframe timestamps (in milliseconds) across a video.
///
/// * Always starts at `t=0` so the first frame is usable as a poster.
/// * Spacing grows with duration but the count is capped so a long video never
///   produces an unbounded number of frames.
/// * When `duration_ms <= 0` (unknown), fall back to one frame every 5s up to
///   `max_frames`, which bounds the work for unreadable files.
///
/// This is pure (no ffmpeg) so it can be unit-tested without media binaries.
pub fn select_keyframe_timestamps(duration_ms: i64, max_frames: usize) -> Vec<i64> {
    const HARD_CAP: usize = 60;
    const FALLBACK_STEP_MS: i64 = 5_000;

    if max_frames == 0 {
        return Vec::new();
    }
    let n = max_frames.min(HARD_CAP);

    if duration_ms <= 0 {
        return (0..n as i64).map(|i| i * FALLBACK_STEP_MS).collect();
    }
    if n == 1 || duration_ms <= 1_000 {
        return vec![0];
    }

    let step = duration_ms as f64 / n as f64;
    (0..n).map(|i| (i as f64 * step) as i64).collect()
}

/// Drop frames that are near-duplicates of the previous kept frame.
///
/// `hashes` are dHash strings aligned with the input keyframes; consecutive
/// frames whose Hamming distance is `<= threshold` are considered duplicates
/// and removed. The first frame is always kept. This is pure so the dedup
/// policy can be tested independently of ffmpeg.
pub fn dedup_consecutive_by_hash<T>(frames: &[T], hashes: &[String], threshold: u32) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut last_hash: Option<&str> = None;
    for (idx, hash) in hashes.iter().enumerate() {
        let is_dup = match last_hash {
            Some(prev) => crate::metadata::metadata::hamming_distance(prev, hash) <= threshold,
            None => false,
        };
        if !is_dup {
            kept.push(idx);
            last_hash = Some(hash);
        }
    }
    let _ = frames;
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_starts_at_zero_and_respects_cap() {
        let ts = select_keyframe_timestamps(60_000, 4);
        assert_eq!(ts[0], 0);
        assert_eq!(ts.len(), 4);
        // Even spread over 60s / 4 frames => ~15s apart.
        assert!(ts[1] >= 14_000 && ts[1] <= 16_000);
        assert!(ts[3] < 60_000);
    }

    #[test]
    fn scheduler_unknown_duration_falls_back_every_5s() {
        let ts = select_keyframe_timestamps(0, 3);
        assert_eq!(ts, vec![0, 5_000, 10_000]);
    }

    #[test]
    fn scheduler_hard_caps_frame_count() {
        assert_eq!(select_keyframe_timestamps(3_600_000, 1000).len(), 60);
    }

    #[test]
    fn scheduler_short_video_returns_single_frame() {
        assert_eq!(select_keyframe_timestamps(500, 10), vec![0]);
    }

    #[test]
    fn dedup_keeps_first_and_removes_near_duplicates() {
        // Identical hashes are distance 0 => duplicates.
        let frames = [(), (), ()];
        let hashes = vec!["a".to_string(), "a".to_string(), "b".to_string()];
        let kept = dedup_consecutive_by_hash(&frames, &hashes, 5);
        assert_eq!(kept, vec![0, 2]);
    }

    #[test]
    fn dedup_threshold_is_inclusive() {
        // Build two hashes differing by exactly 3 bits.
        let h1 = u64::from_str_radix("0000000000000000", 16).unwrap();
        let h2 = h1 | 0b111;
        let frames = [(), ()];
        let hashes = vec![format!("{:016x}", h1), format!("{:016x}", h2)];
        // threshold 3 keeps only the first (distance 3 <= 3)
        assert_eq!(dedup_consecutive_by_hash(&frames, &hashes, 3), vec![0]);
        // threshold 2 keeps both (distance 3 > 2)
        assert_eq!(dedup_consecutive_by_hash(&frames, &hashes, 2), vec![0, 1]);
    }
}
