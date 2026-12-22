# themble vs semble

- **Date (UTC):** 2026-12-22T211221Z
- **Context:** Head-to-head after fixing 3 stale labels (#33, #73, #79)
- **Command:** `python3 scripts/compare_semble.py . docs/eval_set_100.json`
- **Git:** cf19aa6 (clean)

## Results

```
cat              n | tool       R@1   R@5  R@10    MRR
all            100 | themble    84%   94%   97%  0.883
all            100 | semble     82%   97%   99%  0.882
acronym         10 | themble    90%  100%  100%  0.933
acronym         10 | semble     80%  100%  100%  0.858
exact_symbol    30 | themble    97%  100%  100%  0.978
exact_symbol    30 | semble     97%  100%  100%  0.983
korean          10 | themble    10%   50%   70%  0.287
korean          10 | semble     30%   70%   90%  0.496
nl_feature      40 | themble    92%   98%  100%  0.944
nl_feature      40 | semble     85%  100%  100%  0.903
scenario        10 | themble    80%  100%  100%  0.900
scenario        10 | semble     80%  100%  100%  0.900
themble: latency median 138ms p95 141ms | k=5 text output median 1006.5B mean 1317B
semble: latency median 763ms p95 804ms | k=5 text output median 3108.5B mean 3061B
themble better: 8 semble better: 9 tie: 83
  diff #68 [nl_feature] 'vector index cosine similarity ndarray': themble=6 semble=3
  diff #81 [korean] '한글 검색 유니코드 토큰': themble=10 semble=1
  diff #82 [korean] '토큰 분리 카멜케이스': themble=None semble=1
  diff #86 [korean] '빌드 출력 압축 진행 라인 제거': themble=10 semble=9
  diff #89 [korean] '탐색 계획 신뢰도 후보 파일': themble=None semble=10
```
