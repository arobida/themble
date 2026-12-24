use std::collections::HashMap;
use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;

use crate::trace::Trace;
use crate::types::Chunk;

static TEST_FILE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?:^|/)",
        r"(?:",
        r"test_[^/]*\.py",
        r"|[^/]*_test\.py",
        r"|[^/]*_test\.go",
        r"|[^/]*Tests?\.java",
        r"|[^/]*Test\.php",
        r"|[^/]*_spec\.rb",
        r"|[^/]*_test\.rb",
        r"|[^/]*\.test\.[jt]sx?",
        r"|[^/]*\.spec\.[jt]sx?",
        r"|[^/]*Tests?\.kt",
        r"|[^/]*Spec\.kt",
        r"|[^/]*Tests?\.swift",
        r"|[^/]*Spec\.swift",
        r"|[^/]*Tests?\.cs",
        r"|test_[^/]*\.cpp",
        r"|[^/]*_test\.cpp",
        r"|test_[^/]*\.c",
        r"|[^/]*_test\.c",
        r"|[^/]*Spec\.scala",
        r"|[^/]*Suite\.scala",
        r"|[^/]*Test\.scala",
        r"|[^/]*_test\.dart",
        r"|test_[^/]*\.dart",
        r"|[^/]*_spec\.lua",
        r"|[^/]*_test\.lua",
        r"|test_[^/]*\.lua",
        r"|test_helpers?[^/]*\.\w+",
        r")$",
    ))
    .unwrap()
});

static TEST_DIR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|/)(?:tests?|__tests__|spec|testing)(?:/|$)").unwrap());

static COMPAT_DIR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|/)(?:compat|_compat|legacy)(?:/|$)").unwrap());

static EXAMPLES_DIR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|/)(?:_?examples?|docs?_src)(?:/|$)").unwrap());

static TYPE_DEFS_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\.d\.ts$").unwrap());

const STRONG_PENALTY: f64 = 0.3;
const MODERATE_PENALTY: f64 = 0.5;
const MILD_PENALTY: f64 = 0.7;

const REEXPORT_FILENAMES: &[&str] = &["__init__.py", "package-info.java"];

const FILE_SATURATION_THRESHOLD: usize = 1;
const FILE_SATURATION_DECAY: f64 = 0.5;

pub fn rerank_topk(
    scores: &HashMap<usize, f64>,
    chunks: &[Chunk],
    top_k: usize,
    penalise_paths: bool,
    query: &str,
) -> Vec<(usize, f64)> {
    rerank_traced(scores, chunks, top_k, penalise_paths, query, &mut None)
}

pub(crate) fn rerank_traced(
    scores: &HashMap<usize, f64>,
    chunks: &[Chunk],
    top_k: usize,
    penalise_paths: bool,
    query: &str,
    trace: &mut Option<Trace<'_>>,
) -> Vec<(usize, f64)> {
    let explicit_test_intent = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| {
            [
                "test", "tests", "testing", "spec", "assert", "fixture", "mock",
            ]
            .contains(&word)
        });
    let mut penalty_cache: HashMap<&str, f64> = HashMap::new();
    let mut penalised: Vec<(usize, f64)> = Vec::with_capacity(scores.len());

    for (&idx, &score) in scores {
        let penalty = if penalise_paths {
            let fp = chunks[idx].file_path.as_str();
            *penalty_cache
                .entry(fp)
                .or_insert_with(|| file_path_penalty(fp))
        } else {
            1.0
        };
        let test_penalty = if chunks[idx].is_test && !explicit_test_intent {
            STRONG_PENALTY
        } else {
            1.0
        };
        penalised.push((idx, score * penalty * test_penalty));
    }

    penalised.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    if let Some(t) = trace {
        t.ordered("rerank", penalised.iter().copied());
    }
    let mut file_selected: HashMap<&str, usize> = HashMap::new();
    let mut selected: Vec<(f64, usize)> = Vec::new();
    let mut min_selected = f64::INFINITY;

    // Only diagnostics score the tail beyond the early exit. Keep the actual
    // selection boundary to avoid changing results even for negative scores.
    let mut stopped = None;
    for &(idx, pen_score) in &penalised {
        if stopped.is_none() && selected.len() >= top_k && pen_score <= min_selected {
            if trace.is_none() {
                break;
            }
            stopped = Some(selected.len());
        }

        let fp = chunks[idx].file_path.as_str();
        let already = *file_selected.get(fp).unwrap_or(&0);
        let mut eff_score = pen_score;

        if already >= FILE_SATURATION_THRESHOLD {
            let excess = (already - FILE_SATURATION_THRESHOLD + 1) as i32;
            eff_score *= FILE_SATURATION_DECAY.powi(excess);
        }

        selected.push((eff_score, idx));
        *file_selected.entry(fp).or_default() += 1;

        if stopped.is_none() && selected.len() >= top_k {
            min_selected = selected
                .iter()
                .map(|(s, _)| *s)
                .fold(f64::INFINITY, f64::min);
        }
    }

    if let Some(t) = trace {
        let mut full = selected.clone();
        full.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        t.ordered(
            "saturation",
            full.into_iter().map(|(score, id)| (id, score)),
        );
        if let Some(end) = stopped {
            selected.truncate(end);
        }
    }
    selected.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    selected
        .into_iter()
        .take(top_k)
        .map(|(score, idx)| (idx, score))
        .collect()
}

fn file_path_penalty(file_path: &str) -> f64 {
    let normalised = file_path.replace('\\', "/");
    let mut penalty = 1.0;

    if TEST_FILE_RE.is_match(&normalised) || TEST_DIR_RE.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    if let Some(name) = Path::new(file_path).file_name().and_then(|n| n.to_str()) {
        if REEXPORT_FILENAMES.contains(&name) {
            penalty *= MODERATE_PENALTY;
        }
    }
    if COMPAT_DIR_RE.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    if EXAMPLES_DIR_RE.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    if TYPE_DEFS_RE.is_match(&normalised) {
        penalty *= MILD_PENALTY;
    }

    penalty
}

#[cfg(test)]
mod inline_test_penalty_tests {
    use super::*;

    #[test]
    fn penalizes_inline_tests_unless_query_requests_tests() {
        let production = Chunk::new(
            "fn run() {}".into(),
            "src/lib.rs".into(),
            1,
            1,
            Some("rust".into()),
        );
        let mut test = production.clone();
        test.content = "fn test_run() {}".into();
        test.is_test = true;
        let chunks = vec![production, test];
        let scores = HashMap::from([(0, 1.0), (1, 1.0)]);
        let normal = rerank_topk(&scores, &chunks, 2, false, "run");
        assert_eq!(normal[0].0, 0);
        assert!(normal[1].1 < normal[0].1);
        let explicit = rerank_topk(&scores, &chunks, 2, false, "test run");
        // The second hit still receives the independent same-file discount.
        assert_eq!(normal[1].1, explicit[1].1 * STRONG_PENALTY);
    }
}
