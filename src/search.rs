use std::collections::{HashMap, HashSet};

use crate::encoder::{SemanticIndex, StaticEncoder};
use crate::graph::DependencyGraph;
use crate::ranking::{
    apply_query_boost, boost_multi_chunk_files, penalties::rerank_traced, resolve_alpha,
};
use crate::sparse::SparseIndex;
use crate::tokens::{query_keywords, tokenize};
use crate::trace::Trace;
use crate::types::{Chunk, MatchLine, SearchResult};

const RRF_K: f64 = 60.0;
const MIN_SCORE_RATIO: f64 = 0.12;

fn rrf_scores(scores: &HashMap<usize, f64>) -> HashMap<usize, f64> {
    if scores.is_empty() {
        return HashMap::new();
    }
    let mut ranked: Vec<(usize, f64)> = scores.iter().map(|(&k, &v)| (k, v)).collect();
    // HashMap iteration order must not decide which tied document gets the higher rank.
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked
        .iter()
        .enumerate()
        .map(|(rank, &(idx, _))| (idx, 1.0 / (RRF_K + rank as f64 + 1.0)))
        .collect()
}

#[test]
fn reciprocal_ranks_are_stable_for_single_and_tied_documents() {
    let first = 1.0 / (RRF_K + 1.0);
    assert_eq!(rrf_scores(&HashMap::from([(7, 0.5)]))[&7], first);
    let tied = rrf_scores(&HashMap::from([(7, 0.5), (3, 0.5)]));
    assert_eq!(tied[&3], first);
    assert_eq!(tied[&7], 1.0 / (RRF_K + 2.0));
}

fn selector_to_mask(selector: Option<&[usize]>, size: usize) -> Option<Vec<bool>> {
    let indices = selector?;
    let mut mask = vec![false; size];
    for &idx in indices {
        if idx < size {
            mask[idx] = true;
        }
    }
    Some(mask)
}

fn find_match_lines(chunk: &Chunk, query: &str) -> Vec<MatchLine> {
    let keywords = query_keywords(query);
    if keywords.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for (i, line) in chunk.content.lines().enumerate() {
        // Match on code-token boundaries, not substring, so "handle" does not hit "handler".
        let line_tokens: HashSet<String> = tokenize(line).into_iter().collect();
        if keywords.iter().any(|kw| line_tokens.contains(kw)) {
            matches.push(MatchLine {
                line: chunk.start_line + i,
                content: line.trim().to_string(),
            });
        }
    }
    matches
}

fn boost_sibling_chunks(
    scores: &mut HashMap<usize, f64>,
    chunks: &[Chunk],
    file_mapping: &HashMap<String, Vec<usize>>,
    query: &str,
    selector_mask: Option<&[bool]>,
) {
    let keywords = query_keywords(query);
    if keywords.is_empty() {
        return;
    }

    // Snapshot the seed files before expanding; newly inserted siblings cannot seed files.
    let matched_files: HashSet<&str> = scores
        .keys()
        .map(|&idx| chunks[idx].file_path.as_str())
        .collect();
    for path in matched_files {
        let Some(indices) = file_mapping.get(path) else {
            continue;
        };
        let matches: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&idx| selector_mask.is_none_or(|mask| mask[idx]))
            .filter_map(|idx| {
                let words: HashSet<String> = tokenize(&chunks[idx].content).into_iter().collect();
                let count = keywords.iter().filter(|kw| words.contains(*kw)).count();
                if count == 0 {
                    return None;
                }
                // Multiple words in one declared identifier are stronger evidence
                // than the same words scattered through imports and call sites.
                let named = count >= 2
                    && chunks[idx].content.lines().any(|line| {
                        let Some(name) = crate::outline::definition_name(line) else {
                            return false;
                        };
                        crate::tokens::split_identifier(name)
                            .iter()
                            .filter(|word| keywords.contains(*word))
                            .take(2)
                            .count()
                            == 2
                    });
                Some((idx, count, named))
            })
            .collect();
        let file_score = matches
            .iter()
            .map(|(idx, _, _)| scores.get(idx).copied().unwrap_or(0.001))
            .fold(0.0, f64::max);
        for (idx, count, named) in matches {
            let score = scores
                .entry(idx)
                .and_modify(|score| *score *= 1.0 + 0.3 * count as f64)
                .or_insert(file_score * (0.8 + 0.2 * count as f64));
            if named {
                *score = score.max(file_score * (1.0 + 0.3 * count as f64));
            }
        }
    }
}

fn filter_low_scores(results: Vec<SearchResult>) -> Vec<SearchResult> {
    if results.len() <= 1 {
        return results;
    }
    let top_score = results[0].score;
    if top_score <= 0.0 {
        return Vec::new();
    }
    let min = top_score * MIN_SCORE_RATIO;
    results.into_iter().filter(|r| r.score >= min).collect()
}

fn boost_from_graph(
    scores: &mut HashMap<usize, f64>,
    chunks: &[Chunk],
    file_mapping: &HashMap<String, Vec<usize>>,
    graph: &DependencyGraph,
    selector_mask: Option<&[bool]>,
) {
    if scores.is_empty() {
        return;
    }
    let max_score = scores.values().cloned().fold(f64::NEG_INFINITY, f64::max);
    if max_score <= 0.0 {
        return;
    }

    let mut top_files: Vec<(&str, f64)> = Vec::new();
    for (&idx, &score) in scores.iter() {
        let fp = chunks[idx].file_path.as_str();
        if score >= max_score * 0.5 {
            top_files.push((fp, score));
        }
    }

    let boost = max_score * 0.3;
    let mut additions: HashMap<usize, f64> = HashMap::new();
    for (top_fp, _) in &top_files {
        let dependencies = graph
            .deps(top_fp)
            .into_iter()
            .flat_map(|node| node.depends_on.iter().map(|path| (path.as_str(), 0.5)));
        let dependents = graph.dependents(top_fp).into_iter().map(|path| (path, 0.3));
        for (path, scale) in dependencies.chain(dependents) {
            let Some(indices) = file_mapping.get(path) else {
                continue;
            };
            let eligible: Vec<_> = indices
                .iter()
                .copied()
                .filter(|&idx| selector_mask.is_none_or(|mask| mask[idx]))
                .collect();
            // Prefer the strongest retrieved chunk; otherwise use a production definition,
            // not an imports-only preamble. Index breaks all ties deterministically.
            let existing = eligible
                .iter()
                .copied()
                .filter(|idx| scores.contains_key(idx))
                .min_by(|a, b| scores[b].total_cmp(&scores[a]).then(a.cmp(b)));
            let primary = existing.or_else(|| {
                eligible
                    .iter()
                    .copied()
                    .filter(|&idx| {
                        !chunks[idx].is_test
                            && graph.deps(path).is_some_and(|node| {
                                node.symbols.iter().any(|symbol| {
                                    symbol.line >= chunks[idx].start_line
                                        && symbol.line <= chunks[idx].end_line
                                })
                            })
                    })
                    .min_by_key(|&idx| (chunks[idx].start_line, idx))
            });
            if let Some(idx) = primary {
                let value = additions.entry(idx).or_insert(0.0);
                *value = value.max(boost * scale);
            }
        }
    }
    for (idx, score) in additions {
        scores.entry(idx).or_insert(score);
    }
}

pub fn search_sparse(
    query: &str,
    sparse_index: &SparseIndex,
    chunks: &[Chunk],
    top_k: usize,
    selector: Option<&[usize]>,
) -> Vec<SearchResult> {
    let mask = selector_to_mask(selector, chunks.len());
    let scores = sparse_index.get_scores(query, mask.as_deref());

    let mut indexed: Vec<(usize, f64)> = scores
        .iter()
        .enumerate()
        .filter(|(_, &s)| s > 0.0)
        .map(|(i, &s)| (i, s as f64))
        .collect();
    indexed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    indexed.truncate(top_k);

    let results: Vec<SearchResult> = indexed
        .into_iter()
        .map(|(idx, score)| {
            let match_lines = find_match_lines(&chunks[idx], query);
            SearchResult {
                chunk: chunks[idx].clone(),
                score,
                match_lines,
            }
        })
        .collect();

    filter_low_scores(results)
}

#[allow(clippy::too_many_arguments)]
pub fn search_hybrid(
    query: &str,
    encoder: &StaticEncoder,
    semantic_index: &SemanticIndex,
    sparse_index: &SparseIndex,
    chunks: &[Chunk],
    top_k: usize,
    alpha: Option<f64>,
    selector: Option<&[usize]>,
    graph: Option<&DependencyGraph>,
    file_mapping: &HashMap<String, Vec<usize>>,
) -> Vec<SearchResult> {
    let alpha_weight = resolve_alpha(query, alpha);
    // Use the default retrieval pool for smaller views of the same ranking.
    let candidate_count = top_k.max(10).saturating_mul(5);

    let query_embedding = match encoder.encode_single(query) {
        Ok(e) => e,
        Err(_) => {
            return search_sparse(query, sparse_index, chunks, top_k, selector);
        }
    };
    let path = std::env::var_os("THEMBLE_TRACE_PATH")
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from);
    let mut trace = path
        .as_ref()
        .map(|_| Trace::new(query, top_k, alpha_weight, candidate_count, chunks));
    let semantic_results = semantic_index.query(
        &query_embedding,
        if trace.is_some() {
            usize::MAX
        } else {
            candidate_count
        },
        selector,
    );
    let selector_mask = selector_to_mask(selector, chunks.len());
    let raw_scores = sparse_index.get_scores(query, selector_mask.as_deref());
    let results = rank_channels(
        query,
        chunks,
        top_k,
        alpha_weight,
        candidate_count,
        selector_mask.as_deref(),
        graph,
        file_mapping,
        &semantic_results,
        &raw_scores,
        &mut trace,
    );
    if let (Some(t), Some(path)) = (trace, path) {
        if let Err(e) = t.append(&path) {
            eprintln!("cannot append search trace {}: {e}", path.display());
        }
    }
    results
}

#[allow(clippy::too_many_arguments)]
fn rank_channels(
    query: &str,
    chunks: &[Chunk],
    top_k: usize,
    alpha_weight: f64,
    candidate_count: usize,
    selector_mask: Option<&[bool]>,
    graph: Option<&DependencyGraph>,
    file_mapping: &HashMap<String, Vec<usize>>,
    semantic_results: &[(usize, f32)],
    raw_scores: &[f32],
    trace: &mut Option<Trace<'_>>,
) -> Vec<SearchResult> {
    let semantic_scores = semantic_results
        .iter()
        .take(candidate_count)
        .map(|&(idx, dist)| (idx, (1.0 - dist) as f64))
        .collect();
    let mut indexed: Vec<(usize, f64)> = raw_scores
        .iter()
        .enumerate()
        .filter(|(_, &s)| s > 0.0)
        .map(|(i, &s)| (i, s as f64))
        .collect();
    indexed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let bm25_scores = indexed.iter().take(candidate_count).copied().collect();
    let norm_semantic = rrf_scores(&semantic_scores);
    let norm_bm25 = rrf_scores(&bm25_scores);
    if let Some(t) = trace {
        t.semantic(semantic_results, &norm_semantic);
        t.sparse(&indexed, &norm_bm25);
    }
    drop(indexed);

    let all_indices: std::collections::HashSet<usize> = norm_semantic
        .keys()
        .chain(norm_bm25.keys())
        .cloned()
        .collect();
    let mut combined: HashMap<usize, f64> = HashMap::new();
    for idx in all_indices {
        if selector_mask.as_ref().is_some_and(|mask| !mask[idx]) {
            continue;
        }
        let sem = norm_semantic.get(&idx).copied().unwrap_or(0.0);
        let bm = norm_bm25.get(&idx).copied().unwrap_or(0.0);
        combined.insert(idx, alpha_weight * sem + (1.0 - alpha_weight) * bm);
    }

    Trace::snapshot(trace, "fusion", &combined);
    boost_multi_chunk_files(&mut combined, chunks);
    Trace::snapshot(trace, "file", &combined);
    apply_query_boost(&mut combined, query, chunks, selector_mask);
    Trace::snapshot(trace, "query", &combined);
    boost_sibling_chunks(&mut combined, chunks, file_mapping, query, selector_mask);

    Trace::snapshot(trace, "sibling", &combined);
    if let Some(g) = graph {
        boost_from_graph(&mut combined, chunks, file_mapping, g, selector_mask);
    }

    Trace::snapshot(trace, "graph", &combined);
    let ranked = rerank_traced(&combined, chunks, top_k, alpha_weight < 1.0, query, trace);
    if let Some(t) = trace {
        t.ordered("top_k", ranked.iter().copied());
    }

    let results: Vec<SearchResult> = ranked
        .iter()
        .copied()
        .map(|(idx, score)| {
            let match_lines = find_match_lines(&chunks[idx], query);
            SearchResult {
                chunk: chunks[idx].clone(),
                score,
                match_lines,
            }
        })
        .collect();

    let results = filter_low_scores(results);
    // The score threshold retains a prefix of the descending ranking.
    if let Some(t) = trace {
        t.ordered("filter", ranked.into_iter().take(results.len()));
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(content: &str, path: &str, line: usize) -> Chunk {
        Chunk::new(content.into(), path.into(), line, line, Some("rust".into()))
    }

    #[test]
    fn trace_tracks_cutoff_reentry_saturation_and_filter_without_changing_hits() {
        let mut chunks: Vec<_> = (1..=51)
            .map(|line| chunk("other", "seed.rs", line))
            .collect();
        chunks[50].content = "// needle".into();
        let mapping = HashMap::from([("seed.rs".into(), (0..51).collect())]);
        let semantic: Vec<_> = (0..51).map(|id| (id, 0.25)).collect();
        let run = |trace: &mut Option<Trace<'_>>, n| {
            rank_channels(
                "needle",
                &chunks,
                10,
                0.5,
                50,
                None,
                None,
                &mapping,
                &semantic[..n],
                &[1.0; 51],
                trace,
            )
        };
        let plain = run(&mut None, 50);
        let mut sink = Some(Trace::new("needle", 10, 0.5, 50, &chunks));
        let traced = run(&mut sink, 51);
        assert_eq!(
            serde_json::to_value(&plain).unwrap(),
            serde_json::to_value(&traced).unwrap()
        );
        let doc = serde_json::to_value(sink.unwrap()).unwrap();
        for channel in ["semantic", "sparse"] {
            let rows = &doc[channel];
            assert_eq!(rows[0]["contribution"], 0.5 / 61.0);
            assert_eq!(rows[50]["id"], 50);
            assert_eq!(rows[50]["rank"], 51);
            assert_eq!(rows[50]["contribution"], 0.0);
        }
        let stages = doc["stages"].as_array().unwrap();
        let rows = |name: &str| {
            stages.iter().find(|s| s["name"] == name).unwrap()["rows"]
                .as_array()
                .unwrap()
        };
        assert!(!rows("query").iter().any(|r| r["id"] == 50));
        assert!(rows("sibling").iter().any(|r| r["id"] == 50));
        assert_eq!(rows("saturation").len(), 51);
        assert_eq!(
            rows("saturation")[1]["score"],
            rows("rerank")[1]["score"].as_f64().unwrap() * 0.5
        );
        assert_eq!(rows("top_k").len(), 10);
        assert!(traced.len() < 10);
        assert_eq!(rows("filter"), &rows("top_k")[..traced.len()]);
        for (row, hit) in rows("filter").iter().zip(traced) {
            assert_eq!(chunks[row["id"].as_u64().unwrap() as usize], hit.chunk);
        }
    }

    #[test]
    fn sibling_expansion_is_scoped_tokenized_and_masked() {
        let chunks = vec![
            chunk("fn needle() {}", "seed.rs", 1),
            chunk("fn needle_helper() {}", "seed.rs", 2),
            chunk("fn needleish() {}", "seed.rs", 3),
            chunk("fn needle() {}", "other.rs", 1),
        ];
        let mapping = HashMap::from([
            ("seed.rs".into(), vec![0, 1, 2]),
            ("other.rs".into(), vec![3]),
        ]);
        for (mask, expected) in [
            (None, vec![0, 1]),
            (Some(vec![true, false, true, true]), vec![0]),
        ] {
            let mut scores = HashMap::from([(0, 1.0)]);
            boost_sibling_chunks(&mut scores, &chunks, &mapping, "needle", mask.as_deref());
            let mut actual: Vec<_> = scores.keys().copied().collect();
            actual.sort_unstable();
            assert_eq!(actual, expected);
        }
        assert_eq!(selector_to_mask(Some(&[]), 4), Some(vec![false; 4]));
        assert_eq!(
            selector_to_mask(Some(&[1, 3]), 4),
            Some(vec![false, true, false, true])
        );
    }

    #[test]
    fn graph_expansion_selects_eligible_primary_definitions_in_both_directions() {
        for reverse in [false, true] {
            let mut graph = DependencyGraph::new();
            graph.add_file(
                "src/seed.rs",
                if reverse {
                    "pub struct Seed;"
                } else {
                    "use crate::neighbor::Target; pub struct Seed;"
                },
                "rust",
            );
            graph.add_file("src/neighbor.rs", if reverse { "use crate::seed::Seed;\nfn test_target() {}\npub struct Target;\nfn alternate() {}" } else { "use std::io;\nfn test_target() {}\npub struct Target;\nfn alternate() {}" }, "rust");
            graph.resolve_dependencies();
            let mut test_chunk = chunk("fn test_target() {}", "src/neighbor.rs", 2);
            test_chunk.is_test = true;
            let chunks = vec![
                chunk("pub struct Seed;", "src/seed.rs", 1),
                chunk("use std::io;", "src/neighbor.rs", 1),
                test_chunk,
                chunk("pub struct Target;", "src/neighbor.rs", 3),
                chunk("fn alternate() {}", "src/neighbor.rs", 4),
            ];
            let mapping = HashMap::from([
                ("src/seed.rs".into(), vec![0]),
                ("src/neighbor.rs".into(), vec![1, 2, 3, 4]),
            ]);
            for mask in [None, Some(vec![true, true, true, true, false])] {
                let mut scores = HashMap::from([(0, 1.0)]);
                boost_from_graph(&mut scores, &chunks, &mapping, &graph, mask.as_deref());
                assert_eq!(scores.len(), 2);
                assert!((scores[&3] - if reverse { 0.09 } else { 0.15 }).abs() < 1e-12);
            }
            let mut scores = HashMap::from([(0, 1.0)]);
            boost_from_graph(
                &mut scores,
                &chunks,
                &mapping,
                &graph,
                Some(&[true, true, true, false, false]),
            );
            assert_eq!(scores, HashMap::from([(0, 1.0)]));
            let mut scores = HashMap::from([(0, 1.0), (4, 0.1)]);
            boost_from_graph(&mut scores, &chunks, &mapping, &graph, None);
            assert_eq!(scores, HashMap::from([(0, 1.0), (4, 0.1)]));
        }
    }
}
