mod cache;
pub mod create;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::encoder::{SemanticIndex, StaticEncoder};
use crate::graph::DependencyGraph;
use crate::search::search_hybrid;
use crate::sparse::SparseIndex;
use crate::stats::save_search_stats;
use crate::types::{CallType, Chunk, IndexStats, SearchResult};
use create::create_index_from_path;

use std::collections::HashSet;

pub struct StructuralIndex {
    chunks: Vec<Chunk>,
    graph: DependencyGraph,
}

fn clone_repo(url: &str, branch: Option<&str>) -> Result<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    let mut cmd = Command::new("git");
    cmd.args(["clone", "--depth", "1"]);
    if let Some(branch) = branch {
        cmd.args(["--branch", branch]);
    }
    let output = cmd
        .args(["--", url])
        .arg(dir.path())
        .output()
        .context("running git clone")?;
    if !output.status.success() {
        bail!(
            "git clone failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(dir)
}

impl StructuralIndex {
    pub fn from_path(path: &str, include_text_files: bool) -> Result<Self> {
        Self::build(Path::new(path), include_text_files, true)
    }
    pub fn from_git(url: &str, include_text_files: bool) -> Result<Self> {
        let dir = clone_repo(url, None)?;
        Self::build(dir.path(), include_text_files, false)
    }
    fn build(path: &Path, text: bool, local: bool) -> Result<Self> {
        let root = path.canonicalize().context("Failed to resolve path")?;
        let (chunks, graph, ()) =
            create::refresh(&root, &root, None, None, text, local, |_, _| {
                Ok(create::Stage::default())
            })?;
        Ok(Self { chunks, graph })
    }
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }
    pub fn graph(&self) -> &DependencyGraph {
        &self.graph
    }
}

pub struct ThembleIndex {
    encoder: StaticEncoder,
    sparse_index: SparseIndex,
    semantic_index: SemanticIndex,
    chunks: Vec<Chunk>,
    #[allow(dead_code)]
    root: Option<PathBuf>,
    file_sizes: HashMap<String, usize>,
    file_mapping: HashMap<String, Vec<usize>>,
    language_mapping: HashMap<String, Vec<usize>>,
    graph: DependencyGraph,
}

impl ThembleIndex {
    pub fn from_path(
        path: impl AsRef<Path>,
        encoder: Option<StaticEncoder>,
        extensions: Option<&HashSet<String>>,
        ignore: Option<&HashSet<String>>,
        include_text_files: bool,
    ) -> Result<Self> {
        let path = path.as_ref();
        if !path.exists() {
            bail!("Path does not exist: {}", path.display());
        }
        if !path.is_dir() {
            bail!("Path is not a directory: {}", path.display());
        }
        let path = path.canonicalize().context("Failed to resolve path")?;
        let encoder = match encoder {
            Some(e) => e,
            None => StaticEncoder::load(None).context("Failed to load embedding model")?,
        };

        let (sparse_index, semantic_index, chunks, graph) = create_index_from_path(
            &path,
            &encoder,
            extensions,
            ignore,
            include_text_files,
            &path,
        )?;

        let file_sizes = compute_file_sizes(&chunks);
        let (file_mapping, language_mapping) = build_mappings(&chunks);

        Ok(Self {
            encoder,
            sparse_index,
            semantic_index,
            chunks,
            root: Some(path),
            file_sizes,
            file_mapping,
            language_mapping,
            graph,
        })
    }

    pub fn from_git(
        url: &str,
        ref_: Option<&str>,
        encoder: Option<StaticEncoder>,
        extensions: Option<&HashSet<String>>,
        ignore: Option<&HashSet<String>>,
        include_text_files: bool,
    ) -> Result<Self> {
        let dir = clone_repo(url, ref_)?;
        let encoder = match encoder {
            Some(e) => e,
            None => StaticEncoder::load(None).context("Failed to load embedding model")?,
        };

        let resolved = dir.path().canonicalize()?;
        let (chunks, graph, (sparse_index, semantic_index)) = create::refresh(
            &resolved,
            &resolved,
            extensions,
            ignore,
            include_text_files,
            false,
            |chunks, snapshot| create::encode(chunks, snapshot, &encoder),
        )?;
        let file_sizes = compute_file_sizes(&chunks);
        let (file_mapping, language_mapping) = build_mappings(&chunks);

        Ok(Self {
            encoder,
            sparse_index,
            semantic_index,
            chunks,
            root: None,
            file_sizes,
            file_mapping,
            language_mapping,
            graph,
        })
    }

    pub fn search(
        &self,
        query: &str,
        top_k: usize,
        alpha: Option<f64>,
        filter_languages: Option<&[String]>,
        filter_paths: Option<&[String]>,
    ) -> Vec<SearchResult> {
        if self.chunks.is_empty() || query.trim().is_empty() {
            return Vec::new();
        }

        let selector = self.get_selector(filter_languages, filter_paths);
        if selector.as_deref() == Some(&[]) {
            return Vec::new();
        }
        let selector_ref = selector.as_deref();

        let results = search_hybrid(
            query,
            &self.encoder,
            &self.semantic_index,
            &self.sparse_index,
            &self.chunks,
            top_k,
            alpha,
            selector_ref,
            Some(&self.graph),
            &self.file_mapping,
        );

        save_search_stats(&results, CallType::Search, &self.file_sizes);
        results
    }

    pub fn find_related(&self, source: &Chunk, top_k: usize) -> Vec<SearchResult> {
        let selector = source
            .language
            .as_ref()
            .and_then(|lang| self.language_mapping.get(lang))
            .map(|indices| indices.as_slice());

        let query_embedding = match self.encoder.encode_single(&source.content) {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let results = self
            .semantic_index
            .query(&query_embedding, top_k + 1, selector);
        let results: Vec<SearchResult> = results
            .into_iter()
            .filter(|&(idx, _)| self.chunks[idx] != *source)
            .take(top_k)
            .map(|(idx, dist)| SearchResult {
                chunk: self.chunks[idx].clone(),
                score: (1.0 - dist) as f64,
                match_lines: vec![],
            })
            .collect();

        save_search_stats(&results, CallType::FindRelated, &self.file_sizes);
        results
    }

    pub fn stats(&self) -> IndexStats {
        let mut language_counts: HashMap<String, usize> = HashMap::new();
        for chunk in &self.chunks {
            if let Some(lang) = &chunk.language {
                *language_counts.entry(lang.clone()).or_default() += 1;
            }
        }
        IndexStats {
            model: self.encoder.model_name().to_string(),
            indexed_files: self.file_mapping.len(),
            total_chunks: self.chunks.len(),
            languages: language_counts,
        }
    }

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }
    pub fn graph(&self) -> &DependencyGraph {
        &self.graph
    }

    fn get_selector(
        &self,
        filter_languages: Option<&[String]>,
        filter_paths: Option<&[String]>,
    ) -> Option<Vec<usize>> {
        let lang_indices = filter_languages.map(|langs| {
            langs
                .iter()
                .filter_map(|lang| {
                    let name = lang.trim().trim_start_matches('.').to_ascii_lowercase();
                    let probe = format!("file.{name}");
                    let language =
                        crate::file_walker::language_for_path(Path::new(&probe)).unwrap_or(&name);
                    self.language_mapping.get(language)
                })
                .flatten()
                .copied()
                .collect::<HashSet<_>>()
        });
        let path_indices = filter_paths.map(|paths| {
            paths
                .iter()
                .filter_map(|path| self.file_mapping.get(path))
                .flatten()
                .copied()
                .collect::<HashSet<_>>()
        });
        let indices = match (lang_indices, path_indices) {
            (Some(mut langs), Some(paths)) => {
                langs.retain(|idx| paths.contains(idx));
                langs
            }
            (Some(ids), None) | (None, Some(ids)) => ids,
            (None, None) => return None,
        };
        let mut indices: Vec<_> = indices.into_iter().collect();
        indices.sort_unstable();
        Some(indices)
    }
}

fn compute_file_sizes(chunks: &[Chunk]) -> HashMap<String, usize> {
    // Chunk spans partition the source. Do not reread files from a later snapshot.
    let mut sizes = HashMap::new();
    for chunk in chunks {
        *sizes.entry(chunk.file_path.clone()).or_default() += chunk.content.len();
    }
    sizes
}

fn build_mappings(chunks: &[Chunk]) -> (HashMap<String, Vec<usize>>, HashMap<String, Vec<usize>>) {
    let mut file_mapping: HashMap<String, Vec<usize>> = HashMap::new();
    let mut language_mapping: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, chunk) in chunks.iter().enumerate() {
        file_mapping
            .entry(chunk.file_path.clone())
            .or_default()
            .push(i);
        if let Some(lang) = &chunk.language {
            language_mapping.entry(lang.clone()).or_default().push(i);
        }
    }
    (file_mapping, language_mapping)
}
