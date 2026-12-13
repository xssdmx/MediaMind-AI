//! User-tunable video indexing settings.
//!
//! Stored as JSON in the existing `app_config` key-value table so the task
//! engine (which runs in the backend) reads exactly what the Settings UI wrote.

use crate::db::database::Database;
use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "video_index_settings";

/// How keyframes are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoIndexMode {
    /// Evenly spaced seeks; cheap and predictable, good for long movies.
    Fast,
    /// One full decode with ffmpeg's scene detector; slower but catches cuts.
    Scene,
}

impl VideoIndexMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            VideoIndexMode::Fast => "fast",
            VideoIndexMode::Scene => "scene",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoIndexSettings {
    pub mode: VideoIndexMode,
    /// Upper bound on frames kept per video.
    pub max_frames: usize,
    /// Never sample more densely than this.
    pub min_interval_ms: i64,
    /// Width of the cached frame JPEG. CLIP input is 224px, so 320 keeps margin.
    pub frame_width: u32,
    /// dHash Hamming distance at or below which adjacent frames are duplicates.
    pub dedup_threshold: u32,
    /// Scene-change score threshold (0..1) for `mode = scene`.
    pub scene_threshold: f32,
    /// Keep frame JPEGs for previews. When false only vectors + timestamps stay.
    pub keep_frames: bool,
    /// Yield between frames so long movies do not starve the UI/other tasks.
    pub low_priority: bool,
}

impl Default for VideoIndexSettings {
    fn default() -> Self {
        Self {
            mode: VideoIndexMode::Fast,
            max_frames: 100,
            min_interval_ms: 2_000,
            frame_width: 320,
            dedup_threshold: 5,
            scene_threshold: 0.30,
            keep_frames: true,
            low_priority: true,
        }
    }
}

impl VideoIndexSettings {
    /// Clamp values into safe ranges so a hand-edited config can never make the
    /// indexer allocate or decode without bound.
    pub fn sanitized(mut self) -> Self {
        self.max_frames = self.max_frames.clamp(10, 100);
        self.min_interval_ms = self.min_interval_ms.clamp(2_000, 60_000);
        self.frame_width = self.frame_width.clamp(160, 1280);
        self.dedup_threshold = self.dedup_threshold.clamp(0, 32);
        self.scene_threshold = self.scene_threshold.clamp(0.05, 0.95);
        self
    }
}

pub fn load(db: &Database) -> VideoIndexSettings {
    let stored: Option<String> = db
        .with_conn(|conn| {
            Ok(conn
                .query_row(
                    "SELECT value FROM app_config WHERE key = ?1",
                    rusqlite::params![CONFIG_KEY],
                    |row| row.get(0),
                )
                .ok())
        })
        .unwrap_or(None);

    stored
        .and_then(|text| serde_json::from_str::<VideoIndexSettings>(&text).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save(
    db: &Database,
    settings: &VideoIndexSettings,
) -> Result<VideoIndexSettings, MediaMindError> {
    let settings = settings.clone().sanitized();
    let value = serde_json::to_string(&settings)?;
    let now = chrono::Utc::now().timestamp();
    db.with_conn(|conn| {
        conn.execute(
            r#"INSERT INTO app_config (key, value, updated_at) VALUES (?1, ?2, ?3)
               ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at"#,
            rusqlite::params![CONFIG_KEY, value, now],
        )?;
        Ok(())
    })?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_within_clamped_ranges() {
        let s = VideoIndexSettings::default().sanitized();
        assert_eq!(s.max_frames, 100);
        assert_eq!(s.mode.as_str(), "fast");
    }

    #[test]
    fn sanitize_bounds_untrusted_values() {
        let s = VideoIndexSettings {
            max_frames: 999_999,
            min_interval_ms: 1,
            frame_width: 9,
            dedup_threshold: 99,
            scene_threshold: 5.0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.max_frames, 100);
        assert_eq!(s.min_interval_ms, 2_000);
        assert_eq!(s.frame_width, 160);
        assert_eq!(s.dedup_threshold, 32);
        assert!((s.scene_threshold - 0.95).abs() < f32::EPSILON);
    }
}
