<!-- Keywords: code search, semantic code search, AI agent, LLM, learned sparse retrieval, embeddings, tree-sitter, AST, dependency graph, impact analysis, Blood, CLI, Claude Code, Codex, Cursor, grep replacement, token reduction, potion-code, model2vec, hybrid search, RRF, build output digest, CI log compression, korean code search, 한글 코드 검색 -->

<h2 align="center"> themble<br/> Fast and Accurate Code Search for Agents — in Blood<br/> <sub>Replaces grep / cat / read / ls and compresses build & CI output. Up to <b>-99%</b> tokens.</sub> </h2>

<div align="center">

<p> <a href="https://opensource.org/licenses/MIT"><img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT"></a> <a href="https://github.com/anomalyco/blood"><img src="https://img.shields.io/badge/blood-0.0.28-crimson.svg" alt="Blood"></a> <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux-blue.svg" alt="Platform"> <a href="#benchmarks"><img src="https://img.shields.io/badge/agent%20tokens-up%20to%20--99%25-brightgreen.svg" alt="Token savings"></a> <a href="./README.ko.md"><img src="https://img.shields.io/badge/%ED%95%9C%EA%B5%AD%EC%96%B4-README.ko.md-blue.svg" alt="한국어"></a> </p>

<p> <a href="#quickstart">Quickstart</a> • <a href="#search">Search</a> • <a href="#tree">Tree</a> • <a href="#digest">Digest</a> • <a href="#dependency-graph">Deps / Impact</a> • <a href="#how-it-works">How it works</a> • <a href="#benchmarks">Benchmarks</a> </p>

</div>

`themble` is a [Blood](https://github.com/anomalyco/blood) port and superset of [MinishLab/semble](https://github.com/MinishLab/semble) built for AI coding agents. It returns the exact code chunks an agent needs, prints a token-cheap codebase tree instead of `ls -R`, and compresses 3 MB CI logs into 35 KB. One single binary, no daemon, no API keys, no GPU. Hybrid learned-sparse + [Model2Vec](https://github.com/MinishLab/model2vec) static embeddings (`m2v-bd`) with code-aware reranking, plus a dependency graph, AST chunking, and a `digest` pipeline for build / test / CI output.

## Quickstart

### Install or upgrade

Install the latest release on macOS (Apple silicon) or Linux (`x86_64` / `arm64`):

```bash
curl -fsSL https://github.com/arobida/themble/releases/latest/download/install.sh | sh
```

The installer verifies the release SHA-256 checksum. It upgrades the `themble` already on your `PATH`, or installs to `~/.local/bin` when themble is not installed. Re-run the same command to upgrade, or use the CLI command:

```bash
themble upgrade          # upgrade this binary
themble upgrade --check  # check without installing
```

Use `--bin-dir DIR` to choose another target, `--version VERSION` to pin a release, or `--force` to reinstall. `themble upgrade` accepts the same options and downloads the same verified installer.

The CLI also carries the bundled `themble` agent skill. Install it in the current project, or in your home directory with `--global`:

```bash
themble install-skill          # write .agents/skills/themble and .claude/skills/themble
themble install-skill --check  # report a missing or older skill; exit 1 if work is needed
themble install-skill --force  # replace an existing skill
```

`install-skill` upgrades an older installed skill to the bundled version and leaves a newer one alone.

```bash
curl -fsSL https://github.com/arobida/themble/releases/latest/download/install.sh -o install.sh
sh install.sh --bin-dir ~/.local/bin --version 0.22.3
```

On first run, the default embedding model `minishlab/blink-code-16M-int8` and sparse model `minishlab/shimmer` are downloaded from HuggingFace via `curl`.

### Build from source

Build with Blood 0.0.28 and Clang 16+:

```bash
git clone https://github.com/arobida/themble.git && cd themble
blood pkg fetch
blood --frozen build themble_cli.main --release -o themble
```

Put `./themble` on your `PATH`.

To use themble as a Blood library, add it to your `package.blood`, then run `blood pkg lock`:

```blood
    deps: [
        Dep { name: "themble", source: .Git { url: "https://github.com/arobida/themble.git", tag: "v0.22.3" }, caps: [.Clock, .Env, .Fs, .Process, .Scheduler, .Stdio], allow_ffi: true }
        Dep { name: "themble_grammars", source: .Git { url: "https://github.com/arobida/themble-grammars.git", tag: "v0.4.2" }, allow_ffi: true }
    ]
    grants: [
        Grant { via: ["themble", "m2v_bd"], source: .Git { url: "https://github.com/arobida/m2v-bd.git" }, caps: [.Env, .Fs, .Process, .Scheduler] }
        Grant { via: ["themble", "walk"], source: .Git { url: "https://github.com/anomalyco/blood.git", path: "pkg/walk" }, caps: [.Env, .Fs], allow_ffi: true }
    ]
```

```bash
# Map the codebase (replaces ls -R)
themble tree ./my-project --symbols

# Find code by what it does (replaces grep + cat)
themble search "how is auth handled" ./my-project --outline

# Compress build / CI output before reading it
cargo build 2>&1 | themble digest
gh run view <id> --log-failed | themble digest
```

For agent integration (Claude Code, Codex, Cursor), see [Agent integration](#agent-integration).

## Main Features

- **Fast**: indexes the local repo (22 files) in \~150 ms, \~10 s on 1,600 files. Static embedder — no transformer forward pass at query time.
- **Token-efficient**: `tree` collapses `ls -R` by **4×–747×**; `--outline` is **-47%** vs full output; `digest` reaches **-98.9%** on real GitHub Actions logs.
- **Hybrid retrieval**: learned sparse (`minishlab/shimmer`) + dense Model2Vec embeddings fused with RRF, then reranked with definition / identifier-stem / file-coherence boosts and noise penalties.
- **Dependency graph**: `deps` / `impact` show what a file imports, defines, and what changes if you touch it. Optional Graphviz `--dot` output.
- **Build / CI compression**: `digest` auto-detects cargo, pnpm/npm/yarn/bun, tsc, pytest, go test, gradle, ruff, mypy, clang/gcc/cmake/make/swiftc, GitHub Actions.
- **Single binary**: no Python, no daemon, no API keys. Runs on CPU.

## Search

`--lang` accepts case-insensitive language names and extensions. `--path` (alias `--path-filter`) matches a relative file or directory, not an arbitrary substring. In compact output, `sig:` and `preview:` provide context when there is no literal `L<n>:` match.

```bash
themble search "auth flow" ./my-project --outline    # pass 1: structural overview
themble search "loginWithEmail" ./my-project --compact   # pass 2: matching lines
themble search "auth" . --lang rust,py --path src,lib     # both filters must match
themble search "save model" https://github.com/MinishLab/model2vec   # git URL
```

`path` defaults to the current directory; git URLs are accepted (cloned shallow).

### Output modes

| Mode | Output | Token cost vs `--compact` | When to use |
| --- | --- | --- | --- |
| `--outline` | One signature line per chunk | **-47%** | First-pass structural scan |
| `--group` | Directory grouping + match lines capped at 3 (`+N` overflow) | \-47% | Many match lines per chunk |
| `--compact` | Score + path + every matching line | baseline | Precision scan |
| `--json --strip` | Chunk bodies (comments stripped) | +800% | Tooling / pipeline integration |
| `--json` | Chunk bodies (raw) | +900% | Tooling / pipeline integration |

**Recommended:** `--outline` to overview → `--compact` to narrow → `--json --strip` only if the chunk body itself is needed.

### `find-related`

Given a `file:line` from a previous search result, returns chunks semantically similar to that location.

```bash
themble find-related src/auth.rs 42 ./my-project
```

### `plan`

When the agent doesn't know where to start, `plan` runs a small search and prints a recommended sequence of `--outline` / `--group` / `--compact` / `deps` / `impact` commands.

```bash
themble plan "fix auth flow bug" ./my-project -k 5
```

`plan` is a guardrail, not an oracle: low-confidence candidates are leads, not facts. Skip it when the symbol or feature name is already known.

### `--model`

All search-side commands accept `--model <hf-repo-or-local-path>` to override the default embedder. The `THEMBLE_MODEL_PATH` environment variable, when set, takes precedence over `--model`. `THEMBLE_SPARSE_MODEL_PATH` overrides the sparse model (default `minishlab/shimmer`).

### Local index cache

Local opens walk the current files and hash their contents, including eligible untracked files. They reuse unchanged syntax records and model-specific vectors, then rebuild graph edges and search indexes. `tree`, `deps`, and `impact` need no models. Temporary Git clones are not cached.

The user cache stores paths, spans, scope headers, imports, symbols and vectors, not source bodies. Treat it as private. Set `THEMBLE_CACHE_STATS=1` to print parse and document-encoding counts on stderr. `THEMBLE_CACHE_DIR` overrides the cache base directory; keep it outside the checkout.

To clear the index, stop running other `themble` commands first. Only recognized Blood index cache files are removed; the next open rebuilds them:

```sh
themble clear index
themble clear savings
themble clear all
```

Index files live under `$THEMBLE_CACHE_DIR/index`, or `$HOME/.cache/themble/index` by default. Savings live at `$HOME/.themble/savings.jsonl`, with the existing `.semble` migration retained. Missing files are harmless. Clearing never recursively removes directories, models, clones, or unrelated files, and refuses symlinked directory paths. `clear orphans` is unsupported because cached roots are hashed without reverse metadata.

### Supported file types

```sh
themble file-types
themble file-types --content docs config
```

`file-types` prints JSON with sorted, dot-prefixed extensions grouped by `code`, `docs`, and `config` (default: all groups). `--content` accepts one or more of these groups or `all`; it filters this listing only, not search. The listing reflects Themble's actual walker: docs contain `.md`, config contains `.json`, `.toml`, `.yaml`, and `.yml`; HTML remains code. Use `--include-text-files` on search/tree commands to include docs and config.

See [the Semble 0.9.2 CLI comparison](docs/cli-upstream-comparison.md) for deliberate compatibility differences.

## Tree

`themble tree` prints the codebase file tree using the same gitignore-aware index as `search`. It exists because `ls -R` on a real project explodes into tens or hundreds of thousands of tokens (`.git/`, `target/`, `node_modules/` all included). Measured on real repos:

| Project | `themble tree` | `ls -R` | Reduction |
| --- | --- | --- | --- |
| this repo (Rust + `target/`) | **533 B** | 398,101 B | **747×** |
| 6,693-file Python backend | **3,950 B** | 254,066 B | **64×** |
| 325-file ML training repo | 838 B | 7,522 B | 9× |

```bash
themble tree                              # current directory
themble tree -d                           # directories only
themble tree --max-depth 2                # cap depth
themble tree --symbols                    # append top-level symbols per file
themble tree --lang rust,python           # filter by language
```

## Digest

`themble digest` collapses build / test / install / CI output. Errors, file:line:col, tracebacks, panic stacks, and failed-step bodies are always preserved — only progress lines collapse to counts.

```bash
cargo build 2>&1            | themble digest
pnpm install 2>&1           | themble digest
pytest 2>&1                 | themble digest
gh run view <id> --log-failed | themble digest
```

Measured on 15 real-world fixtures:

| Fixture | Raw → digest | Savings |
| --- | --- | --- |
| `cargo build` (clean, 218 crates) | 7,611 B → 59 B | **-99.2%** |
| `cargo test` (45 passing) | 3,368 B → 369 B | \-89.0% |
| `pnpm install` | 1,323 B → 349 B | \-73.6% |
| `tsc` (13 errors, 5 codes) | 1,085 B → 648 B | \-40.3% |
| `pytest` (4 failures) | 2,762 B → 2,330 B | \-15.6% |
| **GitHub Actions log (rust-lang/rust failed CI, real)** | **3.3 MB → 35 KB** | **-98.9%** ⭐ |
| `go test` (with panic + stack) | 1,034 B → 475 B | \-54.1% |
| `gradle test` (2 failures) | 1,232 B → 522 B | \-57.6% |
| `ruff` / `mypy` / `clang` / `cmake` / `swift` | varies | \-3% to -30% |
| **TOTAL (15 fixtures)** | **3.33 MB → 43 KB** | **-98.7%** |

Auto-detection covers cargo, pnpm/npm/yarn/bun, tsc, pytest, go test, gradle, ruff, mypy, clang/gcc/cmake/make/swiftc, GitHub Actions. Force a handler with `--format <name>`; inspect with `--show-format`.

## Dependency graph

```bash
themble deps   src/auth.rs ./my-project                  # what this file imports / defines (flat)
themble deps   src/auth.rs ./my-project --tree           # transitive imports as ASCII tree
themble deps   src/auth.rs ./my-project --tree --max-depth 3
themble deps   src/auth.rs ./my-project --dot | dot -Tpng > deps.png
themble impact src/auth.rs ./my-project                  # who depends on this file (flat list)
themble impact src/auth.rs ./my-project --tree           # reverse-dependency tree
themble impact src/auth.rs ./my-project --dot | dot -Tpng > impact.png
```

`--tree` (v0.9.1+) renders forward (`deps`) or reverse (`impact`) dependencies as an ASCII tree with cycle detection (repeated nodes marked `(cycle)`) and `--max-depth N` truncation (`…`). No external tool required, agent-readable.

`impact` is intended to be run before edits to a shared module to avoid surprises.

### `find-pattern`

Thin wrapper around `ast-grep` for structural queries that semantic search can't express:

```bash
themble find-pattern 'fn $name($$$)' . --lang rust --compact
```

Requires `ast-grep` installed (`brew install ast-grep` or `cargo install ast-grep`).

## Encode

`themble encode` exposes the embedding model as a CLI for scripting and debugging:

```bash
themble encode "search result scoring"            # one vector → JSON array
echo -e "auth\nlogin\ntoken" | themble encode     # stdin, one sentence per line
themble encode "x" --model minishlab/potion-multilingual-128M
```

## MCP server

`themble mcp` gives agents `search` and `find_related` as tools, over stdin and stdout.

```bash
themble install                # list the agents found; changes nothing
themble install claude codex   # add the server to these agents' settings
themble install all            # or to every agent found
themble uninstall all          # take it out again
```

It knows Claude Code, Codex, Cursor, Gemini CLI, Antigravity, Copilot, VS Code, Windsurf, Zed, opencode, Kilo, Kiro, Cline, Qwen, Grok, Pi, Reasonix, Command Code and ZCode. Only the `themble` entry changes; comments and other settings stay. The previous version of each changed file is kept beside it as `.themble-backup`. The entry uses the full path of the `themble` on your `PATH`, or the one given with `--command`.

For any other agent, set the command to `themble` with the argument `mcp`. `repo` defaults to the folder the server starts in, and also accepts `https://` git URLs, which are cloned once and removed when the server stops. The other commands stay CLI-only.

## Agent integration

Append a snippet like the following to your project-root `CLAUDE.md` or `AGENTS.md`. It works for Claude Code, Codex, Cursor (`.cursorrules`), Aider, and OpenHands.

```markdown
## Code search and exploration

Use `themble` instead of `ls -R`, `grep`, `cat`:

​```bash
themble tree . --symbols                         # codebase map (cheap)
themble search "<feature or symbol>" . --outline # pass 1
themble search "<feature or symbol>" . --compact # pass 2
themble deps   <file> .                          # what file imports / defines
themble impact <file> .                          # files affected by changes
​```

Compress noisy command output before reading it:

​```bash
cargo build 2>&1 | themble digest
pnpm install 2>&1 | themble digest
gh run view <id> --log-failed | themble digest
​```
```

`themble savings` shows estimated tokens saved across past searches.

## How it works

`themble` chunks every file with `tree-sitter` at function / class / module boundaries (line-based fallback for unsupported languages), then scores every query with two complementary retrievers: static [Model2Vec](https://github.com/MinishLab/model2vec) embeddings (default `minishlab/blink-code-16M-int8`) for semantic similarity, and a learned sparse model (default `minishlab/shimmer`) for lexical matches on identifiers and API names. Score lists are fused with Reciprocal Rank Fusion.

After fusion, results are reranked with code-aware signals:

<details> <summary><b>Ranking signals</b></summary>

- **Adaptive weighting.** Symbol-like queries (`Foo::bar`, `_private`, `getUserById`) get more lexical weight; natural-language queries stay balanced.
- **Definition boosts.** Chunks that define the queried symbol (a `class`, `def`, `func`, etc.) outrank chunks that merely reference it.
- **Identifier stems.** Query tokens are stemmed and matched against identifier stems. Querying `parse config` boosts chunks containing `parseConfig`, `ConfigParser`, or `config_parser`.
- **File coherence.** When multiple chunks of a file match, the file is boosted so the top result reflects file-level relevance.
- **Sibling-chunk boost.** Chunks adjacent to a top hit get a small boost — definitions and their helpers usually cluster.
- **Dependency boost.** Chunks in files imported by a top hit get boosted so call-chain context surfaces.
- **Noise penalties.** Test files, `compat/` / `legacy/` shims, example code, and `.d.ts` declaration stubs are down-ranked so canonical implementations surface first.

</details>

The embedder is fully static (vocab embedding lookup → mean pool → SIF weighting → L2 normalize). All of this runs in milliseconds on CPU.

## Benchmarks

### Retrieval quality — 120 queries on 6 GitHub repos

Hand-labelled queries (exact symbols, natural-language features, scenarios) against pinned commits of [requests](https://github.com/psf/requests), [cobra](https://github.com/spf13/cobra), [zustand](https://github.com/pmndrs/zustand), [gson](https://github.com/google/gson), [fd](https://github.com/sharkdp/fd), [sinatra](https://github.com/sinatra/sinatra). Ranking is tuned only on the dev split (the first four). Default models `minishlab/blink-code-16M-int8` (dense) + `minishlab/shimmer` (sparse).

| Split | n | R@1 | R@5 | R@10 | MRR |
| --- | --- | --- | --- | --- | --- |
| all | 120 | 78% | 96% | 98% | 0.858 |
| dev | 80 | 79% | 95% | 99% | 0.862 |
| holdout | 40 | 78% | 98% | 98% | 0.851 |

| Category | n | R@1 | R@5 | R@10 | MRR |
| --- | --- | --- | --- | --- | --- |
| exact_symbol | 36 | 100% | 100% | 100% | 1.000 |
| nl_feature | 66 | 70% | 95% | 98% | 0.813 |
| scenario | 18 | 67% | 89% | 94% | 0.740 |

| Repo | n | R@1 | R@5 | R@10 | MRR |
| --- | --- | --- | --- | --- | --- |
| requests | 20 | 85% | 100% | 100% | 0.917 |
| cobra | 20 | 90% | 100% | 100% | 0.935 |
| zustand | 20 | 65% | 90% | 100% | 0.762 |
| gson | 20 | 75% | 90% | 95% | 0.833 |
| fd | 20 | 65% | 95% | 95% | 0.764 |
| sinatra | 20 | 90% | 100% | 100% | 0.938 |

Reproduce: `python3 scripts/bench.py ./themble ~/.cache/themble-eval docs/eval_external.json` (clones the repos on first run). Query set: `docs/eval_external.json`.

### Indexing and query latency by repo size

These timings predate the incremental index.

| Repo size (code files) | Indexing + first query |
| --- | --- |
| 22 (this repo) | **\~0.15 s** |
| 57–120 | \~0.3–0.7 s |
| 1,600 | \~10 s |

`digest` is independent of repo size: 3.3 MB CI log → 35 KB in **\~20 ms**.

### Token efficiency vs native shell tools

Measured on real projects:

| Operation | `themble` | Native | Reduction |
| --- | --- | --- | --- |
| **Codebase map** (this repo) | `tree` **533 B** | `ls -R` 398 KB | **747×** |
| **Codebase map** (6,693-file Python backend) | `tree` **3,950 B** | `ls -R` 254 KB | **64×** |
| **Codebase map** (325-file Python repo) | `tree` 838 B | `ls -R` 7,522 B | 9× |
| **Code chunk lookup** (`--outline` vs `--compact`) | \-47% | baseline | \-47% |
| **Build log** (`cargo build` clean) | `digest` 59 B | raw 7,611 B | **-99.2%** |
| **CI failure log** (real GitHub Actions, rust-lang/rust) | `digest` 35 KB | raw 3.3 MB | **-98.9%** ⭐ |
| **15-fixture aggregate** | `digest` 43 KB | raw 3.33 MB | **-98.7%** |

> Agents using `grep + cat + ls -R` spend most of their context window on irrelevant code and noise. `themble` returns only what matters and compresses the rest.

## Supported languages

**27 languages (28 grammar IDs) with tree-sitter grammar support (themble-grammars v0.4.1), plus 5 native pure-Blood parsers (SQL, Blood, SCSS/Sass, Vue, Svelte) — 100% structural coverage across all 31 languages in `walker.blood`:**

| Language | Search | AST chunking | Dependency graph | AST symbol extraction |
| --- | --- | --- | --- | --- |
| Rust | ✓ | ✓ | ✓ | ✓ |
| Python | ✓ | ✓ | ✓ | ✓ |
| JavaScript / TypeScript / TSX | ✓ | ✓ | ✓ | ✓ |
| Go | ✓ | ✓ | ✓ | ✓ |
| Java | ✓ | ✓ | ✓ | ✓ |
| C / C++ | ✓ | ✓ | ✓ | ✓ |
| Kotlin | ✓ | ✓ | ✓ | ✓ |
| Ruby | ✓ | ✓ | ✓ | ✓ |
| PHP | ✓ | ✓ | ✓ | ✓ |
| Swift | ✓ | ✓ | ✓ | ✓ |
| C# | ✓ | ✓ | ✓ | ✓ |
| Bash | ✓ | ✓ | ✓ | ✓ |
| Lua | ✓ | ✓ | ✓ | ✓ |
| Scala | ✓ | ✓ | ✓ | ✓ |
| Haskell | ✓ | ✓ | ✓ | ✓ |
| Zig | ✓ | ✓ | ✓ | ✓ |
| Elixir | ✓ | ✓ | ✓ | ✓ |
| Dart | ✓ | ✓ | ✓ | ✓ |
| HTML | ✓ | ✓ | ✓ (resources) | ✓ |
| CSS | ✓ | ✓ | ✓ (`@import`) | ✓ |
| JSON / TOML / YAML | ✓ | ✓ | — | ✓ |
| Markdown | ✓ | ✓ | — | ✓ |
| SQL | ✓ | ✓ (native) | ✓ (includes) | ✓ (DDL/CTE) |
| Blood | ✓ | ✓ (native) | ✓ (`use`) | ✓ |
| SCSS / Sass | ✓ | ✓ (native) | ✓ (`@use`/`@forward`/`@import`) | ✓ |
| Vue / Svelte | ✓ | ✓ (native) | ✓ (script/style) | ✓ |
| Markdown inline | ✓ | line-based | — | — |
| Other | ✓ | line-based | — | — |

**Walker recognizes 43+ file extensions** including `.rs`, `.py`, `.js`, `.ts`, `.tsx`, `.go`, `.java`, `.c`, `.cpp`, `.h`, `.kt`, `.rb`, `.php`, `.swift`, `.cs`, `.sh`, `.bash`, `.html`, `.css`, `.json`, `.yaml`, `.yml`, `.toml`, `.lua`, `.md`, `.zig`, `.ex`, `.exs`, `.dart`, `.hs`, `.scala`, `.sql`, and others.

**Note:** AST structural chunking and symbol rules cover the 20 code languages plus HTML, CSS, JSON, TOML, YAML, and Markdown. SQL, Blood, SCSS/Sass, and Vue/Svelte use a zero-FFI pure-Blood parser layer (`scanner.blood`, `native_parse.blood`, `sql_parse.blood`, `blood_parse.blood`, `scss_parse.blood`, `sfc_parse.blood`) so every language recognized by `walker.blood` has structural chunking and symbol extraction. HTML resource references, CSS `@import`, SCSS `@use`/`@forward`/`@import` (with `_partial` resolution), SQL includes, Blood `use`, and Vue/Svelte script/style imports feed dependency graphs. Config, document, SQL, Blood, SCSS/Sass, and Vue/Svelte symbols also appear in `tree --symbols`.

## License

MIT

## Acknowledgements

- [MinishLab/semble](https://github.com/MinishLab/semble) — original Python implementation by Stéphan Tulkens and Thomas van Dongen. `themble` is a Blood port + superset of their work.
- [Model2Vec](https://github.com/MinishLab/model2vec) and [model2vec-rs](https://github.com/MinishLab/model2vec-rs) — static distillation framework powering the embedder.
- Embedding model: `minishlab/blink-code-16M-int8`.
