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

/// One labeled query and the assets a human considers relevant.
#[derive(Debug, Clone)]
pub struct EvalCase {
    pub query: String,
    pub relevant: Vec<i64>,
}

/// Full metric set for a labeled run.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalReport {
    pub queries: usize,
    pub recall_at_10: f64,
    pub recall_at_20: f64,
    /// Mean reciprocal rank of the first relevant hit.
    pub mrr: f64,
    /// nDCG@10 with binary relevance.
    pub ndcg_at_10: f64,
}

/// Reciprocal rank of the first relevant id, or 0 when nothing matched.
pub fn reciprocal_rank(ranked: &[i64], relevant: &[i64]) -> f64 {
    match ranked
        .iter()
        .position(|id| relevant.contains(id))
        .map(|i| i as f64 + 1.0)
    {
        Some(rank) => 1.0 / rank,
        None => 0.0,
    }
}

/// nDCG@K with binary relevance; the ideal ordering is all relevant ids first.
pub fn ndcg_at_k(ranked: &[i64], relevant: &[i64], k: usize) -> f64 {
    if relevant.is_empty() || k == 0 {
        return 0.0;
    }

    let dcg: f64 = ranked
        .iter()
        .take(k)
        .enumerate()
        .filter(|(_, id)| relevant.contains(id))
        .map(|(i, _)| 1.0 / (i as f64 + 2.0).log2())
        .sum();

    let ideal_hits = relevant.len().min(k);
    let idcg: f64 = (0..ideal_hits).map(|i| 1.0 / (i as f64 + 2.0).log2()).sum();

    if idcg == 0.0 {
        0.0
    } else {
        dcg / idcg
    }
}

/// Run a full evaluation: `ranked_per_case` must be aligned with `cases`.
pub fn evaluate_full(cases: &[EvalCase], ranked_per_case: &[Vec<i64>]) -> EvalReport {
    if cases.is_empty() || cases.len() != ranked_per_case.len() {
        return EvalReport {
            queries: 0,
            recall_at_10: 0.0,
            recall_at_20: 0.0,
            mrr: 0.0,
            ndcg_at_10: 0.0,
        };
    }

    let mut r10 = 0.0;
    let mut r20 = 0.0;
    let mut mrr = 0.0;
    let mut ndcg = 0.0;

    for (case, ranked) in cases.iter().zip(ranked_per_case) {
        r10 += recall_at_k(ranked, &case.relevant, 10);
        r20 += recall_at_k(ranked, &case.relevant, 20);
        mrr += reciprocal_rank(ranked, &case.relevant);
        ndcg += ndcg_at_k(ranked, &case.relevant, 10);
    }

    let n = cases.len() as f64;
    EvalReport {
        queries: cases.len(),
        recall_at_10: r10 / n,
        recall_at_20: r20 / n,
        mrr: mrr / n,
        ndcg_at_10: ndcg / n,
    }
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

    #[test]
    fn reciprocal_rank_uses_first_hit_position() {
        assert!((reciprocal_rank(&[9, 4, 7], &[7]) - 1.0 / 3.0).abs() < 1e-9);
        assert_eq!(reciprocal_rank(&[9, 4], &[7]), 0.0);
        assert!((reciprocal_rank(&[7], &[7]) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn ndcg_rewards_early_hits() {
        // A hit at rank 1 must score strictly higher than the same hit at rank 3.
        let early = ndcg_at_k(&[1, 8, 9], &[1], 10);
        let late = ndcg_at_k(&[8, 9, 1], &[1], 10);
        assert!(early > late);
        assert!((early - 1.0).abs() < 1e-9);
    }

    #[test]
    fn ndcg_is_normalized_by_relevant_count() {
        // Two relevant ids, both found in order -> perfect score.
        assert!((ndcg_at_k(&[1, 2, 3], &[1, 2], 10) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn evaluate_full_aggregates_aligned_cases() {
        let cases = vec![
            EvalCase {
                query: "海边日落".into(),
                relevant: vec![1],
            },
            EvalCase {
                query: "孩子在草地奔跑".into(),
                relevant: vec![99],
            },
        ];
        let ranked = vec![vec![1, 2, 3], vec![3, 4, 5]];
        let report = evaluate_full(&cases, &ranked);
        assert_eq!(report.queries, 2);
        assert!((report.recall_at_10 - 0.5).abs() < 1e-9);
        assert!((report.mrr - 0.5).abs() < 1e-9);
    }

    #[test]
    fn evaluate_full_rejects_misaligned_input() {
        let cases = vec![EvalCase {
            query: "x".into(),
            relevant: vec![1],
        }];
        assert_eq!(evaluate_full(&cases, &[]).queries, 0);
    }
}
