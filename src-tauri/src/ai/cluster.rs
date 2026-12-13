//! Density-based clustering (DBSCAN) over face embeddings.
//!
//! Faces are grouped purely by visual similarity within the local library —
//! no external identity database is involved.
//!
//! Performance: face counts in the tens of thousands make a naive O(n²) DBSCAN
//! (recomputing cosine norms on every pair) take minutes on a single thread.
//! Two optimisations bring it down to seconds:
//!   1. Vectors are L2-normalised up front, so cosine distance collapses to
//!      `1 - dot(a, b)` — no per-pair norm recomputation.
//!   2. The all-pairs neighbour search is parallelised with rayon across the
//!      available cores; only the cluster-expansion bookkeeping stays serial.

use std::collections::VecDeque;

use rayon::prelude::*;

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

/// Cosine distance for *already L2-normalised* vectors: `1 - dot(a, b)`.
/// Vectors are normalised once in `dbscan`, so the hot path skips the norm.
#[inline]
fn cosine_distance_normalised(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    (1.0 - dot).clamp(0.0, 2.0)
}

fn l2_normalize(v: &mut [f32]) {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in v.iter_mut() {
            *x /= norm;
        }
    }
}

/// Cluster normalized face embeddings. `ids[i]` is the database id of
/// `vectors[i]`. Frames belong to the returned clusters; noise is dropped.
///
/// The input vectors are normalised in place.
pub fn dbscan(ids: &[i64], vectors: &mut [Vec<f32>], config: ClusterConfig) -> Vec<Vec<i64>> {
    assert_eq!(ids.len(), vectors.len(), "ids and vectors must align");
    let n = vectors.len();
    if n < config.min_samples {
        return Vec::new();
    }

    // 1. Normalise every vector once so cosine distance = 1 - dot.
    vectors.iter_mut().for_each(|v| l2_normalize(v));

    // 2. Precompute neighbour lists in parallel. With eps ≈ 0.4 each face has
    //    few neighbours, so the total memory is O(n) rather than O(n²).
    let neighbours: Vec<Vec<usize>> = (0..n)
        .into_par_iter()
        .map(|point| {
            let target = &vectors[point];
            let mut nb = Vec::new();
            for (index, candidate) in vectors.iter().enumerate() {
                if cosine_distance_normalised(target, candidate) <= config.eps {
                    nb.push(index);
                }
            }
            nb
        })
        .collect();

    // 3. Standard DBSCAN expansion over the precomputed neighbour graph.
    let mut labels = vec![UNVISITED; n];
    let mut clusters: Vec<Vec<usize>> = Vec::new();

    for point in 0..n {
        if labels[point] != UNVISITED {
            continue;
        }
        let point_neighbours = &neighbours[point];
        if point_neighbours.len() < config.min_samples {
            labels[point] = NOISE;
            continue;
        }

        let cluster_id = clusters.len();
        clusters.push(Vec::new());
        labels[point] = cluster_id;

        let mut seeds: VecDeque<usize> = point_neighbours
            .iter()
            .copied()
            .filter(|&p| p != point)
            .collect();
        while let Some(candidate) = seeds.pop_front() {
            if labels[candidate] == NOISE {
                labels[candidate] = cluster_id;
            }
            if labels[candidate] != UNVISITED {
                continue;
            }
            labels[candidate] = cluster_id;

            let candidate_neighbours = &neighbours[candidate];
            if candidate_neighbours.len() >= config.min_samples {
                for &neighbour in candidate_neighbours {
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
        l2_normalize(&mut v);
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
        let mut vectors = vec![a, b, c, d, noise];
        let mut clusters = dbscan(&ids, &mut vectors, ClusterConfig::default());
        clusters.sort();

        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0], vec![1, 2]);
        assert_eq!(clusters[1], vec![3, 4]);
    }

    #[test]
    fn singleton_is_noise() {
        let ids = vec![1];
        let mut vectors = vec![unit(vec![1.0, 0.0])];
        assert!(dbscan(&ids, &mut vectors, ClusterConfig::default()).is_empty());
    }
}
