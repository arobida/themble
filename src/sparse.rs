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

    pub fn model_fingerprint() -> Option<String> {
        let path = std::env::var("THEMBLE_SPARSE_MODEL_PATH")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_SPARSE_MODEL.to_string());
        crate::encoder::model_fingerprint(&path)
    }

    pub fn encode_documents(
        model: &SparseStaticModel,
        texts: &[String],
    ) -> Result<Vec<Vec<(usize, f32)>>> {
        let cfg = *model.config().context("sparse model has no config")?;
        let rows =
            model.encode_document(texts, None, cfg.k1, cfg.length_exponent, cfg.pool_exponent)?;
        Ok((0..texts.len())
            .map(|doc| {
                (rows.indptr[doc]..rows.indptr[doc + 1])
                    .map(|k| (rows.indices[k] as usize, rows.data[k]))
                    .collect()
            })
            .collect())
    }

    pub fn from_documents(model: SparseStaticModel, docs: &[Vec<(usize, f32)>]) -> Self {
        let mut postings = vec![Vec::new(); model.dim()];
        for (doc, row) in docs.iter().enumerate() {
            for &(token, weight) in row {
                if let Some(list) = postings.get_mut(token) {
                    list.push((doc as u32, weight));
                }
            }
        }
        Self {
            model,
            postings,
            num_docs: docs.len(),
        }
    }

    pub fn new(model: SparseStaticModel, texts: &[String]) -> Result<Self> {
        let docs = Self::encode_documents(&model, texts)?;
        Ok(Self::from_documents(model, &docs))
    }

    pub fn get_scores(&self, query: &str, mask: Option<&[bool]>) -> Vec<f32> {
        let mut scores = vec![0.0f32; self.num_docs];
        let Ok(q) = self.model.encode_query(&[query], None, 1.0) else {
            return scores;
        };
        for k in q.indptr[0]..q.indptr[1] {
            let Some(list) = self.postings.get(q.indices[k] as usize) else {
                continue;
            };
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
