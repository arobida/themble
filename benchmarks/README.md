# Benchmarks

Every benchmark run is recorded here as `<timestamp>-<slug>.md`, with:

- **Date (UTC)** — when it ran
- **Context** — why it was run
- **Command** — exact command
- **Git** — commit + worktree state (dirty/clean)
- **Results** — raw output

## Record a run

```bash
scripts/record_benchmark.sh "<title>" "<why this was run>" -- <command> [args...]
```

Examples:

```bash
scripts/record_benchmark.sh "themble 100-query eval" \
  "re-check R@1 after ranking change" -- \
  python3 scripts/bench.py target/release/themble . docs/eval_set_100.json

scripts/record_benchmark.sh "themble vs semble" \
  "head-to-head retrieval quality" -- \
  python3 scripts/compare_semble.py . docs/eval_set_100.json

scripts/record_benchmark.sh "themble vs semble external" \
  "head-to-head on pinned outside repos" -- \
  python3 scripts/compare_semble.py ~/.cache/themble-eval docs/eval_external.json
```

## Related

- `docs/eval_set_100.json` — the 100-query eval set (source of truth)
- `docs/eval_external.json` — 120 queries over 6 outside repos, cloned at pinned commits on first run; tune on `split:dev`, confirm on `split:holdout`
- `docs/benchmark_100.md` — historical model-swap comparison (pre-tooling)
- `scripts/bench.py` — themble solo R@1/5/10 + MRR
- `scripts/compare_semble.py` — themble vs semble head-to-head
