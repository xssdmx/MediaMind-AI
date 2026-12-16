//! Zero-shot CLIP auto-tagging.
//!
//! Image vectors are already produced during indexing and stored in
//! `media_embedding`, so tagging needs no extra per-file inference: embed the
//! candidate prompts once, then score every stored image vector by cosine
//! similarity and keep the top-k above a threshold. Runs fully offline and
//! never touches the source files.

use crate::ai::embedding::{cosine_similarity, EmbeddingGenerator, MODEL_ID};
use crate::ai::model::{default_model_dir, ModelManager};
use crate::ai::tag_settings::{AutoTagCandidate, AutoTagSettings};
use crate::db::database::Database;
use crate::db::repository::{deserialize_vector, TagRepository};
use crate::error::MediaMindError;
use std::collections::HashMap;
use std::sync::Arc;

pub struct TaggingReport {
    /// Assets actually processed in this run.
    pub processed: i64,
    /// Assets that received at least one AI tag.
    pub tagged: i64,
    /// Total assets that have at least one stored image vector.
    pub available_vectors: i64,
}

/// Pure scoring: for one asset (one or more vectors, e.g. video keyframes),
/// pick each candidate's best score across the vectors, then keep the top-k
/// above `min_score`. Returns the winning labels, highest score first.
pub fn score_asset(
    image_vectors: &[Vec<f32>],
    candidates: &[(String, Vec<f32>)],
    min_score: f32,
    max_tags: usize,
) -> Vec<String> {
    if image_vectors.is_empty() || candidates.is_empty() {
        return Vec::new();
    }
    let mut best: HashMap<usize, f32> = HashMap::new();
    for vector in image_vectors {
        if vector.is_empty() {
            continue;
        }
        for (index, (_label, candidate)) in candidates.iter().enumerate() {
            let score = cosine_similarity(vector, candidate);
            best.entry(index)
                .and_modify(|current| {
                    if score > *current {
                        *current = score;
                    }
                })
                .or_insert(score);
        }
    }

    let mut ranked: Vec<(usize, f32)> = best
        .into_iter()
        .filter(|(_, score)| *score >= min_score)
        .collect();
    // Highest score first; equal scores fall back to candidate order so the
    // result never depends on HashMap iteration order.
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    if max_tags > 0 {
        ranked.truncate(max_tags);
    }
    ranked
        .into_iter()
        .map(|(index, _)| candidates[index].0.clone())
        .collect()
}

/// Embed each candidate prompt once, returning `(label, normalized vector)`.
pub fn embed_candidates(
    candidates: &[AutoTagCandidate],
) -> Result<Vec<(String, Vec<f32>)>, MediaMindError> {
    let generator = EmbeddingGenerator::new(Arc::new(ModelManager::new(&default_model_dir())));
    if !generator.can_generate_text_embeddings() {
        return Err(MediaMindError::Inference(
            "Text embedding model not available. Install the AI models in Settings first."
                .to_string(),
        ));
    }
    let mut embedded = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let prompt = candidate.prompt.trim();
        let text = if prompt.is_empty() {
            &candidate.label
        } else {
            prompt
        };
        let vector = generator.generate_text_embedding(text)?;
        if !vector.is_empty() {
            embedded.push((candidate.label.clone(), vector));
        }
    }
    Ok(embedded)
}

/// Score and write AI tags for the whole library in one pass.
///
/// `force` re-tags every asset (and clears previous AI tags first); otherwise
/// only assets without any AI tag are touched. `progress` receives 0..100.
pub fn run_auto_tagging<F: Fn(f64)>(
    db: &Database,
    settings: &AutoTagSettings,
    force: bool,
    progress: F,
) -> Result<TaggingReport, MediaMindError> {
    let candidate_vectors = embed_candidates(&settings.candidates)?;
    if candidate_vectors.is_empty() {
        return Ok(TaggingReport {
            processed: 0,
            tagged: 0,
            available_vectors: 0,
        });
    }

    let repo = TagRepository::new(db);
    if force {
        repo.clear_auto()?;
    }
    let skip: std::collections::HashSet<i64> = if force {
        std::collections::HashSet::new()
    } else {
        repo.auto_tagged_asset_ids()?
    };

    // Load every stored vector for the model, ordered by asset so a video's
    // keyframes group together.
    let rows: Vec<(i64, Vec<u8>)> = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT asset_id, vector FROM media_embedding
              WHERE model_id = ?1 ORDER BY asset_id",
        )?;
        let collected = stmt
            .query_map(rusqlite::params![MODEL_ID], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(collected)
    })?;

    let mut groups: Vec<(i64, Vec<Vec<f32>>)> = Vec::new();
    for (asset_id, bytes) in rows {
        if let Some(last) = groups.last_mut() {
            if last.0 == asset_id {
                last.1.push(deserialize_vector(&bytes));
                continue;
            }
        }
        groups.push((asset_id, vec![deserialize_vector(&bytes)]));
    }

    let total = groups.len() as f64;
    let mut processed = 0i64;
    let mut tagged = 0i64;
    for (index, (asset_id, vectors)) in groups.iter().enumerate() {
        if !force && skip.contains(asset_id) {
            continue;
        }
        let labels = score_asset(
            vectors,
            &candidate_vectors,
            settings.min_score,
            settings.max_tags as usize,
        );
        repo.replace_auto(*asset_id, &labels)?;
        if !labels.is_empty() {
            tagged += 1;
        }
        processed += 1;
        if index % 25 == 0 {
            progress(if total > 0.0 {
                (index as f64 / total) * 100.0
            } else {
                100.0
            });
        }
    }
    progress(100.0);

    Ok(TaggingReport {
        processed,
        tagged,
        available_vectors: groups.len() as i64,
    })
}

/// Re-tag a single asset (used by the "regenerate" button in the detail panel).
pub fn retag_asset(
    db: &Database,
    asset_id: i64,
    settings: &AutoTagSettings,
) -> Result<i64, MediaMindError> {
    let candidate_vectors = embed_candidates(&settings.candidates)?;
    let vectors: Vec<Vec<f32>> = db.with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT vector FROM media_embedding WHERE model_id = ?1 AND asset_id = ?2")?;
        let collected = stmt
            .query_map(rusqlite::params![MODEL_ID, asset_id], |row| {
                row.get::<_, Vec<u8>>(0)
                    .map(|bytes| deserialize_vector(&bytes))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(collected)
    })?;
    let labels = score_asset(
        &vectors,
        &candidate_vectors,
        settings.min_score,
        settings.max_tags as usize,
    );
    TagRepository::new(db).replace_auto(asset_id, &labels)?;
    Ok(labels.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Candidates must be unit vectors: `cosine_similarity` is a plain dot
    /// product because real CLIP outputs are L2-normalized already.
    const DIAG: f32 = std::f32::consts::FRAC_1_SQRT_2;

    fn candidates() -> Vec<(String, Vec<f32>)> {
        vec![
            ("beach".to_string(), vec![1.0, 0.0]),
            ("mountain".to_string(), vec![0.0, 1.0]),
            ("food".to_string(), vec![DIAG, DIAG]),
        ]
    }

    #[test]
    fn picks_top_above_threshold() {
        let vectors = vec![vec![0.9939, 0.1104]]; // unit vector near beach
        let labels = score_asset(&vectors, &candidates(), 0.5, 5);
        // beach 0.994 > food 0.781 > mountain 0.110
        assert_eq!(labels, vec!["beach", "food"]);
    }

    #[test]
    fn best_vector_across_keyframes_wins() {
        // First frame matches mountain, second matches beach.
        let vectors = vec![vec![0.1104, 0.9939], vec![1.0, 0.0]];
        let labels = score_asset(&vectors, &candidates(), 0.5, 1);
        assert_eq!(labels, vec!["beach"]);
    }

    #[test]
    fn empty_input_returns_nothing() {
        assert!(score_asset(&[], &candidates(), 0.0, 5).is_empty());
        assert!(score_asset(&[vec![1.0, 0.0]], &[], 0.0, 5).is_empty());
    }

    #[test]
    fn threshold_filters_weak_matches() {
        let vectors = vec![vec![DIAG, DIAG]];
        // cosine to food = 1.0, to beach / mountain = 0.707
        let labels = score_asset(&vectors, &candidates(), 0.8, 5);
        assert_eq!(labels, vec!["food"]);
    }
}
