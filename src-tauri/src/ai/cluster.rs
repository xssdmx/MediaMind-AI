//! Density-based clustering (DBSCAN) over face embeddings.
//!
//! Faces are grouped purely by visual similarity within the local library —
//! no external identity database is involved. The implementation is a plain
//! O(n²) DBSCAN: each point's neighbourhood is computed at most once, so no
//! distance matrix is ever materialised and memory stays O(n).

use std::collections::VecDeque;

/// Clustering parameters. `eps` is a cosine-distance threshold: two faces are
/// neighbours when `1 - cos(a, b) <= eps`.
#[derive(Debug, Clone, Copy)]
pub struct ClusterConfig {
    pub eps: f32,
    pub min_samples: usize,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        // 0.4 cosine distance ≈ 0.6 cosine similarity, a well-tested cutoff for
        // ArcFace-style embeddings. Singletons stay unclustered on purpose so a
        // one-off false positive does not become a "person".
        Self {
            eps: 0.4,
            min_samples: 2,
        }
    }
}

const UNVISITED: usize = usize::MAX;
const NOISE: usize = usize::MAX - 1;

fn cosine_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 2.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 2.0;
    }
    (1.0 - dot / (norm_a * norm_b)).clamp(0.0, 2.0)
}

fn region_query(vectors: &[Vec<f32>], point: usize, eps: f32) -> Vec<usize> {
    let mut neighbours = Vec::new();
    let target = &vectors[point];
    for (index, candidate) in vectors.iter().enumerate() {
        if cosine_distance(target, candidate) <= eps {
            neighbours.push(index);
        }
    }
    neighbours
}

/// Cluster normalized face embeddings. `ids[i]` is the database id of
/// `vectors[i]`. Frames belong to the returned clusters; noise is dropped.
pub fn dbscan(ids: &[i64], vectors: &[Vec<f32>], config: ClusterConfig) -> Vec<Vec<i64>> {
    assert_eq!(ids.len(), vectors.len(), "ids and vectors must align");
    let n = vectors.len();
    if n < config.min_samples {
        return Vec::new();
    }

    let mut labels = vec![UNVISITED; n];
    let mut clusters: Vec<Vec<usize>> = Vec::new();

    for point in 0..n {
        if labels[point] != UNVISITED {
            continue;
        }
        let neighbours = region_query(vectors, point, config.eps);
        if neighbours.len() < config.min_samples {
            labels[point] = NOISE;
            continue;
        }

        let cluster_id = clusters.len();
        clusters.push(Vec::new());
        labels[point] = cluster_id;

        let mut seeds: VecDeque<usize> = neighbours.into_iter().filter(|&p| p != point).collect();
        while let Some(candidate) = seeds.pop_front() {
            if labels[candidate] == NOISE {
                labels[candidate] = cluster_id;
            }
            if labels[candidate] != UNVISITED {
                continue;
            }
            labels[candidate] = cluster_id;

            let candidate_neighbours = region_query(vectors, candidate, config.eps);
            if candidate_neighbours.len() >= config.min_samples {
                for neighbour in candidate_neighbours {
                    if labels[neighbour] == UNVISITED || labels[neighbour] == NOISE {
                        seeds.push_back(neighbour);
                    }
                }
            }
        }
    }

    let mut result: Vec<Vec<i64>> = vec![Vec::new(); clusters.len()];
    for (index, &label) in labels.iter().enumerate() {
        if label != UNVISITED && label != NOISE {
            result[label].push(ids[index]);
        }
    }
    result.retain(|cluster| cluster.len() >= config.min_samples);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(mut v: Vec<f32>) -> Vec<f32> {
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        for x in &mut v {
            *x /= norm;
        }
        v
    }

    #[test]
    fn groups_similar_vectors_and_drops_noise() {
        let a = unit(vec![1.0, 0.0, 0.0, 0.0]);
        let b = unit(vec![0.98, 0.02, 0.0, 0.0]);
        let c = unit(vec![0.0, 1.0, 0.0, 0.0]);
        let d = unit(vec![0.0, 0.97, 0.03, 0.0]);
        let noise = unit(vec![0.0, 0.0, 0.7, 0.7]);

        let ids = vec![1, 2, 3, 4, 5];
        let vectors = vec![a, b, c, d, noise];
        let mut clusters = dbscan(&ids, &vectors, ClusterConfig::default());
        clusters.sort();

        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0], vec![1, 2]);
        assert_eq!(clusters[1], vec![3, 4]);
    }

    #[test]
    fn singleton_is_noise() {
        let ids = vec![1];
        let vectors = vec![unit(vec![1.0, 0.0])];
        assert!(dbscan(&ids, &vectors, ClusterConfig::default()).is_empty());
    }
}
