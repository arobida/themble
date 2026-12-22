# Incremental index vs Semble

- **Date (UTC):** 2026-12-22T192252Z
- **Context:** Release build first on PATH; Semble 0.9.2, same checkout and 100 queries.
- **Command:** `python3 scripts/compare_semble.py . docs/eval_set_100.json`
- **Git:** 080a7ab (dirty (23 files))

## Results

```
cat              n | tool       R@1   R@5  R@10    MRR
all            100 | themble    82%   91%   94%  0.858
all            100 | semble     79%   94%   97%  0.853
acronym         10 | themble    70%   80%   80%  0.733
acronym         10 | semble     60%   80%   90%  0.671
exact_symbol    30 | themble    97%  100%  100%  0.978
exact_symbol    30 | semble     97%  100%  100%  0.983
korean          10 | themble    10%   50%   70%  0.288
korean          10 | semble     30%   70%   90%  0.496
nl_feature      40 | themble    90%   95%   98%  0.919
nl_feature      40 | semble     82%   98%   98%  0.878
scenario        10 | themble    90%  100%  100%  0.950
scenario        10 | semble     80%  100%  100%  0.900
themble: latency median 137ms p95 141ms | k=5 text output median 1006.5B mean 1315B
semble: latency median 776ms p95 913ms | k=5 text output median 3115.0B mean 3065B
themble better: 9 semble better: 9 tie: 82
  diff #68 [nl_feature] 'vector index cosine similarity ndarray': themble=6 semble=3
  diff #79 [acronym] 'MRR recall metric': themble=None semble=8
  diff #81 [korean] '한글 검색 유니코드 토큰': themble=10 semble=1
  diff #82 [korean] '토큰 분리 카멜케이스': themble=None semble=1
  diff #89 [korean] '탐색 계획 신뢰도 후보 파일': themble=None semble=10
```
