//! User-tunable settings for AI auto-tagging.
//!
//! Auto-tagging is zero-shot CLIP: each candidate has a display `label` (what
//! gets stored as the tag, e.g. Chinese) and an English `prompt` used to build
//! the text embedding, because the OpenCLIP text encoder was trained on
//! English. Stored as JSON in `app_config`, mirroring `face_settings`.

use crate::db::database::Database;
use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "auto_tag_settings";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTagCandidate {
    /// Tag name shown to the user and written to the asset.
    pub label: String,
    /// English text embedded by CLIP; falls back to the label when empty.
    #[serde(default)]
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTagSettings {
    /// Master switch. When false, `start_auto_tagging` is a no-op.
    pub enabled: bool,
    /// Candidate vocabulary: label → embedding prompt.
    pub candidates: Vec<AutoTagCandidate>,
    /// Minimum cosine similarity (0..1) for a candidate to be kept.
    pub min_score: f32,
    /// Maximum number of AI tags assigned to a single asset.
    pub max_tags: i64,
}

impl Default for AutoTagSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            candidates: default_candidates(),
            min_score: 0.22,
            max_tags: 5,
        }
    }
}

impl AutoTagSettings {
    /// Clamp thresholds and drop invalid/duplicate candidates from the UI.
    pub fn sanitized(mut self) -> Self {
        self.min_score = self.min_score.clamp(0.05, 0.6);
        self.max_tags = self.max_tags.clamp(1, 12);
        let mut seen = std::collections::HashSet::new();
        self.candidates.retain(|c| {
            let label = c.label.trim();
            if label.is_empty() || !seen.insert(label.to_lowercase()) {
                return false;
            }
            true
        });
        for c in &mut self.candidates {
            c.label = c.label.trim().to_string();
            c.prompt = c.prompt.trim().to_string();
        }
        self
    }
}

/// A small, opinionated starter vocabulary. Users can edit it freely.
pub fn default_candidates() -> Vec<AutoTagCandidate> {
    let pairs: &[(&str, &str)] = &[
        ("风景", "a landscape, scenery, nature panorama"),
        ("海滩", "a beach, seaside, ocean shore"),
        ("山脉", "mountains, mountain landscape, peaks"),
        ("建筑", "architecture, a building"),
        ("人物", "a person, people, portrait"),
        ("宠物", "a pet, a dog or a cat, animal"),
        ("美食", "food, a meal, dish, cuisine"),
        ("夜景", "night scene, city at night, night sky"),
        ("日落", "sunset, golden hour sky"),
        ("城市", "a city, urban skyline, downtown"),
        ("植物", "plants, flowers, greenery, nature close-up"),
        ("天空", "sky, clouds, blue sky"),
        ("街道", "a street, road, alley"),
        ("室内", "indoor, interior room"),
        ("截图", "a screenshot, computer screen capture"),
        ("文字", "a document, text on screen"),
    ];
    pairs
        .iter()
        .map(|(label, prompt)| AutoTagCandidate {
            label: label.to_string(),
            prompt: prompt.to_string(),
        })
        .collect()
}

pub fn load(db: &Database) -> AutoTagSettings {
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
        .and_then(|text| serde_json::from_str::<AutoTagSettings>(&text).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save(db: &Database, settings: &AutoTagSettings) -> Result<AutoTagSettings, MediaMindError> {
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
    fn sanitize_drops_empty_and_duplicate_labels() {
        let s = AutoTagSettings {
            enabled: true,
            candidates: vec![
                AutoTagCandidate {
                    label: " 风景 ".to_string(),
                    prompt: "landscape".to_string(),
                },
                AutoTagCandidate {
                    label: "风景".to_string(),
                    prompt: "x".to_string(),
                },
                AutoTagCandidate {
                    label: "  ".to_string(),
                    prompt: "y".to_string(),
                },
            ],
            min_score: 5.0,
            max_tags: 0,
        }
        .sanitized();
        assert_eq!(s.candidates.len(), 1);
        assert_eq!(s.candidates[0].label, "风景");
        assert_eq!(s.min_score, 0.6);
        assert_eq!(s.max_tags, 1);
    }
}
