//! `eval` — offline search-quality runner for MediaMind AI.
//!
//! Two modes:
//!
//! ```text
//! # Bootstrap a labeled set from the local library (synthetic, needs review):
//! cargo run --bin eval -- --generate --out fixtures/search-eval.zh.json
//!
//! # Score the current engine against a labeled set:
//! cargo run --bin eval -- --dataset fixtures/search-eval.zh.json
//! ```
//!
//! The dataset is a JSON array of `{ "query": "...", "relevant": [ids] }`.
//! Output is JSON on stdout so runs can be diffed between commits.

use mediamind_ai_lib::ai::model::{default_model_dir, ModelManager};
use mediamind_ai_lib::db::database::Database;
use mediamind_ai_lib::db::repository::{MediaAssetRepository, TagRepository};
use mediamind_ai_lib::search::eval::{evaluate_full, EvalCase};
use mediamind_ai_lib::search::hybrid::{parse_query, HybridSearchEngine, SearchQuery};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

const DEFAULT_LIMIT: i64 = 50;

struct Args {
    db: Option<PathBuf>,
    dataset: PathBuf,
    generate: bool,
    limit: i64,
    top_k: i64,
    seed_count: usize,
    explain: Option<String>,
    rank: Option<PathBuf>,
    diag: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        db: None,
        dataset: PathBuf::from("fixtures/search-eval.zh.json"),
        generate: false,
        limit: DEFAULT_LIMIT,
        top_k: 20,
        seed_count: 60,
        explain: None,
        rank: None,
        diag: false,
    };

    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| -> Result<String, String> {
            it.next().ok_or_else(|| format!("{name} requires a value"))
        };
        match flag.as_str() {
            "--db" => args.db = Some(PathBuf::from(value("--db")?)),
            "--dataset" => args.dataset = PathBuf::from(value("--dataset")?),
            "--out" => args.dataset = PathBuf::from(value("--out")?),
            "--generate" => args.generate = true,
            "--explain" => args.explain = Some(value("--explain")?),
            "--rank" => args.rank = Some(PathBuf::from(value("--rank")?)),
            "--diag" => args.diag = true,
            "--limit" => {
                args.limit = value("--limit")?
                    .parse()
                    .map_err(|e| format!("invalid --limit: {e}"))?
            }
            "--top-k" => {
                args.top_k = value("--top-k")?
                    .parse()
                    .map_err(|e| format!("invalid --top-k: {e}"))?
            }
            "--seed-count" => {
                args.seed_count = value("--seed-count")?
                    .parse()
                    .map_err(|e| format!("invalid --seed-count: {e}"))?
            }
            "-h" | "--help" => {
                println!(
                    "usage: eval [--db PATH] [--dataset PATH] [--limit N] [--top-k N]\n\
                     \x20      eval --generate [--out PATH] [--seed-count N]\n\
                     \x20      eval --explain TEXT\n\
                     \x20      eval --rank QUERIES.txt\n\
                     \x20      eval --diag"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }

    Ok(args)
}

fn default_db_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MediaMind-AI")
        .join("mediamind.db")
}

/// Tokens that carry no retrieval signal: unique IDs, hashes, and file
/// extensions. Keeping them in the seed set inflates recall because a hash is
/// guaranteed to hit exactly one file.
fn is_noise_token(token: &str) -> bool {
    const EXTENSION_NOISE: [&str; 12] = [
        "jpeg",
        "jpg",
        "png",
        "pdf",
        "mp4",
        "mov",
        "webp",
        "heic",
        "gif",
        "image",
        "screenshot",
        "screen",
    ];

    let lower = token.to_ascii_lowercase();
    if EXTENSION_NOISE.contains(&lower.as_str()) {
        return true;
    }

    // Long hex strings (md5/sha/uuid fragments) and long digit runs (timestamps,
    // snowflake IDs) match one file by construction.
    if token.len() >= 12 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }
    if token.len() >= 6 && token.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }

    false
}

/// Split a filename stem into searchable tokens: ASCII words plus CJK runs.
fn tokens_from_stem(stem: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cjk = String::new();
    let mut ascii = String::new();

    let flush = |cjk: &mut String, ascii: &mut String, tokens: &mut Vec<String>| {
        if cjk.chars().count() >= 2 {
            tokens.push(cjk.clone());
        }
        cjk.clear();
        if ascii.chars().count() >= 3 {
            tokens.push(ascii.clone());
        }
        ascii.clear();
    };

    for ch in stem.chars() {
        if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
            if !ascii.is_empty() {
                flush(&mut cjk, &mut ascii, &mut tokens);
            }
            cjk.push(ch);
        } else if ch.is_ascii_alphanumeric() {
            if !cjk.is_empty() {
                flush(&mut cjk, &mut ascii, &mut tokens);
            }
            ascii.push(ch.to_ascii_lowercase());
        } else {
            flush(&mut cjk, &mut ascii, &mut tokens);
        }
    }
    flush(&mut cjk, &mut ascii, &mut tokens);

    tokens
}

/// Synthesize a labeled set from asset filenames and tags.
///
/// This is a *bootstrap* set: queries are derived from metadata the indexer
/// already read, so it measures whether the engine can find an asset from its
/// own filename/tag vocabulary. It is deliberately biased toward easy cases
/// and must be reviewed by a human before it is used as a quality gate.
fn generate_seed(db: &Database, count: usize) -> Result<Vec<EvalCase>, String> {
    let assets = MediaAssetRepository::new(db)
        .list(None, None, 4000, 0)
        .map_err(|e| format!("list assets: {e}"))?;

    if assets.is_empty() {
        return Err("library has no assets — scan a folder first".into());
    }

    let ids: Vec<i64> = assets.iter().filter_map(|a| a.id).collect();
    let tag_map = TagRepository::new(db)
        .names_by_assets(&ids)
        .map_err(|e| format!("load tags: {e}"))?;

    let mut cases = Vec::new();
    let mut seen = HashSet::new();

    for asset in &assets {
        let Some(id) = asset.id else { continue };

        let stem = asset
            .filename
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(&asset.filename);

        let mut candidates = tokens_from_stem(stem);
        if let Some(tags) = tag_map.get(&id) {
            candidates.extend(tags.iter().cloned());
        }
        candidates.retain(|t| t.chars().count() >= 2 && !is_noise_token(t));

        // Longest token first: it is the most specific thing to search for.
        candidates.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));

        for token in candidates {
            if cases.len() >= count {
                break;
            }
            if !seen.insert(token.clone()) {
                continue;
            }
            cases.push(EvalCase {
                query: token,
                relevant: vec![id],
            });
        }

        if cases.len() >= count {
            break;
        }
    }

    if cases.is_empty() {
        return Err("could not derive any query from filenames/tags".into());
    }
    Ok(cases)
}

fn load_cases(path: &std::path::Path) -> Result<Vec<EvalCase>, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let parsed: Vec<serde_json::Value> =
        serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", path.display()))?;

    let mut cases = Vec::new();
    for entry in parsed {
        let Some(query) = entry.get("query").and_then(|v| v.as_str()) else {
            continue;
        };
        let relevant: Vec<i64> = entry
            .get("relevant")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        if relevant.is_empty() {
            continue;
        }
        cases.push(EvalCase {
            query: query.to_string(),
            relevant,
        });
    }
    Ok(cases)
}

/// Inspect a single query: what the parser produced, which rows the database
/// would match on a raw LIKE, and what the engine actually ranked.
fn explain(
    db_path: &std::path::Path,
    engine: &HybridSearchEngine,
    text: &str,
) -> Result<(), String> {
    let parsed = parse_query(text);
    println!("query: {text:?}");
    println!("  keywords: {:?}", parsed.keywords);
    println!("  filters:  {:?}", parsed.filters);
    println!("  semantic: {:?}", parsed.semantic_text);

    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let like = format!("%{text}%");
    let mut stmt = conn
        .prepare(
            "SELECT id, filename, status FROM media_asset \
             WHERE filename LIKE ?1 OR relative_path LIKE ?1 LIMIT 10",
        )
        .map_err(|e| format!("probe prepare: {e}"))?;
    let rows = stmt
        .query_map([&like], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| format!("probe: {e}"))?;

    println!("  raw LIKE hits:");
    for row in rows {
        let (id, filename, status) = row.map_err(|e| format!("probe row: {e}"))?;
        println!("    #{id} [{status}] {filename}");
    }

    let mut query = SearchQuery::new(text.to_string());
    query.limit = 10;
    let results = engine.search(&query).map_err(|e| format!("search: {e}"))?;
    println!("  engine results: {}", results.len());
    for r in &results {
        println!(
            "    {:.4} #{:<6} {:?}{}",
            r.score,
            r.asset_id,
            r.match_type,
            r.frame_timestamp_ms
                .map(|t| format!(" @{t}ms"))
                .unwrap_or_default()
        );
    }

    Ok(())
}

/// Human ranking review: read one query per line and print the engine's top-10
/// with filenames, so the user can judge quality without an annotated gold set.
fn rank_queries(
    db_path: &std::path::Path,
    engine: &HybridSearchEngine,
    queries_file: &std::path::Path,
) -> Result<(), String> {
    let raw = std::fs::read_to_string(queries_file)
        .map_err(|e| format!("read {}: {e}", queries_file.display()))?;
    let queries: Vec<String> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(ToString::to_string)
        .collect();
    if queries.is_empty() {
        return Err(format!("{} has no queries", queries_file.display()));
    }

    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;

    for (i, q) in queries.iter().enumerate() {
        if i > 0 {
            println!();
        }
        println!("### {q}");

        let mut query = SearchQuery::new(q.clone());
        query.limit = 10;
        let results = engine
            .search(&query)
            .map_err(|e| format!("search {q:?}: {e}"))?;
        if results.is_empty() {
            println!("  (no results)");
            continue;
        }

        let ids: Vec<i64> = results.iter().map(|r| r.asset_id).collect();
        let mut names = std::collections::HashMap::new();
        {
            let placeholders: Vec<&str> = std::iter::repeat("?").take(ids.len()).collect();
            let sql = format!(
                "SELECT id, filename FROM media_asset WHERE id IN ({})",
                placeholders.join(",")
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("filename lookup: {e}"))?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(ids.iter()), |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| format!("filename lookup: {e}"))?;
            for row in rows {
                let (id, name) = row.map_err(|e| format!("row: {e}"))?;
                names.insert(id, name);
            }
        }

        for (rank, r) in results.iter().enumerate() {
            let name = names.get(&r.asset_id).map(String::as_str).unwrap_or("?");
            println!(
                "  {:>2}. {:.3} {:<10} {name}",
                rank + 1,
                r.score,
                format!("{:?}", r.match_type)
            );
        }
    }

    Ok(())
}

/// Diagnose why semantic search is or is not running: build feature, model
/// files, runtime state, a probe embedding, and the row counts that semantic
/// scoring actually reads.
fn diagnose(db_path: &std::path::Path) -> Result<(), String> {
    println!("compiled_with_ai: {}", cfg!(feature = "ai"));

    let model_dir = mediamind_ai_lib::ai::model::default_model_dir();
    println!("model_dir: {}", model_dir.display());
    for name in [
        "clip_vit_b32_image.onnx",
        "clip_vit_b32_text.onnx",
        "tokenizer.json",
    ] {
        let path = model_dir.join(name);
        match std::fs::metadata(&path) {
            Ok(m) => println!("  {name}: {} bytes", m.len()),
            Err(_) => println!("  {name}: MISSING"),
        }
    }

    let (state, error) = mediamind_ai_lib::ai::runtime::current_state(&model_dir);
    println!("runtime_state: {}", state.as_str());
    if let Some(e) = error {
        println!("runtime_error: {e}");
    }

    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;

    #[cfg(feature = "ai")]
    {
        use mediamind_ai_lib::ai::embedding::EmbeddingGenerator;
        use mediamind_ai_lib::db::repository::{cosine_similarity, deserialize_vector};
        use std::sync::Arc;

        let manager = Arc::new(ModelManager::new(&model_dir));
        let generator = EmbeddingGenerator::new(manager);
        println!(
            "can_generate_text_embeddings: {}",
            generator.can_generate_text_embeddings()
        );
        println!(
            "can_generate_image_embeddings: {}",
            generator.can_generate_image_embeddings()
        );

        let probe = "海边日落";
        match generator.generate_text_embedding(probe) {
            Ok(v) => {
                let norm = v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
                println!(
                    "probe_text_embedding: ok, dim {} l2_norm {:.4}",
                    v.len(),
                    norm
                );

                // Raw cross-modal similarity, before any floor or blending.
                // If the stored vectors came from a different export than the
                // text encoder, these collapse towards zero and every query
                // looks empty even though the pipeline reports healthy.
                let mut stmt = conn
                    .prepare(
                        "SELECT e.asset_id, e.vector, a.filename \
                         FROM media_embedding e JOIN media_asset a ON a.id = e.asset_id",
                    )
                    .map_err(|e| format!("cosine prepare: {e}"))?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, String>(2)?,
                        ))
                    })
                    .map_err(|e| format!("cosine query: {e}"))?;

                let mut scored: Vec<(f64, i64, String)> = Vec::new();
                for row in rows.flatten() {
                    let (id, bytes, name) = row;
                    let vector = deserialize_vector(&bytes);
                    if vector.len() == v.len() {
                        scored.push((cosine_similarity(&v, &vector), id, name));
                    }
                }
                scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                let mean = if scored.is_empty() {
                    0.0
                } else {
                    scored.iter().map(|s| s.0).sum::<f64>() / scored.len() as f64
                };
                println!(
                    "cosine_comparable: {}  best: {:.4}  mean: {:.4}  worst: {:.4}",
                    scored.len(),
                    scored.first().map(|s| s.0).unwrap_or(0.0),
                    mean,
                    scored.last().map(|s| s.0).unwrap_or(0.0)
                );
                println!("cosine_top5 for {probe:?}:");
                for (score, id, name) in scored.iter().take(5) {
                    println!("  {score:.4} #{id} {name}");
                }
            }
            Err(e) => println!("probe_text_embedding: ERROR {e}"),
        }
    }
    #[cfg(not(feature = "ai"))]
    println!("can_generate_text_embeddings: false (ai feature disabled)");
    let count = |sql: &str| -> String {
        conn.query_row(sql, [], |r| r.get::<_, i64>(0))
            .map(|n| n.to_string())
            .unwrap_or_else(|e| format!("error: {e}"))
    };
    println!(
        "assets_active: {}",
        count("SELECT COUNT(*) FROM media_asset WHERE status = 'active'")
    );
    println!(
        "embeddings_total: {}",
        count("SELECT COUNT(*) FROM media_embedding")
    );
    println!(
        "embeddings_distinct_assets: {}",
        count("SELECT COUNT(DISTINCT asset_id) FROM media_embedding")
    );
    println!(
        "embeddings_distinct_models: {}",
        count("SELECT COUNT(DISTINCT model_id) FROM media_embedding")
    );
    println!(
        "embeddings_with_frame: {}",
        count("SELECT COUNT(*) FROM media_embedding WHERE frame_id IS NOT NULL")
    );
    // A length mismatch between stored vectors and the current text encoder
    // silently drops every comparison, so surface it directly.
    println!(
        "sample_vector_bytes: {}",
        count("SELECT LENGTH(vector) FROM media_embedding LIMIT 1")
    );
    let model_ids: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT DISTINCT model_id FROM media_embedding")
            .map_err(|e| format!("model_id query: {e}"))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("model_id rows: {e}"))?;
        rows.filter_map(Result::ok).collect()
    };
    println!("embedding_model_ids: {model_ids:?}");
    println!(
        "tasks_by_status: {}",
        count("SELECT COUNT(*) FROM media_task WHERE status IN ('pending', 'running', 'paused')")
    );

    Ok(())
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };

    let db_path = args.db.clone().unwrap_or_else(default_db_path);
    if !db_path.exists() {
        eprintln!(
            "error: database not found at {} (use --db to point at another library)",
            db_path.display()
        );
        std::process::exit(2);
    }

    let db = match Database::new(&db_path.to_string_lossy()) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("error: open database: {e}");
            std::process::exit(2);
        }
    };

    if args.diag {
        if let Err(e) = diagnose(&db_path) {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
        return;
    }

    if let Some(text) = args.explain.clone() {
        let engine = HybridSearchEngine::new(db, Arc::new(ModelManager::new(&default_model_dir())));
        if let Err(e) = explain(&db_path, &engine, &text) {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
        return;
    }

    if let Some(path) = args.rank.clone() {
        let engine = HybridSearchEngine::new(db, Arc::new(ModelManager::new(&default_model_dir())));
        if let Err(e) = rank_queries(&db_path, &engine, &path) {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
        return;
    }

    if args.generate {
        let cases = match generate_seed(&db, args.seed_count) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(2);
            }
        };

        if let Some(parent) = args.dataset.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(
            &cases
                .iter()
                .map(|c| serde_json::json!({ "query": c.query, "relevant": c.relevant }))
                .collect::<Vec<_>>(),
        )
        .expect("serialize dataset");
        if let Err(e) = std::fs::write(&args.dataset, json + "\n") {
            eprintln!("error: write {}: {e}", args.dataset.display());
            std::process::exit(2);
        }

        println!(
            "wrote {} queries to {}",
            cases.len(),
            args.dataset.display()
        );
        return;
    }

    let cases = match load_cases(&args.dataset) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    if cases.is_empty() {
        eprintln!("error: dataset has no usable cases");
        std::process::exit(2);
    }

    let engine = HybridSearchEngine::new(db, Arc::new(ModelManager::new(&default_model_dir())));

    let mut ranked_per_case = Vec::with_capacity(cases.len());
    let mut per_query = Vec::with_capacity(cases.len());
    let mut failures = Vec::new();

    for case in &cases {
        let mut query = SearchQuery::new(case.query.clone());
        query.limit = args.limit;

        match engine.search(&query) {
            Ok(results) => {
                let ranked: Vec<i64> = results
                    .iter()
                    .take(args.top_k as usize)
                    .map(|r| r.asset_id)
                    .collect();
                let first_rank = ranked
                    .iter()
                    .position(|id| case.relevant.contains(id))
                    .map(|i| i as i64 + 1);

                if first_rank.is_none() {
                    failures.push(case.query.clone());
                }
                per_query.push(serde_json::json!({
                    "query": case.query,
                    "first_hit_rank": first_rank,
                    "returned": ranked.len(),
                }));
                ranked_per_case.push(ranked);
            }
            Err(e) => {
                failures.push(case.query.clone());
                per_query.push(serde_json::json!({
                    "query": case.query,
                    "error": e.to_string(),
                }));
                ranked_per_case.push(Vec::new());
            }
        }
    }

    let report = evaluate_full(&cases, &ranked_per_case);
    let output = serde_json::json!({
        "queries": report.queries,
        "recall_at_10": report.recall_at_10,
        "recall_at_20": report.recall_at_20,
        "mrr": report.mrr,
        "ndcg_at_10": report.ndcg_at_10,
        "misses": failures.len(),
        "dataset": args.dataset.display().to_string(),
        "database": db_path.display().to_string(),
        "per_query": per_query,
    });

    println!(
        "{}",
        serde_json::to_string_pretty(&output).expect("serialize report")
    );

    if report.queries > 0 && report.ndcg_at_10 == 0.0 {
        std::process::exit(1);
    }
}
