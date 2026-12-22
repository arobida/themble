# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Development

Rust crate with one binary (`src/main.rs`, clap CLI) and a library (`src/lib.rs`) of the same name, `themble`.

```bash
cargo build 2>&1 | themble digest
cargo test 2>&1 | themble digest                 # unit tests live inline (#[cfg(test)]) in src/
cargo test <name_substring> 2>&1 | themble digest  # single test or module, e.g. cargo test digest::
cargo clippy 2>&1 | themble digest
cargo install --path .                           # update the `themble` on PATH after changes
```

First run downloads the default embedder `minishlab/blink-code-16M-int8` from HuggingFace. `find-pattern` shells out to the external `ast-grep` binary.

## Architecture

Search pipeline (the core path):
`file_walker` (gitignore-aware walk) → `chunking` (Tree-sitter AST chunks) → `index/` (`create_index_from_path` builds `ThembleIndex`: learned sparse index via `sparse.rs` (`minishlab/shimmer`) + Model2Vec static embeddings via `encoder.rs`) → `search.rs` (`search_sparse` / `search_hybrid`, RRF fusion) → `ranking/` (query-type alpha weighting, definition/identifier/file-coherence boosts, noise penalties) → `outline.rs` / `main.rs` printers (`--outline`, `--compact`, `--json`).

Other subcommands are mostly independent modules: `tree.rs` (map with top-level symbols), `graph.rs` (`deps` / `impact` import graph, `--dot`), `plan.rs` (candidate starting points with confidence), `digest.rs` (build/test/CI log compression; per-tool format detection), `tokens.rs`/`stats.rs`. Git URLs passed as `path` are shallow-cloned (`is_git_url`).

Retrieval quality is tracked by the 100-query eval in `docs/eval_set_100.json`, with results in `docs/benchmark_100.md` and the README Benchmarks section. Re-check it when changing chunking, ranking, or either model: `python3 scripts/bench.py <binary> <repo> docs/eval_set_100.json`. Also run it on outside repos with `~/.cache/themble-eval docs/eval_external.json` as the last two arguments; tune only on its dev split. Head-to-head vs `semble` (both on PATH): `python3 scripts/compare_semble.py . docs/eval_set_100.json`.

## Using themble in this repo

In this repo, use `themble` (this project's own binary) for code search, not `semble`; it replaces the global semble rule here.

@AGENTS.md
