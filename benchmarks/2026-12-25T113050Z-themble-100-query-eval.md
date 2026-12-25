# themble 100-query eval

- **Date (UTC):** 2026-12-25T113050Z
- **Context:** full benchmark of Blood port on HEAD
- **Command:** `python3 scripts/bench.py ./themble . docs/eval_set_100.json`
- **Git:** 961cb48 (clean)

## Results

```
cat              n    R@1    R@5   R@10    MRR
all            100    62%    94%    97%  0.743
acronym         10    30%    90%   100%  0.493
exact_symbol    30    77%    97%   100%  0.866
korean          10    10%    60%    70%  0.272
nl_feature      40    68%   100%   100%  0.797
scenario        10    80%   100%   100%  0.883
median 59 ms, p95 70 ms
miss (13, 'exact_symbol', 'StaticEncoder', 7)
miss (71, 'acronym', 'RRF', 7)
miss (81, 'korean', '한글 검색 유니코드 토큰', None)
miss (82, 'korean', '토큰 분리 카멜케이스', None)
miss (86, 'korean', '빌드 출력 압축 진행 라인 제거', None)
miss (89, 'korean', '탐색 계획 신뢰도 후보 파일', 10)
```
