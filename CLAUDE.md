# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Development

Blood 0.0.22 package (`package.blood`, entry `themble.main`) with a Tree-sitter C shim (`csrc/shim.c`, `tools/build-native.sh`) and `m2v_bd` Model2Vec encoder.

```bash
blood pkg fetch
./tools/build-native.sh
blood check
blood test                                       # unit tests live inline (`test "..."`) across *.blood
blood test -k "<substring>"                      # single test subset
blood build --release -o themble
python3 tools/smoke.py
```

First run downloads the default dense embedder `minishlab/blink-code-16M-int8` and sparse model `minishlab/shimmer` via `curl` (`m2v-bd`). `find-pattern` shells out to the external `ast-grep` binary.

## Architecture

Search pipeline (the core path):
`walker.blood` (gitignore-aware walk) → `chunking.blood` (Tree-sitter AST chunks via `ast.blood` + `csrc/shim.c`) → `index.blood` (`build_index` builds `CodeIndex` with BLAKE3-verified incremental snapshots: learned sparse index (`minishlab/shimmer`) + Model2Vec static embeddings via `models.blood`, plus `DependencyGraph`) → `search.blood` / `search_rank.blood` (RRF fusion, query-type alpha weighting, definition/stem/file-coherence/sibling/graph boosts, noise penalties) → `text_outline.blood` / `search_cli.blood` printers (`--outline`, `--compact`, `--group`, `--json`, `--strip`).

Other subcommands: `tree.blood` (map with top-level symbols), `graph*.blood` (`deps` / `impact` import graph, `--dot`, `--tree`), `plan.blood` (candidate starting points with confidence), `digest.blood` (build/test/CI log compression; per-tool format detection), `pattern.blood` (`ast-grep` wrapper), `text_tokens.blood`/`stats.blood`. Git URLs passed as `path` are shallow-cloned (`remote.blood`).

Retrieval quality is tracked on pinned external repos with `python3 scripts/bench.py ./themble ~/.cache/themble-eval docs/eval_external.json` (tune only on its dev split) and on this repo with `python3 scripts/bench.py ./themble . docs/eval_set_100.json`.

## Using themble in this repo

In this repo, use `themble` (this project's own binary) for code search, not `semble`; it replaces the global semble rule here.

@AGENTS.md
