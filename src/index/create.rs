use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use super::cache::{documents, Cache, Parsed, Snapshot};
use crate::chunking::chunk_source;
use crate::encoder::{SemanticIndex, StaticEncoder};
use crate::file_walker::{filter_extensions, grammar_id, language_for_path, try_walk_files};
use crate::graph::DependencyGraph;
use crate::sparse::SparseIndex;
use crate::types::Chunk;
use anyhow::{bail, Context, Result};
use ndarray::Array2;

const MAX_FILE_BYTES: u64 = 1_000_000;

fn enrich_for_sparse(chunk: &Chunk) -> String {
    let path = Path::new(&chunk.file_path);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let dir_parts: Vec<&str> = path
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| {
                    let s = c.as_os_str().to_str()?;
                    if s == "." || s == "/" {
                        None
                    } else {
                        Some(s)
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let dir_text: String = dir_parts
        .iter()
        .rev()
        .take(3)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    format!("{} {stem} {stem} {dir_text}", chunk.content)
}

pub fn create_index_from_path(
    path: &Path,
    encoder: &StaticEncoder,
    extensions: Option<&HashSet<String>>,
    ignore: Option<&HashSet<String>>,
    include_text_files: bool,
    display_root: &Path,
) -> Result<(SparseIndex, SemanticIndex, Vec<Chunk>, DependencyGraph)> {
    let (chunks, graph, (sparse, dense)) = refresh(
        path,
        display_root,
        extensions,
        ignore,
        include_text_files,
        true,
        |chunks, snapshot| encode(chunks, snapshot, encoder),
    )?;
    Ok((sparse, dense, chunks, graph))
}

pub(super) fn encode(
    chunks: &[Chunk],
    snapshot: &mut Snapshot,
    encoder: &StaticEncoder,
) -> Result<Stage<(SparseIndex, SemanticIndex)>> {
    if chunks.is_empty() {
        bail!("No supported files found");
    }
    let dim = encoder.embedding_dim();
    snapshot
        .dense
        .rows
        .retain(|_, row| row.len() == dim && row.iter().all(|x| x.is_finite()));
    let texts: Vec<_> = chunks.iter().map(|c| c.content.clone()).collect();
    let (rows, dense, dense_dirty) = documents(
        &mut snapshot.dense,
        encoder.fingerprint(),
        &texts,
        |batch| {
            Ok(encoder
                .encode_batch(batch)?
                .outer_iter()
                .map(|row| row.to_vec())
                .collect())
        },
    )?;
    let embeddings =
        Array2::from_shape_vec((chunks.len(), dim), rows.into_iter().flatten().collect())?;
    let model = SparseIndex::load_model()?;
    snapshot.sparse.rows.retain(|_, row| {
        row.iter()
            .all(|&(token, weight)| token < model.dim() && weight.is_finite())
    });
    let texts: Vec<_> = chunks.iter().map(enrich_for_sparse).collect();
    let (docs, sparse, sparse_dirty) = documents(
        &mut snapshot.sparse,
        SparseIndex::model_fingerprint(),
        &texts,
        |batch| SparseIndex::encode_documents(&model, batch),
    )?;
    Ok(Stage {
        result: (
            SparseIndex::from_documents(model, &docs),
            SemanticIndex::new(embeddings),
        ),
        dense,
        sparse,
        dirty: dense_dirty || sparse_dirty,
    })
}

#[derive(Default)]
pub(super) struct Stage<T> {
    result: T,
    dense: usize,
    sparse: usize,
    dirty: bool,
}

fn read_source(path: &Path) -> Result<Option<String>> {
    for _ in 0..3 {
        let before = path.metadata()?;
        if before.len() > MAX_FILE_BYTES {
            return Ok(None);
        }
        let bytes = fs::read(path)?;
        let after = path.metadata()?;
        if bytes.len() as u64 == before.len()
            && after.len() == before.len()
            && before.modified().ok() == after.modified().ok()
        {
            // Non-UTF8 input is ineligible, just as in the original text walker.
            return Ok(String::from_utf8(bytes).ok());
        }
    }
    bail!("file changed repeatedly while indexing {}", path.display())
}

pub(super) fn refresh<T>(
    root: &Path,
    display_root: &Path,
    extensions: Option<&HashSet<String>>,
    ignore: Option<&HashSet<String>>,
    include_text_files: bool,
    local: bool,
    finish: impl FnOnce(&[Chunk], &mut Snapshot) -> Result<Stage<T>>,
) -> Result<(Vec<Chunk>, DependencyGraph, T)> {
    let started = std::env::var_os("THEMBLE_CACHE_STATS").map(|_| std::time::Instant::now());
    let extensions = filter_extensions(extensions, include_text_files);
    let cache = if local {
        match Cache::open(root, &extensions, ignore, include_text_files) {
            Ok(c) => Some(c),
            Err(e) => {
                log::warn!("index cache disabled: {e}");
                None
            }
        }
    } else {
        None
    };
    let mut snapshot = cache.as_ref().and_then(Cache::read).unwrap_or_default();
    let mut files = HashMap::new();
    let mut graph = DependencyGraph::new();
    let mut chunks = Vec::new();
    let mut parsed = 0;
    for path in try_walk_files(root, &extensions, ignore)? {
        let Some(source) =
            read_source(&path).with_context(|| format!("reading {}", path.display()))?
        else {
            continue;
        };
        let name = path
            .strip_prefix(display_root)
            .unwrap_or(&path)
            .to_str()
            .context("non-UTF8 file path")?
            .to_owned();
        let lang = language_for_path(&path);
        let grammar = grammar_id(&name, lang.unwrap_or(""));
        let key = format!("{grammar}:{}", blake3::hash(source.as_bytes()));
        if !snapshot.parsed.get(&key).is_some_and(|p| p.valid(&source)) {
            let parts = chunk_source(&source, &name, lang);
            if let Some(lang) = lang {
                graph.add_file(&name, &source, lang);
            }
            let mut node = graph.files.remove(&name);
            if let Some(n) = &mut node {
                n.source.clear();
            }
            let record = Parsed::new(&parts, node);
            anyhow::ensure!(record.valid(&source), "invalid chunk boundaries in {name}");
            snapshot.parsed.insert(key.clone(), record);
            parsed += 1;
        }
        let record = &snapshot.parsed[&key];
        chunks.extend(record.chunks(&source, &name, lang));
        if let Some(mut node) = record.node.clone() {
            node.source = source;
            graph.files.insert(name.clone(), node);
        }
        files.insert(name, key);
    }
    graph.resolve_dependencies();
    if files != snapshot.files {
        // A structural-only refresh must also evict deleted inputs, without
        // discarding vectors for unchanged members or loading either model.
        snapshot
            .dense
            .prune(chunks.iter().map(|c| c.content.clone()));
        snapshot.sparse.prune(chunks.iter().map(enrich_for_sparse));
    }
    let stage = finish(&chunks, &mut snapshot)?;
    if let Some(cache) = cache {
        if stage.dirty || parsed > 0 || files != snapshot.files {
            let live: HashSet<_> = files.values().collect();
            snapshot.parsed.retain(|key, _| live.contains(key));
            snapshot.files = files;
            cache.commit(&mut snapshot)?;
        }
    }
    if let Some(started) = started {
        eprintln!(
            "files_parsed={parsed} dense_docs_encoded={} sparse_docs_encoded={} chunks={} build_ms={:.3}",
            stage.dense, stage.sparse, chunks.len(), started.elapsed().as_secs_f64()*1000.0
        );
    }
    Ok((chunks, graph, stage.result))
}
