# themble 100-query benchmark

Dense `minishlab/blink-code-16M-int8` + sparse `minishlab/shimmer` (current) vs dense + BM25 (previous).
Corpus: snapshot of this repo at a348f06 (`git archive`), so both runs index identical code.
Historical: search benchmarks no longer use this repo, and `docs/eval_set_100.json` was removed (see git history). Current set: `docs/eval_external.json`.

## Summary

| Metric | BM25 + dense | Shimmer sparse + dense |
|---|---|---|
| Recall@1 | 78% | **82%** |
| Recall@5 | 97% | 97% |
| Recall@10 | 99% | 99% |
| MRR | 0.859 | **0.875** |
| Median query time | 116 ms | 121 ms |

## Per-category (R@1 / MRR)

| Category | n | BM25 + dense | Shimmer sparse + dense |
|---|---|---|---|
| exact_symbol | 30 | 93% / 0.967 | **100% / 1.000** |
| nl_feature | 40 | **85% / 0.910** | 82% / 0.895 |
| scenario | 10 | 80% / 0.900 | **90% / 0.933** |
| acronym | 10 | 50% / 0.678 | **60% / 0.728** |
| korean | 10 | 30% / 0.473 | **40% / 0.506** |

## Indexing + first query (median of 5, includes index build)

| Repo (code + md files) | BM25 time / peak RSS | Sparse time / peak RSS |
|---|---|---|
| themble (29) | 142 ms / 79 MB | 147 ms / 79 MB |
| semble (88) | 215 ms / 79 MB | 209 ms / 79 MB |
| ripgrep (128) | 484 ms / 100 MB | 427 ms / 99 MB |
| tokio (853) | 1224 ms / 154 MB | 1033 ms / 143 MB |

Extra one-time download: shimmer 1.3 MB (dense model 17 MB).

## Identifier pre-splitting

Feeding shimmer camelCase/snake_case-split text (the old BM25 tokenizer) gave MRR 0.876 vs 0.875 raw at +8 ms/query, so it is not used.

## Failures (rank > 5 or not in top-10), same for both

- (83, 'korean', '검색 결과 점수 필터링', 7)
- (86, 'korean', '빌드 출력 압축 진행 라인 제거', 6)
- (89, 'korean', '탐색 계획 신뢰도 후보 파일', None)
