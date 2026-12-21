use anyhow::{Context, Result};
use model2vec_rs::sparse::SparseStaticModel;

const DEFAULT_SPARSE_MODEL: &str = "minishlab/shimmer";

/// Learned sparse inverted index (shimmer): postings per token id of (doc, weight).
pub struct SparseIndex {
    model: SparseStaticModel,
    postings: Vec<Vec<(u32, f32)>>,
    num_docs: usize,
}

impl SparseIndex {
    pub fn load_model() -> Result<SparseStaticModel> {
        let path = std::env::var("THEMBLE_SPARSE_MODEL_PATH")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_SPARSE_MODEL.to_string());
        SparseStaticModel::from_pretrained(&path, None, None)
            .with_context(|| format!("Failed to load sparse model from {path}"))
    }

    pub fn new(model: SparseStaticModel, texts: &[String]) -> Result<Self> {
        let cfg = *model.config().context("sparse model has no config")?;
        let rows = model.encode_document(texts, None, cfg.k1, cfg.length_exponent, cfg.pool_exponent)?;
        let mut postings = vec![Vec::new(); model.dim()];
        for doc in 0..texts.len() {
            for k in rows.indptr[doc]..rows.indptr[doc + 1] {
                postings[rows.indices[k] as usize].push((doc as u32, rows.data[k]));
            }
        }
        Ok(Self { model, postings, num_docs: texts.len() })
    }

    pub fn get_scores(&self, query: &str, mask: Option<&[bool]>) -> Vec<f32> {
        let mut scores = vec![0.0f32; self.num_docs];
        let Ok(q) = self.model.encode_query(&[query], None, 1.0) else {
            return scores;
        };
        for k in q.indptr[0]..q.indptr[1] {
            let Some(list) = self.postings.get(q.indices[k] as usize) else { continue };
            for &(doc, w) in list {
                let doc = doc as usize;
                if mask.is_some_and(|m| doc >= m.len() || !m[doc]) {
                    continue;
                }
                scores[doc] += q.data[k] * w;
            }
        }
        scores
    }
}

