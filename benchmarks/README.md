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
scripts/record_benchmark.sh "themble external eval" \
  "re-check R@1 after ranking change" -- \
  python3 scripts/bench.py ./themble ~/.cache/themble-eval docs/eval_external.json

scripts/record_benchmark.sh "themble vs semble external" \
  "head-to-head on pinned outside repos" -- \
  python3 scripts/compare_semble.py ~/.cache/themble-eval docs/eval_external.json
```

## Related

- `docs/eval_external.json` — the eval set (source of truth): 120 queries over 6 GitHub repos, never this one, cloned at pinned commits on first run; tune on `split:dev`, confirm on `split:holdout`
- `docs/benchmark_100.md` — historical model-swap comparison on this repo (its query set was removed; see git history)
- `scripts/bench.py` — themble solo R@1/5/10 + MRR
- `scripts/compare_semble.py` — themble vs semble head-to-head
