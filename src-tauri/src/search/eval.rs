//! Offline search-quality evaluation.
//!
//! A fixed labeled set (query -> relevant asset ids) is the only way to know
//! whether search actually works. Fixtures are JSON written by a maintainer:
//!
//! ```json
//! [
//!   { "query": "海边日落", "relevant": [12, 44, 91] },
//!   { "query": "孩子在草地奔跑", "relevant": [7] }
//! ]
//! ```
//!
//! The runner is intentionally decoupled from the DB/inference stack: it takes
//! already-ranked id lists so it can be reused once a real model exists.

/// Aggregated recall metrics over a labeled set.
#[derive(Debug, Clone, PartialEq)]
pub struct RecallReport {
    pub queries: usize,
    pub recall_at_10: f64,
    pub recall_at_20: f64,
}

/// Recall@K: fraction of relevant ids found in the top-K ranked ids.
pub fn recall_at_k(ranked: &[i64], relevant: &[i64], k: usize) -> f64 {
    if relevant.is_empty() {
        return 0.0;
    }
    let top = &ranked[..ranked.len().min(k)];
    let hits = top.iter().filter(|id| relevant.contains(id)).count();
    hits as f64 / relevant.len() as f64
}

/// Average Recall@10 and Recall@20 across cases.
///
/// Each case is `(ranked_ids, relevant_ids)`. Targets from the acceptance plan:
/// Recall@10 >= 0.80 and Recall@20 >= 0.90 on the curated set.
pub fn evaluate(cases: &[(Vec<i64>, Vec<i64>)]) -> RecallReport {
    if cases.is_empty() {
        return RecallReport {
            queries: 0,
            recall_at_10: 0.0,
            recall_at_20: 0.0,
        };
    }

    let mut r10 = 0.0;
    let mut r20 = 0.0;
    for (ranked, relevant) in cases {
        r10 += recall_at_k(ranked, relevant, 10);
        r20 += recall_at_k(ranked, relevant, 20);
    }
    let n = cases.len() as f64;

    RecallReport {
        queries: cases.len(),
        recall_at_10: r10 / n,
        recall_at_20: r20 / n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recall_counts_hits_in_top_k() {
        let ranked = vec![5, 1, 9, 3];
        // relevant 3 is at rank 4 -> not in top 3, in top 4.
        assert!((recall_at_k(&ranked, &[3], 3) - 0.0).abs() < 1e-9);
        assert!((recall_at_k(&ranked, &[3], 4) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn recall_is_fraction_of_relevant_found() {
        let ranked = vec![1, 2, 3, 4];
        // Two of three relevant are within top 2.
        assert!((recall_at_k(&ranked, &[1, 2, 99], 2) - (2.0 / 3.0)).abs() < 1e-9);
    }

    #[test]
    fn evaluate_averages_cases() {
        let cases = vec![(vec![1, 2], vec![1]), (vec![3, 4], vec![99])];
        let report = evaluate(&cases);
        assert_eq!(report.queries, 2);
        assert!((report.recall_at_10 - 0.5).abs() < 1e-9);
        assert!((report.recall_at_20 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn empty_relevant_scores_zero() {
        assert_eq!(recall_at_k(&[1, 2, 3], &[], 10), 0.0);
    }
}
