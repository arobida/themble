# themble 100-query eval

- **Date (UTC):** 2026-12-23T062320Z
- **Context:** release benchmark run on HEAD
- **Command:** `python3 scripts/bench.py target/release/themble . docs/eval_set_100.json`
- **Git:** e23c3d8 (clean)

## Results

```
cat              n    R@1    R@5   R@10    MRR
all            100    84%    94%    97%  0.883
acronym         10    90%   100%   100%  0.933
exact_symbol    30    97%   100%   100%  0.978
korean          10    10%    50%    70%  0.287
nl_feature      40    92%    98%   100%  0.944
scenario        10    80%   100%   100%  0.900
median 138 ms, p95 145 ms
miss (68, 'nl_feature', 'vector index cosine similarity ndarray', 6)
miss (81, 'korean', '한글 검색 유니코드 토큰', 10)
miss (82, 'korean', '토큰 분리 카멜케이스', None)
miss (83, 'korean', '검색 결과 점수 필터링', None)
miss (86, 'korean', '빌드 출력 압축 진행 라인 제거', 10)
miss (89, 'korean', '탐색 계획 신뢰도 후보 파일', None)
```
