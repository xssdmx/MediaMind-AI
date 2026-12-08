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
            output_dir: PathBuf::from("thumbnails"),
            jpeg_quality: 85,
            use_webp: true,
        }
    }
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

    /// Extract key frames from a video for semantic indexing
    pub fn extract_video_keyframes(
        &self,
        video_path: &Path,
        asset_id: i64,
        max_frames: usize,
        duration_ms: Option<i64>,
    ) -> Result<Vec<KeyframeInfo>, MediaMindError> {
        std::fs::create_dir_all(&self.config.output_dir)?;

        let total_duration = duration_ms.unwrap_or_else(|| {
            // Try to get duration from ffprobe
            0
        });

        let duration_secs = if total_duration > 0 {
            total_duration as f64 / 1000.0
        } else {
            0.0
        };

        // Calculate interval between key frames
        let interval = if duration_secs > 0.0 {
            (duration_secs / max_frames as f64).max(1.0)
        } else {
            5.0 // Default: one frame every 5 seconds
        };

        let mut keyframes = Vec::new();
        let mut timestamp = 0.0f64;
        let mut frame_idx = 0;

        while (duration_secs == 0.0 || timestamp < duration_secs) && frame_idx < max_frames {
            let frame_path = self
                .config
                .output_dir
                .join(format!("{}_frame_{}.jpg", asset_id, frame_idx));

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
                    frame_path.to_string_lossy().as_ref(),
                ])
                .output();

            if let Ok(output) = result {
                if output.status.success() && frame_path.exists() {
                    keyframes.push(KeyframeInfo {
                        timestamp_ms: (timestamp * 1000.0) as i64,
                        thumbnail_path: Some(frame_path),
                    });
                }
            }

            timestamp += interval;
            frame_idx += 1;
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
