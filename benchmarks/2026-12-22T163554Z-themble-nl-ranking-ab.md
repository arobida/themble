# themble NL ranking A/B — 100-query eval

- **Date (UTC):** 2026-12-22T163554Z
- **Context:** Assess natural-language query improvements (adaptive alpha, stopword-stripped matching, token-boundary match lines). "Before" = HEAD `2a7dc68`, "after" = working tree (4 files modified). Same eval set, release binary, this repo as corpus.
- **Command:** `python3 scripts/bench.py target/release/themble . docs/eval_set_100.json` (run twice: HEAD vs working tree)
- **Git:** 2a7dc68 (dirty, 4 files)

## Results

| cat | n | R@1 before→after | MRR before→after |
|---|---|---|---|
| all | 100 | 81% → **84%** | 0.861 → **0.879** |
| nl_feature | 40 | 80% → 82% | 0.870 → 0.886 |
| scenario | 10 | 90% → **100%** | 0.950 → **1.000** |
| korean | 10 | 40% → 50% | 0.506 → 0.579 |
| exact_symbol | 30 | 100% → 100% | 1.000 → 1.000 |
| acronym | 10 | 60% → 60% | 0.671 → 0.671 |

Latency flat: 128ms → 126ms median.

### Before (HEAD 2a7dc68)

```
cat              n    R@1    R@5   R@10    MRR
all            100    81%    94%    97%  0.861
acronym         10    60%    80%    90%  0.671
exact_symbol    30   100%   100%   100%  1.000
korean          10    40%    70%    90%  0.506
nl_feature      40    80%    98%    98%  0.870
scenario        10    90%   100%   100%  0.950
```

### After (working tree, final)

```
cat              n    R@1    R@5   R@10    MRR
all            100    84%    94%    97%  0.879
acronym         10    60%    80%    90%  0.671
exact_symbol    30   100%   100%   100%  1.000
korean          10    50%    70%    90%  0.579
nl_feature      40    82%    98%    98%  0.886
scenario        10   100%   100%   100%  1.000
```

## Notes

- +3 R@1, +0.018 MRR, no exact-symbol regression, no latency cost.
- First run regressed `exact_symbol` 100%→97%: bare lowercase query `tokenize` was reclassified "prose" (alpha 0.5→0.7), diluting sparse signal. Fixed by requiring prose to be multi-word. Re-benchmark restored 100%.
- Per-query: 4 moved to rank 1 (nl×2, korean×1, scenario×1); `tokenize` regressed then recovered.
- Acronym flat — untouched by these changes (needs synonym/acronym expansion).
