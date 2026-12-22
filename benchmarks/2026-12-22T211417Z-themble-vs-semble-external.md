# themble vs semble external

- **Date (UTC):** 2026-12-22T211417Z
- **Context:** First head-to-head on 4 pinned outside repos
- **Command:** `python3 scripts/compare_semble.py /Users/arobida/.cache/themble-eval docs/eval_external.json`
- **Git:** cf19aa6 (dirty (1 files))

## Results

```
cat              n | tool       R@1   R@5  R@10    MRR
all             80 | themble    78%   96%   99%  0.856
all             80 | semble     81%   95%   99%  0.872
exact_symbol    24 | themble    96%  100%  100%  0.972
exact_symbol    24 | semble     92%  100%  100%  0.951
nl_feature      44 | themble    70%   95%  100%  0.821
nl_feature      44 | semble     80%   95%  100%  0.864
repo:cobra      20 | themble    90%  100%  100%  0.935
repo:cobra      20 | semble     90%  100%  100%  0.950
repo:gson       20 | themble    70%   90%   95%  0.800
repo:gson       20 | semble     70%   90%   95%  0.781
repo:requests   20 | themble    85%  100%  100%  0.917
repo:requests   20 | semble     85%  100%  100%  0.912
repo:zustand    20 | themble    65%   95%  100%  0.773
repo:zustand    20 | semble     80%   90%  100%  0.843
scenario        12 | themble    67%   92%   92%  0.753
scenario        12 | semble     67%   83%   92%  0.738
split:dev       40 | themble    88%  100%  100%  0.926
split:dev       40 | semble     88%  100%  100%  0.931
split:holdout   40 | themble    68%   92%   98%  0.786
split:holdout   40 | semble     75%   90%   98%  0.812
themble: latency median 151ms p95 295ms | k=5 text output median 2495.5B mean 4625B
semble: latency median 778ms p95 896ms | k=5 text output median 3420.5B mean 5775B
themble better: 8 semble better: 11 tie: 61
  diff #156 [nl_feature] 'infer state type from initial state plus actions': themble=8 semble=7
  diff #157 [nl_feature] 'prevent setting state during server-side rendering': themble=4 semble=7
  diff #173 [nl_feature] 'instantiate objects without calling a constructor': themble=6 semble=3
  diff #180 [scenario] 'read several concatenated JSON documents from one input': themble=1 semble=9
```
