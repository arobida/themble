use anyhow::{Context, Result};
use model2vec_rs::model::StaticModel;
use ndarray::{Array1, Array2, Axis};

const DEFAULT_MODEL_NAME: &str = "minishlab/blink-code-16M-int8";

pub struct StaticEncoder {
    model: StaticModel,
    model_name: String,
    fingerprint: Option<String>,
    dim: usize,
}

impl StaticEncoder {
    pub fn load(model_name: Option<&str>) -> Result<Self> {
        // Priority: THEMBLE_MODEL_PATH env > explicit model_name (CLI --model) > default
        let path_or_repo = std::env::var("THEMBLE_MODEL_PATH")
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| model_name.map(str::to_string))
            .unwrap_or_else(|| DEFAULT_MODEL_NAME.to_string());
        let model = StaticModel::from_pretrained(&path_or_repo, None, None, None)
            .with_context(|| format!("Failed to load model from {path_or_repo}"))?;
        let dim = model.encode_single("a").len();
        let fingerprint = model_fingerprint(&path_or_repo);
        Ok(Self {
            model,
            model_name: path_or_repo,
            dim,
            fingerprint,
        })
    }

    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    pub(crate) fn fingerprint(&self) -> Option<String> {
        self.fingerprint.clone()
    }

    pub fn embedding_dim(&self) -> usize {
        self.dim
    }

    pub fn encode_single(&self, text: &str) -> Result<Array1<f32>> {
        let v = self.model.encode_single(text);
        Ok(Array1::from_vec(v))
    }

    pub fn encode_batch(&self, texts: &[String]) -> Result<Array2<f32>> {
        if texts.is_empty() {
            return Ok(Array2::zeros((0, self.dim)));
        }
        let vecs = self.model.encode(texts);
        let n = vecs.len();
        let flat: Vec<f32> = vecs.into_iter().flatten().collect();
        Array2::from_shape_vec((n, self.dim), flat).context("Failed to reshape embeddings")
    }
}

pub(crate) fn model_fingerprint(model: &str) -> Option<String> {
    // Match model2vec's default Hub client: resolve refs/main, not an arbitrary
    // snapshot. Unsupported layouts can still search without vector reuse.
    let local = std::path::Path::new(model);
    let repo = hf_hub::Cache::default().model(model.to_owned());
    let mut hash = blake3::Hasher::new();
    hash.update(model.as_bytes());
    for name in ["config.json", "tokenizer.json", "model.safetensors"] {
        let path = if local.is_dir() {
            local.join(name)
        } else {
            repo.get(name)?
        };
        let mut file = std::fs::File::open(path).ok()?;
        hash.update(name.as_bytes())
            .update(&file.metadata().ok()?.len().to_le_bytes());
        hash.update_reader(&mut file).ok()?;
    }
    Some(hash.finalize().to_hex().to_string())
}

pub struct SemanticIndex {
    embeddings: Array2<f32>,
}

impl SemanticIndex {
    pub fn new(mut embeddings: Array2<f32>) -> Self {
        for mut row in embeddings.axis_iter_mut(Axis(0)) {
            let norm: f32 = row.iter().map(|x| x * x).sum::<f32>().sqrt();
            if norm > 1e-12 {
                row.mapv_inplace(|x| x / norm);
            }
        }
        Self { embeddings }
    }

    pub fn query(
        &self,
        query_embedding: &Array1<f32>,
        k: usize,
        selector: Option<&[usize]>,
    ) -> Vec<(usize, f32)> {
        let norm: f32 = query_embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        let query_norm = if norm > 1e-12 {
            query_embedding.mapv(|x| x / norm)
        } else {
            query_embedding.clone()
        };

        let by_distance =
            |a: &(usize, f32), b: &(usize, f32)| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0));
        if let Some(selector) = selector {
            let mut dists: Vec<(usize, f32)> = selector
                .iter()
                .filter(|&&idx| idx < self.embeddings.nrows())
                .map(|&idx| {
                    let sim: f32 = self.embeddings.row(idx).dot(&query_norm);
                    (idx, 1.0 - sim)
                })
                .collect();
            dists.sort_by(by_distance);
            dists.truncate(k);
            dists
        } else {
            let similarities = self.embeddings.dot(&query_norm);
            let mut dists: Vec<(usize, f32)> = similarities
                .iter()
                .enumerate()
                .map(|(idx, &sim)| (idx, 1.0 - sim))
                .collect();
            if k < dists.len() {
                dists.select_nth_unstable_by(k, by_distance);
                dists.truncate(k);
            }
            dists.sort_by(by_distance);
            dists
        }
    }
}
