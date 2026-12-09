//! Media metadata extraction
//!
//! Extracts EXIF data from images and basic properties from videos.

use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// Extracted image metadata
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImageMetadata {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub captured_at: Option<i64>,
    pub iso: Option<i64>,
    pub aperture: Option<f64>,
    pub shutter_speed: Option<String>,
    pub focal_length: Option<f64>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_make: Option<String>,
    pub lens_model: Option<String>,
    pub gps_latitude: Option<f64>,
    pub gps_longitude: Option<f64>,
    pub orientation: Option<i64>,
}

/// Extracted video metadata
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VideoMetadata {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub frame_rate: Option<f64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub captured_at: Option<i64>,
    pub gps_latitude: Option<f64>,
    pub gps_longitude: Option<f64>,
}

/// Extract image metadata from file
pub fn extract_image_metadata(path: &Path) -> Result<ImageMetadata, MediaMindError> {
    let mut meta = ImageMetadata::default();

    // Try image crate first for dimensions
    if let Ok(img) = image::image_dimensions(path) {
        meta.width = Some(img.0 as i64);
        meta.height = Some(img.1 as i64);
    }

    // Try EXIF extraction
    if let Ok(file) = std::fs::File::open(path) {
        let mut exif_reader = exif::Reader::new();
        if let Ok(exif) = exif_reader.read_from_container(&mut std::io::BufReader::new(file)) {
            // Parse date taken
            if let Some(datetime) = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY) {
                if let Some(val) = format_exif_datetime(&datetime.display_value().to_string()) {
                    meta.captured_at = Some(val);
                }
            } else if let Some(datetime) = exif.get_field(exif::Tag::DateTime, exif::In::PRIMARY) {
                if let Some(val) = format_exif_datetime(&datetime.display_value().to_string()) {
                    meta.captured_at = Some(val);
                }
            }

            // Camera info
            if let Some(make) = exif.get_field(exif::Tag::Make, exif::In::PRIMARY) {
                meta.camera_make = Some(make.display_value().to_string());
            }
            if let Some(model) = exif.get_field(exif::Tag::Model, exif::In::PRIMARY) {
                meta.camera_model = Some(model.display_value().to_string());
            }

            // Lens info
            if let Some(lens_make) = exif.get_field(exif::Tag::LensMake, exif::In::PRIMARY) {
                meta.lens_make = Some(lens_make.display_value().to_string());
            }
            if let Some(lens_model) = exif.get_field(exif::Tag::LensModel, exif::In::PRIMARY) {
                meta.lens_model = Some(lens_model.display_value().to_string());
            }

            // Camera settings
            if let Some(iso) = exif.get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY)
            {
                if let Some(val) = iso.value.get_uint(0) {
                    meta.iso = Some(val as i64);
                }
            }
            if let Some(aperture) = exif.get_field(exif::Tag::FNumber, exif::In::PRIMARY) {
                if let Some(rational) = parse_exif_rational(&aperture.value) {
                    meta.aperture = Some(rational);
                }
            }
            if let Some(shutter) = exif.get_field(exif::Tag::ExposureTime, exif::In::PRIMARY) {
                meta.shutter_speed = Some(shutter.display_value().to_string());
            }
            if let Some(focal) = exif.get_field(exif::Tag::FocalLength, exif::In::PRIMARY) {
                if let Some(rational) = parse_exif_rational(&focal.value) {
                    meta.focal_length = Some(rational);
                }
            }

            // Orientation
            if let Some(orient) = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY) {
                if let Some(val) = orient.value.get_uint(0) {
                    meta.orientation = Some(val as i64);
                }
            }

            // GPS data
            if let (Some(lat), Some(lat_ref)) = (
                exif.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY),
                exif.get_field(exif::Tag::GPSLatitudeRef, exif::In::PRIMARY),
            ) {
                if let Some(lat_val) = parse_gps_coord(&lat, lat_ref) {
                    meta.gps_latitude = Some(lat_val);
                }
            }
            if let (Some(lng), Some(lng_ref)) = (
                exif.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY),
                exif.get_field(exif::Tag::GPSLongitudeRef, exif::In::PRIMARY),
            ) {
                if let Some(lng_val) = parse_gps_coord(&lng, lng_ref) {
                    meta.gps_longitude = Some(lng_val);
                }
            }
        }
    }

    Ok(meta)
}

/// Parse EXIF date format to Unix timestamp
fn format_exif_datetime(s: &str) -> Option<i64> {
    // EXIF dates look like: "2023:06:15 14:30:00"
    let cleaned = s.replace(':', "-").replace(" 00", " 00");
    let dt = chrono::NaiveDateTime::parse_from_str(&cleaned, "%Y-%m-%d %H-%M-%S")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(s, "%Y:%m:%d %H:%M:%S"))
        .ok()?;

    Some(dt.and_utc().timestamp())
}

/// Parse an EXIF rational value (e.g. aperture "f/2.8" or focal length)
fn parse_exif_rational(value: &exif::Value) -> Option<f64> {
    // Use the get_uint API and do our best with display string
    // Try float representation from value string
    let s = format!("{:?}", value);
    // Handle rational format like "Rational([33/10])"
    if let Some(inner) = s
        .strip_prefix("Rational(")
        .and_then(|s| s.strip_suffix(")"))
    {
        // inner looks like "0 + 33/10" or just "33/10"
        let cleaned: String = inner.chars().filter(|c| *c != ' ').collect();
        for part in cleaned.split('+') {
            if let Some((num, den)) = part.split_once('/') {
                if let (Ok(n), Ok(d)) = (num.trim().parse::<f64>(), den.trim().parse::<f64>()) {
                    if d != 0.0 {
                        return Some(n / d);
                    }
                }
            }
        }
    }
    None
}

/// Parse GPS coordinate from EXIF
fn parse_gps_coord(value: &exif::Field, ref_field: &exif::Field) -> Option<f64> {
    // Display value looks like "41/1 50/1 21/4" (degrees minutes seconds)
    let s = value.display_value().to_string();
    let parts: Vec<&str> = s.split_whitespace().collect();

    let mut vals: Vec<f64> = Vec::new();
    for part in parts.iter().take(3) {
        if let Some((num, den)) = part.split_once('/') {
            if let (Ok(n), Ok(d)) = (num.trim().parse::<f64>(), den.trim().parse::<f64>()) {
                if d != 0.0 {
                    vals.push(n / d);
                }
            }
        }
    }

    if vals.len() < 3 {
        return None;
    }

    let degrees = vals[0];
    let minutes = vals[1];
    let seconds = vals[2];

    let mut coord = degrees + minutes / 60.0 + seconds / 3600.0;

    let ref_str = ref_field.display_value().to_string();
    if ref_str.starts_with('S') || ref_str.starts_with('W') {
        coord = -coord;
    }

    Some(coord)
}

/// Extract video metadata using ffprobe (if available) or basic file properties
pub fn extract_video_metadata(path: &Path) -> Result<VideoMetadata, MediaMindError> {
    let mut meta = VideoMetadata::default();

    // Try to use ffprobe via subprocess
    if let Ok(output) = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            path.to_string_lossy().as_ref(),
        ])
        .output()
    {
        if output.status.success() {
            let json: serde_json::Value =
                serde_json::from_slice(&output.stdout).unwrap_or_default();

            // Duration from format
            if let Some(duration) = json.pointer("/format/duration") {
                if let Some(d) = duration.as_str() {
                    if let Ok(secs) = d.parse::<f64>() {
                        meta.duration_ms = Some((secs * 1000.0) as i64);
                    }
                }
            }

            // Find video stream
            if let Some(streams) = json.get("streams").and_then(|s| s.as_array()) {
                for stream in streams {
                    if stream.get("codec_type").and_then(|c| c.as_str()) == Some("video") {
                        if let Some(w) = stream.get("width").and_then(|w| w.as_i64()) {
                            meta.width = Some(w);
                        }
                        if let Some(h) = stream.get("height").and_then(|h| h.as_i64()) {
                            meta.height = Some(h);
                        }
                        if let Some(codec) = stream.get("codec_name").and_then(|c| c.as_str()) {
                            meta.video_codec = Some(codec.to_string());
                        }
                        // Frame rate
                        if let Some(rr) = stream.get("r_frame_rate").and_then(|r| r.as_str()) {
                            if let Some(fr) = parse_fraction(rr) {
                                meta.frame_rate = Some(fr);
                            }
                        }
                        break;
                    }
                    if stream.get("codec_type").and_then(|c| c.as_str()) == Some("audio") {
                        if let Some(codec) = stream.get("codec_name").and_then(|c| c.as_str()) {
                            meta.audio_codec = Some(codec.to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(meta)
}

/// Parse fraction like "30000/1001" to float
fn parse_fraction(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() == 2 {
        let num: f64 = parts[0].parse().ok()?;
        let den: f64 = parts[1].parse().ok()?;
        if den != 0.0 {
            return Some(num / den);
        }
    }
    s.parse().ok()
}

/// Calculate perceptual hash (pHash) for similarity detection
pub fn compute_perceptual_hash(path: &Path) -> Result<String, MediaMindError> {
    // Load and resize to 8x8 grayscale
    let img =
        image::open(path).map_err(|e| MediaMindError::Image(format!("Failed to open: {}", e)))?;

    let small = img.resize_exact(8, 8, image::imageops::FilterType::Lanczos3);
    let gray = small.to_luma8();

    // Calculate average
    let avg: f64 = gray.pixels().map(|p| p.0[0] as f64).sum::<f64>() / 64.0;

    // Build hash based on threshold
    let mut hash = String::with_capacity(16);
    let mut hash_bits = 0u64;

    for (i, pixel) in gray.pixels().enumerate() {
        if pixel.0[0] as f64 >= avg {
            hash_bits |= 1 << (63 - i);
        }
    }

    Ok(format!("{:016x}", hash_bits))
}

/// Calculate average hash (aHash) - simpler perceptual hash
pub fn compute_average_hash(path: &Path) -> Result<String, MediaMindError> {
    let img =
        image::open(path).map_err(|e| MediaMindError::Image(format!("Failed to open: {}", e)))?;

    let small = img.resize_exact(8, 8, image::imageops::FilterType::Triangle);
    let gray = small.to_luma8();

    let avg: u8 = (gray.pixels().map(|p| p.0[0] as u32).sum::<u32>() / 64) as u8;

    let mut hash_bits = 0u64;
    for (i, pixel) in gray.pixels().enumerate() {
        if pixel.0[0] >= avg {
            hash_bits |= 1 << (63 - i);
        }
    }

    Ok(format!("{:016x}", hash_bits))
}

/// Calculate difference hash (dHash)
pub fn compute_difference_hash(path: &Path) -> Result<String, MediaMindError> {
    let img =
        image::open(path).map_err(|e| MediaMindError::Image(format!("Failed to open: {}", e)))?;

    // Resize to 9x8 for dHash (one extra column for differences)
    let small = img.resize_exact(9, 8, image::imageops::FilterType::Triangle);
    let gray = small.to_luma8();

    let mut hash_bits = 0u64;
    let mut bit_idx = 63;

    for row in 0..8 {
        for col in 0..8 {
            let left = gray.get_pixel(col, row)[0];
            let right = gray.get_pixel(col + 1, row)[0];
            if left > right {
                hash_bits |= 1 << bit_idx;
            }
            bit_idx -= 1;
        }
    }

    Ok(format!("{:016x}", hash_bits))
}

/// Compare two perceptual hashes using Hamming distance
pub fn hamming_distance(hash1: &str, hash2: &str) -> u32 {
    let n1 = u64::from_str_radix(hash1, 16).unwrap_or(0);
    let n2 = u64::from_str_radix(hash2, 16).unwrap_or(0);
    (n1 ^ n2).count_ones()
}

/// Check if two images are similar based on perceptual hash
pub fn are_similar(hash1: &str, hash2: &str, threshold: u32) -> bool {
    hamming_distance(hash1, hash2) <= threshold
}

/// Compute a full SHA-256 content hash of a file, streamed in chunks so large
/// videos do not have to be loaded into memory at once.
///
/// Only call this for new or changed files — the scanner uses file size and
/// modification time to decide first, so unchanged files are never re-hashed.
pub fn compute_file_hash(path: &Path) -> Result<String, MediaMindError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
