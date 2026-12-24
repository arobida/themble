//! Diagnostic snapshots. IDs index `chunks` within one query only. Consecutive
//! stages encode insertions/removals by membership, not by a zero score.
use crate::types::Chunk;
use serde::Serialize;
use std::{collections::HashMap, fs::OpenOptions, io::Write, path::Path};

#[derive(Serialize)]
struct Span<'a> {
    id: usize,
    path: &'a str,
    start_line: usize,
    end_line: usize,
}

#[derive(Serialize, Debug, PartialEq)]
struct Row {
    id: usize,
    rank: usize,
    score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    contribution: Option<f64>,
}

fn rows(items: impl Iterator<Item = (usize, f64)>) -> Vec<Row> {
    items
        .enumerate()
        .map(|(i, (id, score))| Row {
            id,
            rank: i + 1,
            score,
            contribution: None,
        })
        .collect()
}

fn channel(
    items: impl Iterator<Item = (usize, f64)>,
    rrf: &HashMap<usize, f64>,
    weight: f64,
) -> Vec<Row> {
    let mut out = rows(items);
    for row in &mut out {
        row.contribution = Some(weight * rrf.get(&row.id).copied().unwrap_or_default());
    }
    out
}

#[derive(Serialize)]
struct Stage {
    name: &'static str,
    max_score: Option<f64>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
pub(crate) struct Trace<'a> {
    query: &'a str,
    k: usize,
    alpha: f64,
    cutoff: usize,
    chunks: Vec<Span<'a>>,
    semantic: Vec<Row>,
    sparse: Vec<Row>,
    stages: Vec<Stage>,
}

impl<'a> Trace<'a> {
    pub fn new(query: &'a str, k: usize, alpha: f64, cutoff: usize, chunks: &'a [Chunk]) -> Self {
        let chunks = chunks
            .iter()
            .enumerate()
            .map(|(id, c)| Span {
                id,
                path: &c.file_path,
                start_line: c.start_line,
                end_line: c.end_line,
            })
            .collect();
        Self {
            query,
            k,
            alpha,
            cutoff,
            chunks,
            semantic: vec![],
            sparse: vec![],
            stages: vec![],
        }
    }
    pub fn semantic(&mut self, items: &[(usize, f32)], rrf: &HashMap<usize, f64>) {
        self.semantic = channel(
            items.iter().map(|&(id, d)| (id, (1.0 - d) as f64)),
            rrf,
            self.alpha,
        );
    }
    pub fn sparse(&mut self, items: &[(usize, f64)], rrf: &HashMap<usize, f64>) {
        self.sparse = channel(items.iter().copied(), rrf, 1.0 - self.alpha);
    }
    pub fn ordered(&mut self, name: &'static str, items: impl Iterator<Item = (usize, f64)>) {
        let rows = rows(items);
        self.stages.push(Stage {
            name,
            max_score: rows.first().map(|r| r.score),
            rows,
        });
    }
    pub fn snapshot(trace: &mut Option<Self>, name: &'static str, scores: &HashMap<usize, f64>) {
        if let Some(t) = trace {
            let mut sorted: Vec<_> = scores.iter().map(|(&id, &score)| (id, score)).collect();
            sorted.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            t.ordered(name, sorted.into_iter());
        }
    }
    pub fn append(&self, path: &Path) -> std::io::Result<()> {
        let mut bytes = serde_json::to_vec(self)?;
        bytes.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?
            .write_all(&bytes)
    }
}
