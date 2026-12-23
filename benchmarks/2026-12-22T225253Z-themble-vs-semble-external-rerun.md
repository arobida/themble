# Themble vs Semble external rerun

- **Date (UTC):** 2026-12-22T225253Z
- **Context:** Pinned six-repository dev and holdout evaluation with target/release first on PATH.
- **Command:** `python3 scripts/compare_semble.py /Users/arobida/.cache/themble-eval docs/eval_external.json`
- **Git:** 8d8ca21 (dirty (2 files))

## Results

```
cat              n | tool       R@1   R@5  R@10    MRR
all            120 | themble    78%   97%   98%  0.860
all            120 | semble     78%   96%   99%  0.852
exact_symbol    36 | themble   100%  100%  100%  1.000
exact_symbol    36 | semble     94%  100%  100%  0.968
nl_feature      66 | themble    70%   95%   98%  0.814
nl_feature      66 | semble     74%   95%  100%  0.836
repo:cobra      20 | themble    90%  100%  100%  0.935
repo:cobra      20 | semble     90%  100%  100%  0.950
repo:fd         20 | themble    65%   95%   95%  0.767
repo:fd         20 | semble     70%   95%  100%  0.794
repo:gson       20 | themble    75%   90%   95%  0.833
repo:gson       20 | semble     70%   90%   95%  0.781
repo:requests   20 | themble    85%  100%  100%  0.917
repo:requests   20 | semble     85%  100%  100%  0.912
repo:sinatra    20 | themble    90%  100%  100%  0.938
repo:sinatra    20 | semble     70%  100%  100%  0.833
repo:zustand    20 | themble    65%   95%  100%  0.773
repo:zustand    20 | semble     80%   90%  100%  0.843
scenario        18 | themble    67%   94%   94%  0.752
scenario        18 | semble     56%   89%   94%  0.682
split:dev       80 | themble    79%   96%   99%  0.864
split:dev       80 | semble     81%   95%   99%  0.872
split:holdout   40 | themble    78%   98%   98%  0.852
split:holdout   40 | semble     70%   98%  100%  0.814
themble: latency median 149ms p95 286ms | k=5 text output median 2727.5B mean 4358B
semble: latency median 749ms p95 773ms | k=5 text output median 3423.0B mean 4996B
themble better: 15 semble better: 15 tie: 90
  diff #156 [nl_feature] 'infer state type from initial state plus actions': themble=8 semble=7
  diff #157 [nl_feature] 'prevent setting state during server-side rendering': themble=4 semble=7
  diff #173 [nl_feature] 'instantiate objects without calling a constructor': themble=6 semble=3
  diff #180 [scenario] 'read several concatenated JSON documents from one input': themble=1 semble=9
  diff #191 [nl_feature] 'make printed paths clickable links in the terminal': themble=None semble=10
```
