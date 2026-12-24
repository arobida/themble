use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::graph::FileNode;
use crate::types::{Chunk, SymbolSpan};

// Bump for incompatible schema, parser or boundary changes. Vector preprocessing
// has independent keys so ranking changes never invalidate model output.
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Span {
    symbols: Vec<SymbolSpan>,
    start: usize,
    end: usize,
    start_line: usize,
    end_line: usize,
    scope: Option<String>,
    is_test: bool,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Parsed {
    spans: Vec<Span>,
    pub node: Option<FileNode>,
}

impl Parsed {
    pub fn new(chunks: &[Chunk], node: Option<FileNode>) -> Self {
        let mut start = 0;
        let spans = chunks
            .iter()
            .map(|c| {
                let end = start + c.content.len();
                let span = Span {
                    symbols: c.symbols.clone(),
                    start,
                    end,
                    start_line: c.start_line,
                    end_line: c.end_line,
                    scope: c.scope.clone(),
                    is_test: c.is_test,
                };
                start = end;
                span
            })
            .collect();
        Self { spans, node }
    }

    pub fn valid(&self, source: &str) -> bool {
        let mut offset = 0;
        for span in &self.spans {
            if span.start != offset
                || span.end <= offset
                || source.get(offset..span.end).is_none()
                || span.start_line == 0
                || span.end_line < span.start_line
            {
                return false;
            }
            offset = span.end;
        }
        offset == source.len() || (offset == 0 && source.trim().is_empty())
    }

    pub fn chunks<'a>(
        &'a self,
        source: &'a str,
        path: &'a str,
        lang: Option<&'a str>,
    ) -> impl Iterator<Item = Chunk> + 'a {
        self.spans.iter().map(move |s| Chunk {
            symbols: s.symbols.clone(),
            content: source[s.start..s.end].to_owned(),
            file_path: path.to_owned(),
            language: lang.map(str::to_owned),
            start_line: s.start_line,
            end_line: s.end_line,
            scope: s.scope.clone(),
            is_test: s.is_test,
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Snapshot {
    version: u32,
    pub files: HashMap<String, String>,
    pub parsed: HashMap<String, Parsed>,
    pub dense: Vectors<Vec<f32>>,
    pub sparse: Vectors<Vec<(usize, f32)>>,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Vectors<T> {
    model: String,
    pub rows: HashMap<String, T>,
}

fn input_key(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

impl<T> Vectors<T> {
    pub fn prune(&mut self, keys: impl Iterator<Item = String>) {
        if !self.rows.is_empty() {
            let used: HashSet<_> = keys.map(|s| input_key(&s)).collect();
            self.rows.retain(|key, _| used.contains(key));
        }
    }
}

pub(super) struct Cache {
    _lock: File,
    path: PathBuf,
}

impl Cache {
    pub fn open(
        root: &Path,
        extensions: &HashSet<String>,
        ignore: Option<&HashSet<String>>,
        text: bool,
    ) -> Result<Self> {
        let mut extensions: Vec<_> = extensions.iter().collect();
        extensions.sort_unstable();
        let mut ignore: Vec<_> = ignore.into_iter().flatten().collect();
        ignore.sort_unstable();
        let key = blake3::hash(&serde_json::to_vec(&(root, extensions, ignore, text))?);
        let base = std::env::var_os("THEMBLE_CACHE_DIR")
            .map(PathBuf::from)
            .or_else(|| dirs::cache_dir().map(|d| d.join("themble")))
            .context("No user cache directory")?;
        let dir = base.join("index");
        ensure!(
            !dir.starts_with(root),
            "index cache must be outside the checkout"
        );
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        let dir = dir.canonicalize()?;
        ensure!(
            !dir.starts_with(root),
            "index cache must be outside the checkout"
        );
        let path = dir.join(key.to_hex().as_str());
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        lock.lock()?;
        Ok(Self { _lock: lock, path })
    }

    pub fn read(&self) -> Option<Snapshot> {
        let data = fs::read(&self.path).ok()?;
        let (checksum, body) = data.split_at_checked(32)?;
        if blake3::hash(body).as_bytes() != checksum {
            return None;
        }
        let snapshot: Snapshot = serde_json::from_slice(body).ok()?;
        (snapshot.version == VERSION).then_some(snapshot)
    }

    pub fn commit(&self, snapshot: &mut Snapshot) -> Result<()> {
        self.stage(snapshot)?.persist(&self.path)?;
        Ok(())
    }

    fn stage(&self, snapshot: &mut Snapshot) -> Result<tempfile::NamedTempFile> {
        snapshot.version = VERSION;
        let data = serde_json::to_vec(snapshot)?;
        let mut tmp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        tmp.write_all(blake3::hash(&data).as_bytes())?;
        tmp.write_all(&data)?;
        tmp.as_file().sync_all()?;
        Ok(tmp)
    }
}

/// Encode each missing input once, then expand back to ordered occurrences.
pub(super) fn documents<T: Clone>(
    vectors: &mut Vectors<T>,
    model: Option<String>,
    texts: &[String],
    encode: impl FnOnce(&[String]) -> Result<Vec<T>>,
) -> Result<(Vec<T>, usize, bool)> {
    let Some(model) = model else {
        return Ok((encode(texts)?, texts.len(), false));
    };
    let cache = &mut vectors.rows;
    if vectors.model != model {
        vectors.model = model;
        cache.clear();
    }
    let mut used = HashSet::new();
    let mut missing = Vec::new();
    let mut missing_keys = Vec::new();
    let keys: Vec<_> = texts
        .iter()
        .map(|text| {
            let key = input_key(text);
            if used.insert(key.clone()) && !cache.contains_key(&key) {
                missing.push(text.clone());
                missing_keys.push(key.clone());
            }
            key
        })
        .collect();
    let old_len = cache.len();
    cache.retain(|key, _| used.contains(key));
    let dirty = old_len != cache.len() || !missing.is_empty();
    if !missing.is_empty() {
        let rows = encode(&missing)?;
        ensure!(
            rows.len() == missing.len(),
            "unexpected number of encoded rows"
        );
        cache.extend(missing_keys.into_iter().zip(rows));
    }
    Ok((
        keys.iter().map(|k| cache[k].clone()).collect(),
        missing.len(),
        dirty,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_publish_preserves_previous_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache {
            _lock: File::create(dir.path().join("lock")).unwrap(),
            path: dir.path().join("manifest"),
        };
        let mut snapshot = Snapshot::default();
        snapshot.files.insert("a.rs".into(), "old".into());
        cache.commit(&mut snapshot).unwrap();
        snapshot.files.insert("a.rs".into(), "new".into());
        // Inject failure after fsync, immediately before atomic publication.
        drop(cache.stage(&mut snapshot).unwrap());
        assert_eq!(cache.read().unwrap().files["a.rs"], "old");
        cache.commit(&mut snapshot).unwrap();
        assert_eq!(cache.read().unwrap().files["a.rs"], "new");
    }

    #[test]
    fn model_identity_and_occurrence_count_are_independent() {
        let mut dense = Vectors::default();
        let mut sparse = Vectors::default();
        let texts = vec!["same".to_owned(); 2];
        let run = |cache: &mut Vectors<usize>, model: &str, docs: &[String]| {
            documents(cache, Some(model.into()), docs, |batch| {
                Ok(batch.iter().map(String::len).collect())
            })
            .unwrap()
        };
        assert_eq!(run(&mut dense, "a", &texts), (vec![4, 4], 1, true));
        assert_eq!(run(&mut sparse, "b", &texts).1, 1);
        assert_eq!(run(&mut sparse, "c", &texts).1, 1);
        assert_eq!(run(&mut dense, "a", &texts[..1]), (vec![4], 0, false));
        assert_eq!(
            documents(&mut dense, None, &texts, |_| Ok(vec![9, 9]))
                .unwrap()
                .0,
            vec![9, 9]
        );
    }
}
