# themble vs semble — 100-query eval

- **Date (UTC):** 2026-12-22T163600Z
- **Context:** Head-to-head retrieval quality and latency vs `semble` 0.9.2 on the shared eval set, after the NL ranking changes (adaptive alpha, stopword-stripped matching, token-boundary match lines). `themble` = fresh release build (working tree); `~/.cargo/bin/themble` was stale and refreshed first.
- **Command:** `python3 scripts/compare_semble.py . docs/eval_set_100.json`
- **Git:** 2a7dc68 (dirty, 4 files)

## Results

| cat | n | themble R@1 / MRR | semble R@1 / MRR |
|---|---|---|---|
| all | 100 | **84% / 0.879** | 81% / 0.857 |
| nl_feature | 40 | 82% / 0.886 | 82% / 0.877 |
| scenario | 10 | **100% / 1.000** | 90% / 0.933 |
| korean | 10 | **50% / 0.579** | 30% / 0.463 |
| exact_symbol | 30 | 100% / 1.000 | 100% / 1.000 |
| acronym | 10 | 60% / 0.671 | 60% / 0.671 |

```
cat              n | tool       R@1   R@5  R@10    MRR
all            100 | themble    84%   94%   97%  0.879
all            100 | semble     81%   94%   97%  0.857
acronym         10 | themble    60%   80%   90%  0.671
acronym         10 | semble     60%   80%   90%  0.671
exact_symbol    30 | themble   100%  100%  100%  1.000
exact_symbol    30 | semble    100%  100%  100%  1.000
korean          10 | themble    50%   70%   90%  0.579
korean          10 | semble     30%   70%   90%  0.463
nl_feature      40 | themble    82%   98%   98%  0.886
nl_feature      40 | semble     82%   98%   98%  0.877
scenario        10 | themble   100%  100%  100%  1.000
scenario        10 | semble     90%  100%  100%  0.933
themble: latency median 128ms p95 153ms | k=5 text output median 1290.5B mean 1680B
semble: latency median 636ms p95 719ms | k=5 text output median 3105.5B mean 3064B
themble better: 9 semble better: 6 tie: 85
```

## Notes

- themble leads or ties every category, never loses.
- Latency: themble ~5× faster (128ms vs 636ms median).
- Output size: themble ~60% less (1290B vs 3105B median).
- Head-to-head: 9 better / 6 worse / 85 tie.
