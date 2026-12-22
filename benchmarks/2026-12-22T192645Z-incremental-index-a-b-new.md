# Incremental index A-B new

- **Date (UTC):** 2026-12-22T192645Z
- **Context:** Same checkout corpus. new binary (old = 080a7ab release; new = working tree release), copied to temporary directory for isolation.
- **Command:** `python3 scripts/bench.py /var/folders/7d/k5tzw9c54nn_8njbw3c30j3w0000gn/T/tmp.CKKiVoRZU5/new . docs/eval_set_100.json`
- **Git:** 080a7ab (dirty (25 files))

## Results

```
cat              n    R@1    R@5   R@10    MRR
all            100    82%    91%    94%  0.858
acronym         10    70%    80%    80%  0.733
exact_symbol    30    97%   100%   100%  0.978
korean          10    10%    50%    70%  0.288
nl_feature      40    90%    95%    98%  0.919
scenario        10    90%   100%   100%  0.950
median 139 ms, p95 145 ms
miss (33, 'nl_feature', 'BM25 keyword scoring', None)
miss (68, 'nl_feature', 'vector index cosine similarity ndarray', 6)
miss (73, 'acronym', 'BM25', None)
miss (79, 'acronym', 'MRR recall metric', None)
miss (81, 'korean', '한글 검색 유니코드 토큰', 10)
miss (82, 'korean', '토큰 분리 카멜케이스', None)
miss (83, 'korean', '검색 결과 점수 필터링', None)
miss (86, 'korean', '빌드 출력 압축 진행 라인 제거', 9)
miss (89, 'korean', '탐색 계획 신뢰도 후보 파일', None)
```
