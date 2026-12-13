//! Thumbnail generation for images and video key frames

use crate::error::MediaMindError;
use image::{GenericImageView, ImageFormat};
use std::path::{Path, PathBuf};

/// Pixel sizes for the three thumbnail tiers.
pub const THUMB_SMALL: u32 = 160;
pub const THUMB_MEDIUM: u32 = 480;
pub const THUMB_LARGE: u32 = 1280;

/// Thumbnail size presets
#[derive(Debug, Clone, Copy)]
pub enum ThumbnailSize {
    Small,
    Medium,
    Large,
}

impl ThumbnailSize {
    pub fn pixels(&self) -> u32 {
        match self {
            ThumbnailSize::Small => THUMB_SMALL,
            ThumbnailSize::Medium => THUMB_MEDIUM,
            ThumbnailSize::Large => THUMB_LARGE,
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
            // Three tiers: grid, detail card, large preview.
            sizes: vec![
                ThumbnailSize::Small,
                ThumbnailSize::Medium,
                ThumbnailSize::Large,
            ],
            output_dir: default_thumbnail_dir(),
            jpeg_quality: 85,
            // JPEG encoding is always available in the `image` crate, whereas
            // WebP encoding is not guaranteed by every build. Use JPEG so the
            // cache is reliably populated on all platforms.
            use_webp: false,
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
        // Ensure the cache directory exists *and* accepts writes before doing
        // any decoding work.
        self.ensure_output_dir()?;

        let img = image::open(source_path)
            .map_err(|e| MediaMindError::Image(format!("Failed to open image: {}", e)))?;

        // Apply EXIF orientation first, then measure — otherwise rotated
        // portrait photos are resized using swapped dimensions and get
        // stretched.
        let orientation = get_exif_orientation(source_path);
        let img = apply_orientation(img, orientation);
        let (width, height) = img.dimensions();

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
                save_jpeg(&thumb, &output_path, self.config.jpeg_quality)?;
            }

            results.push((*size, output_path));
        }

        Ok(results)
    }

    /// Path of the cached thumbnail for a given tier.
    pub fn thumbnail_path_for(&self, asset_id: i64, pixels: u32) -> PathBuf {
        let ext = if self.config.use_webp { "webp" } else { "jpg" };
        self.config
            .output_dir
            .join(format!("{}_{}.{}", asset_id, pixels, ext))
    }

    /// Canonical (medium tier) thumbnail path. This is what gets stored in
    /// `media_asset.thumbnail_path`; the small/large tiers share the same
    /// `{id}_{px}.{ext}` naming and can be derived from it.
    pub fn generate_thumbnail_path(&self, asset_id: i64) -> PathBuf {
        self.thumbnail_path_for(asset_id, THUMB_MEDIUM)
    }

    /// Generate a video poster at all three tiers.
    ///
    /// A single frame is decoded once at the large tier, then downscaled to
    /// medium/small with the `image` crate so we only invoke ffmpeg once per
    /// video. Returns the medium-tier path (stored in the DB).
    ///
    /// The frame is captured through ffmpeg's *stdout* (`image2pipe`) instead
    /// of letting the image2 muxer open a path. That was the source of the
    /// recurring macOS failure
    ///
    /// ```text
    /// Error opening output file …/thumbnails/109_1280.jpg.
    /// Error opening output files: Invalid argument
    /// ```
    ///
    /// where ffmpeg cannot open the destination (sandboxed/read-only
    /// `Application Support`, stale file, quota) and returns EINVAL. Decoding
    /// into memory takes the destination away from ffmpeg entirely, so a bad
    /// cache directory can no longer abort the thumbnail stage.
    pub fn generate_video_thumbnails(
        &self,
        video_path: &Path,
        asset_id: i64,
        timestamp_secs: Option<f64>,
    ) -> Result<PathBuf, MediaMindError> {
        self.ensure_output_dir()?;

        let timestamp = timestamp_secs.unwrap_or(0.0);
        let frame = self.decode_video_frame(video_path, timestamp)?;

        // Write the large tier first; the DB only ever points at the medium
        // tier, so a failure here cannot leave a dangling thumbnail path.
        let large_path = self
            .config
            .output_dir
            .join(format!("{}_1280.jpg", asset_id));
        save_jpeg(&frame, &large_path, self.config.jpeg_quality)?;

        // Downscale the decoded poster into the smaller tiers.
        let (w, h) = frame.dimensions();
        for px in [THUMB_MEDIUM, THUMB_SMALL] {
            let dims = calculate_thumbnail_dims(w, h, px);
            let resized = frame.resize(dims.0, dims.1, image::imageops::FilterType::Lanczos3);
            let path = self
                .config
                .output_dir
                .join(format!("{}_{}.jpg", asset_id, px));
            save_jpeg(&resized, &path, self.config.jpeg_quality)?;
        }

        Ok(self.config.output_dir.join(format!("{}_480.jpg", asset_id)))
    }

    /// Make sure the cache directory exists *and* is writable.
    ///
    /// `create_dir_all` succeeding is not proof of writability: on macOS a
    /// sandboxed or permission-restricted `Application Support` can exist
    /// while every write fails. Probing with a real file turns that into one
    /// actionable message instead of a per-asset ffmpeg error storm.
    pub fn ensure_output_dir(&self) -> Result<(), MediaMindError> {
        let dir = &self.config.output_dir;
        std::fs::create_dir_all(dir).map_err(|e| {
            MediaMindError::Thumbnail(format!(
                "Cannot create thumbnail directory {}: {}",
                dir.display(),
                e
            ))
        })?;

        let probe = dir.join(format!(
            ".mm-write-probe-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        match std::fs::File::create(&probe) {
            Ok(file) => {
                drop(file);
                let _ = std::fs::remove_file(&probe);
                Ok(())
            }
            Err(e) => Err(MediaMindError::Thumbnail(format!(
                "Thumbnail cache {} is not writable: {}. Fix the folder permissions or move the cache to another location in Settings → Storage.",
                dir.display(),
                e
            ))),
        }
    }

    /// Decode one video frame into memory.
    ///
    /// Tries the requested timestamp, then `t = 0` (keyframe seeking can
    /// legitimately return nothing for truncated files), then a last-resort
    /// uniquely named temp file. Errors carry the tail of ffmpeg's stderr so
    /// the task panel says *why* instead of just "thumbnail failed".
    fn decode_video_frame(
        &self,
        video_path: &Path,
        timestamp: f64,
    ) -> Result<image::DynamicImage, MediaMindError> {
        let video_arg = video_path.to_string_lossy().to_string();
        let mut last_error = String::from("no frame was decoded");

        for ts in [timestamp, 0.0] {
            let output = crate::process::command("ffmpeg")
                .args([
                    "-hide_banner",
                    "-nostdin",
                    "-loglevel",
                    "error",
                    "-ss",
                    &ts.to_string(),
                    "-i",
                    video_arg.as_str(),
                    "-frames:v",
                    "1",
                    // Force 8-bit 4:2:0: 10-bit HDR sources otherwise make
                    // the mjpeg encoder fail, which used to look like a
                    // mysterious "Invalid argument".
                    "-vf",
                    "scale=1280:-2,format=yuv420p",
                    "-f",
                    "image2pipe",
                    "-vcodec",
                    "mjpeg",
                    "-q:v",
                    "2",
                    "pipe:1",
                ])
                .output();

            match output {
                Ok(out) if out.status.success() && !out.stdout.is_empty() => {
                    match image::load_from_memory(&out.stdout) {
                        Ok(img) => return Ok(img),
                        Err(e) => last_error = format!("decoded frame is unreadable: {}", e),
                    }
                }
                Ok(out) => last_error = stderr_tail(&out.stderr),
                Err(e) => {
                    last_error = format!("failed to launch ffmpeg: {} (is ffmpeg installed?)", e)
                }
            }
        }

        // Last resort: a fresh file name sidesteps whatever made the original
        // destination unopenable.
        let tmp = self.config.output_dir.join(format!(
            ".mm-poster-{}-{}.jpg",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let output = crate::process::command("ffmpeg")
            .args([
                "-hide_banner",
                "-nostdin",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                "0",
                "-i",
                video_arg.as_str(),
                "-frames:v",
                "1",
                "-update",
                "1",
                "-f",
                "image2",
                "-vf",
                "scale=1280:-2,format=yuv420p",
                "-q:v",
                "2",
                tmp.to_string_lossy().as_ref(),
            ])
            .output();

        let result = match output {
            Ok(out) if out.status.success() => match image::open(&tmp) {
                Ok(img) => Ok(img),
                Err(e) => {
                    last_error = format!("ffmpeg wrote an unreadable file: {}", e);
                    Err(())
                }
            },
            Ok(out) => {
                last_error = stderr_tail(&out.stderr);
                Err(())
            }
            Err(e) => {
                last_error = format!("failed to launch ffmpeg: {}", e);
                Err(())
            }
        };
        let _ = std::fs::remove_file(&tmp);

        match result {
            Ok(img) => Ok(img),
            Err(()) => Err(MediaMindError::Thumbnail(format!(
                "Could not decode a frame from {}: {}",
                video_path.display(),
                last_error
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
        min_interval_ms: i64,
        frame_width: u32,
    ) -> Result<Vec<KeyframeInfo>, MediaMindError> {
        self.ensure_output_dir()?;

        let timestamps =
            select_keyframe_timestamps(duration_ms.unwrap_or(0), max_frames, min_interval_ms);
        if timestamps.is_empty() {
            return Ok(Vec::new());
        }
        let mut keyframes = Vec::with_capacity(timestamps.len());

        let scale = format!("scale={}:-1", frame_width.clamp(160, 1280));
        let video_arg = video_path.to_string_lossy().to_string();

        // Fast path: one ffmpeg decode pass with an fps filter. The previous
        // implementation started one ffmpeg process per frame, which dominated
        // indexing time on long videos (hundreds of process launches).
        if let Some(duration) = duration_ms.filter(|d| *d > 0) {
            let duration_secs = duration as f64 / 1000.0;
            let fps = timestamps.len() as f64 / duration_secs;
            if fps > 0.0 {
                let pattern = self
                    .config
                    .output_dir
                    .join(format!("{}_frame_%04d.jpg", asset_id));
                let pattern_arg = pattern.to_string_lossy().to_string();
                let filter = format!("fps={:.6},{}", fps, scale);
                let output = crate::process::command("ffmpeg")
                    .args([
                        "-hide_banner",
                        "-nostdin",
                        "-y",
                        "-i",
                        video_arg.as_str(),
                        "-vf",
                        filter.as_str(),
                        "-start_number",
                        "0",
                        "-q:v",
                        "2",
                        pattern_arg.as_str(),
                    ])
                    .output();

                match output {
                    Ok(out) if out.status.success() => {
                        for (idx, ts_ms) in timestamps.iter().enumerate() {
                            let frame_path = self
                                .config
                                .output_dir
                                .join(format!("{}_frame_{:04}.jpg", asset_id, idx));
                            if frame_path.exists() {
                                keyframes.push(KeyframeInfo {
                                    timestamp_ms: *ts_ms,
                                    thumbnail_path: Some(frame_path),
                                });
                            }
                        }
                        if !keyframes.is_empty() {
                            return Ok(keyframes);
                        }
                    }
                    // Fall through to the per-timestamp path, but say why so
                    // the task terminal is not silent about it.
                    Ok(out) => tracing::warn!(
                        "Keyframe batch extraction failed for {}: {}",
                        video_path.display(),
                        stderr_tail(&out.stderr)
                    ),
                    Err(e) => {
                        tracing::warn!("Could not run ffmpeg for {}: {}", video_path.display(), e)
                    }
                }
            }
        }

        // Fallback: seek per timestamp. Used for clips with unknown duration
        // or when the single-pass decode fails.
        let mut reported_failure = false;
        for (idx, ts_ms) in timestamps.iter().enumerate() {
            let frame_path = self
                .config
                .output_dir
                .join(format!("{}_frame_{}.jpg", asset_id, idx));

            let timestamp_secs = (*ts_ms as f64) / 1000.0;
            let result = crate::process::command("ffmpeg")
                .args([
                    "-hide_banner",
                    "-nostdin",
                    "-y",
                    "-ss",
                    &timestamp_secs.to_string(),
                    "-i",
                    video_arg.as_str(),
                    "-vframes",
                    "1",
                    "-vf",
                    &scale,
                    "-q:v",
                    "2",
                    frame_path.to_string_lossy().as_ref(),
                ])
                .output();

            match result {
                Ok(output) if output.status.success() && frame_path.exists() => {
                    keyframes.push(KeyframeInfo {
                        timestamp_ms: *ts_ms,
                        thumbnail_path: Some(frame_path),
                    });
                }
                Ok(output) => {
                    // Report once per video: hundreds of identical lines
                    // would drown the terminal.
                    if !reported_failure {
                        reported_failure = true;
                        tracing::warn!(
                            "Keyframe extraction failed for {} at {}ms: {}",
                            video_path.display(),
                            ts_ms,
                            stderr_tail(&output.stderr)
                        );
                    }
                }
                Err(e) => {
                    if !reported_failure {
                        reported_failure = true;
                        tracing::warn!("Could not run ffmpeg for {}: {}", video_path.display(), e);
                    }
                }
            }
        }

        Ok(keyframes)
    }

    /// Extract scene-change frames in a single decode pass.
    ///
    /// Returns an empty vector when ffmpeg fails or detects no cuts so the
    /// caller can fall back to even sampling. At most `max_frames` JPEGs are
    /// kept; the rest of the temporary scene frames are removed.
    pub fn extract_video_scene_frames(
        &self,
        video_path: &Path,
        asset_id: i64,
        max_frames: usize,
        scene_threshold: f32,
        frame_width: u32,
        duration_ms: i64,
    ) -> Result<Vec<KeyframeInfo>, MediaMindError> {
        let max_frames = max_frames.clamp(1, 100);
        self.ensure_output_dir()?;

        let temp_dir = self.config.output_dir.join(format!("scenes_{}", asset_id));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir)?;

        let pattern = temp_dir.join("%05d.jpg");
        let video_arg = video_path.to_string_lossy().to_string();
        let pattern_arg = pattern.to_string_lossy().to_string();
        let filter = format!(
            "select='gt(scene,{:.3})',scale={}:-1,showinfo",
            scene_threshold.clamp(0.05, 0.95),
            frame_width.clamp(160, 1280)
        );
        let output = crate::process::command("ffmpeg")
            .args([
                "-hide_banner",
                "-nostdin",
                "-y",
                "-i",
                video_arg.as_str(),
                "-vf",
                filter.as_str(),
                "-vsync",
                "vfr",
                "-q:v",
                "2",
                pattern_arg.as_str(),
            ])
            .output();

        let output = match output {
            Ok(o) if o.status.success() => o,
            Ok(o) => {
                tracing::warn!(
                    "Scene detection failed for {}: {}",
                    video_path.display(),
                    stderr_tail(&o.stderr)
                );
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Ok(Vec::new());
            }
            Err(e) => {
                tracing::warn!("Could not run ffmpeg for {}: {}", video_path.display(), e);
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Ok(Vec::new());
            }
        };

        let times = parse_showinfo_times(&String::from_utf8_lossy(&output.stderr));

        let mut files: Vec<PathBuf> = std::fs::read_dir(&temp_dir)?
            .flatten()
            .map(|entry| entry.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jpg"))
            .collect();
        files.sort();

        if files.is_empty() {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Ok(Vec::new());
        }

        let total = files.len();
        let keep = total.min(max_frames);
        let keep_indices: Vec<usize> = if keep == total {
            (0..total).collect()
        } else if keep == 1 {
            vec![0]
        } else {
            (0..keep)
                .map(|i| ((i as f64 * (total - 1) as f64) / (keep - 1) as f64).round() as usize)
                .collect()
        };

        let mut keyframes = Vec::with_capacity(keep_indices.len());
        for (out_idx, &src_idx) in keep_indices.iter().enumerate() {
            let dest = self
                .config
                .output_dir
                .join(format!("{}_frame_{}.jpg", asset_id, out_idx));
            if std::fs::rename(&files[src_idx], &dest).is_err() {
                std::fs::copy(&files[src_idx], &dest)?;
            }
            let timestamp_ms = if times.len() == total {
                times[src_idx]
            } else if duration_ms > 0 {
                (src_idx as f64 * duration_ms as f64 / total as f64).round() as i64
            } else {
                0
            };
            keyframes.push(KeyframeInfo {
                timestamp_ms,
                thumbnail_path: Some(dest),
            });
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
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

/// Encode a `DynamicImage` to a JPEG file at the given quality.
fn save_jpeg(img: &image::DynamicImage, path: &Path, quality: u8) -> Result<(), MediaMindError> {
    use image::codecs::jpeg::JpegEncoder;
    let file = std::fs::File::create(path).map_err(|e| {
        MediaMindError::Thumbnail(format!("Cannot write thumbnail {}: {}", path.display(), e))
    })?;
    let mut encoder = JpegEncoder::new_with_quality(file, quality);
    let rgb = img.to_rgb8();
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| {
            MediaMindError::Thumbnail(format!(
                "Failed to encode jpeg for {}: {}",
                path.display(),
                e
            ))
        })?;
    Ok(())
}

/// Last few lines of ffmpeg's stderr, compacted for task error rows.
fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        return "ffmpeg failed without a message".to_string();
    }
    let tail = lines[lines.len().saturating_sub(5)..].join(" | ");
    if tail.chars().count() > 700 {
        let cut: String = tail.chars().take(700).collect();
        format!("{}…", cut)
    } else {
        tail
    }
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

/// Pick timestamps (in milliseconds) across a video.
///
/// The count is driven by `min_interval_ms` (never denser), capped by
/// `max_frames` (never more, and never above 100), so a 60-minute movie with a
/// 2s minimum lands at one frame every 36 seconds instead of every 4 minutes.
/// Always starts at `t=0`.
///
/// This is pure (no ffmpeg) so it can be unit-tested without media binaries.
pub fn select_keyframe_timestamps(
    duration_ms: i64,
    max_frames: usize,
    min_interval_ms: i64,
) -> Vec<i64> {
    const HARD_CAP: usize = 100;
    const FALLBACK_STEP_MS: i64 = 5_000;

    if max_frames == 0 {
        return Vec::new();
    }
    let max_frames = max_frames.min(HARD_CAP);

    if duration_ms <= 0 {
        // Unknown duration: bound the work instead of probing forever.
        let n = max_frames.min(60);
        return (0..n as i64).map(|i| i * FALLBACK_STEP_MS).collect();
    }

    let min_interval = min_interval_ms.max(2_000);
    let by_interval = ((duration_ms as f64) / (min_interval as f64)).ceil() as usize;
    let n = by_interval.clamp(1, max_frames);
    if n == 1 {
        return vec![0];
    }

    let step = duration_ms as f64 / n as f64;
    (0..n).map(|i| (i as f64 * step).round() as i64).collect()
}

/// Parse `pts_time:` values from ffmpeg's `showinfo` filter output.
fn parse_showinfo_times(stderr: &str) -> Vec<i64> {
    let mut times = Vec::new();
    for line in stderr.lines() {
        if let Some(pos) = line.find("pts_time:") {
            let rest = &line[pos + "pts_time:".len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .unwrap_or(rest.len());
            if let Ok(secs) = rest[..end].parse::<f64>() {
                times.push((secs * 1000.0).round() as i64);
            }
        }
    }
    times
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
        let ts = select_keyframe_timestamps(60_000, 4, 1_000);
        assert_eq!(ts[0], 0);
        assert_eq!(ts.len(), 4);
        // Even spread over 60s / 4 frames => ~15s apart.
        assert!(ts[1] >= 14_000 && ts[1] <= 16_000);
        assert!(ts[3] < 60_000);
    }

    #[test]
    fn scheduler_unknown_duration_falls_back_every_5s() {
        let ts = select_keyframe_timestamps(0, 3, 2_000);
        assert_eq!(ts, vec![0, 5_000, 10_000]);
    }

    #[test]
    fn scheduler_hard_caps_frame_count() {
        assert_eq!(
            select_keyframe_timestamps(3_600_000, 1000, 1_000).len(),
            100
        );
    }

    #[test]
    fn scheduler_short_video_returns_single_frame() {
        assert_eq!(select_keyframe_timestamps(500, 10, 1_000), vec![0]);
    }

    #[test]
    fn scheduler_respects_min_interval() {
        // 10 minutes with a 30s minimum => at most 20 frames even if the cap is 240.
        let ts = select_keyframe_timestamps(600_000, 240, 30_000);
        assert_eq!(ts.len(), 20);
        assert_eq!(ts[0], 0);
        assert!((ts[1] - 30_000).abs() <= 1);
    }

    #[test]
    fn showinfo_times_are_parsed() {
        let stderr = "[Parsed_showinfo_2 @ 0x1] n:0 pts:0 pts_time:0.000 duration:40\n\
                      [Parsed_showinfo_2 @ 0x1] n:1 pts:1234 pts_time:12.345 duration:40\n\
                      frame= 1 fps=0.0 q=2.0 size=1kB time=00:00:00.04";
        assert_eq!(parse_showinfo_times(stderr), vec![0, 12_345]);
    }

    #[test]
    fn dedup_keeps_first_and_removes_near_duplicates() {
        // Identical hashes are distance 0 => duplicates. Hashes are 64-bit
        // perceptual hashes in hex, so the second frame's hash must differ by
        // more than `threshold` bits to be kept.
        let frames = [(), (), ()];
        let hashes = vec![
            "0000000000000000".to_string(),
            "0000000000000000".to_string(),
            "ffffffffffffffff".to_string(),
        ];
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

    #[test]
    fn thumbnail_tier_naming_is_stable() {
        // The frontend derives other tiers from the stored (medium) path using
        // the `{id}_{px}.{ext}` convention, so this naming must not drift.
        let gen = ThumbnailGenerator::new(ThumbnailConfig {
            sizes: vec![ThumbnailSize::Small, ThumbnailSize::Medium],
            output_dir: PathBuf::from("/tmp/thumbs"),
            jpeg_quality: 85,
            use_webp: false,
        });
        assert_eq!(
            gen.generate_thumbnail_path(42)
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            "42_480.jpg"
        );
        assert_eq!(
            gen.thumbnail_path_for(42, THUMB_SMALL)
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            "42_160.jpg"
        );
    }
}
