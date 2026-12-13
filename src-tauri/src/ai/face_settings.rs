//! User-tunable face analysis settings.
//!
//! Stored as JSON in the existing `app_config` key-value table so the task
//! engine reads exactly what the Settings UI wrote. Analysis is opt-in: the
//! default is disabled, so nothing is scanned until the user turns it on.

use crate::db::database::Database;
use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "face_analysis_settings";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceAnalysisSettings {
    /// Master switch. When false, no face tasks are queued.
    pub enabled: bool,
    /// Cosine-distance threshold for DBSCAN (smaller = stricter groups).
    pub eps: f32,
    /// Minimum faces per group; single detections stay unclustered.
    pub min_samples: usize,
}

impl Default for FaceAnalysisSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            eps: 0.4,
            min_samples: 2,
        }
    }
}

impl FaceAnalysisSettings {
    pub fn sanitized(mut self) -> Self {
        self.eps = self.eps.clamp(0.2, 0.8);
        self.min_samples = self.min_samples.clamp(2, 10);
        self
    }
}

pub fn load(db: &Database) -> FaceAnalysisSettings {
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
        .and_then(|text| serde_json::from_str::<FaceAnalysisSettings>(&text).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save(
    db: &Database,
    settings: &FaceAnalysisSettings,
) -> Result<FaceAnalysisSettings, MediaMindError> {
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
    fn sanitize_bounds_untrusted_values() {
        let s = FaceAnalysisSettings {
            enabled: true,
            eps: 5.0,
            min_samples: 999,
        }
        .sanitized();
        assert!((s.eps - 0.8).abs() < f32::EPSILON);
        assert_eq!(s.min_samples, 10);
    }
}
