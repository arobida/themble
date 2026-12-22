# Incremental index A-B old

- **Date (UTC):** 2026-12-22T192625Z
- **Context:** Same checkout corpus. old binary (old = 080a7ab release; new = working tree release), copied to temporary directory for isolation.
- **Command:** `python3 scripts/bench.py /var/folders/7d/k5tzw9c54nn_8njbw3c30j3w0000gn/T/tmp.CKKiVoRZU5/old . docs/eval_set_100.json`
- **Git:** 080a7ab (dirty (24 files))

## Results

```
cat              n    R@1    R@5   R@10    MRR
all            100    83%    94%    97%  0.874
acronym         10    70%    80%    90%  0.738
exact_symbol    30    93%   100%   100%  0.967
korean          10    40%    70%    90%  0.537
nl_feature      40    88%    98%    98%  0.903
scenario        10    90%   100%   100%  0.950
median 181 ms, p95 209 ms
miss (33, 'nl_feature', 'BM25 keyword scoring', None)
miss (73, 'acronym', 'BM25', None)
miss (79, 'acronym', 'MRR recall metric', 8)
miss (83, 'korean', '검색 결과 점수 필터링', 7)
miss (86, 'korean', '빌드 출력 압축 진행 라인 제거', 7)
miss (89, 'korean', '탐색 계획 신뢰도 후보 파일', None)
```
