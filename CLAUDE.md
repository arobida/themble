# themble Agent Instructions

Use `themble` to keep code exploration and build logs small.

## Exploration Flow

Prefer the smallest useful command.

```bash
themble tree . --symbols                     # step 0: codebase map (replaces ls -R, 4×–747× cheaper)
themble plan "<task>" . -k 5                 # optional 0.5: ambiguous task / new repo
themble search "<feature>" . --outline -k 8  # pass 1: structural overview
themble search "<feature-or-symbol>" . --compact -k 8
themble deps   <file> . --tree   # what file imports (ASCII tree, cycle-aware)
themble impact <file> . --tree   # who depends on file (reverse tree)
```

Start with `tree --symbols` on a new repo — gitignore-aware, ~150 ms. Use `plan` when the starting point is still unclear. Treat `Confidence: low` candidates as leads, not facts. If the feature or symbol is already known, skip `tree`/`plan` and go straight to `search --outline` or `search --compact`.

`tree` options: `-d` (dirs only), `--max-depth N`, `--symbols` (top-level fn / struct / class), `--lang rust,python` (filter).

## Token Discipline

- Do not start by opening whole files.
- Do not use `--json` or chunk bodies unless compact results are insufficient.
- Search with natural-language feature descriptions before guessing symbol names.
- Pass a directory path to search commands, not a single file path.
- Use `deps` and `impact` before editing shared or central files.
- Set `THEMBLE_MODEL_PATH` (takes precedence) or pass `--model <repo-or-path>` to override the default embedder. Default: `minishlab/blink-code-16M-int8`.
- Fall back to raw `grep`, `cat`, `find`, or `ls` only when `themble` is insufficient.

## Build And Test Output

Always pipe noisy commands through `themble digest`.

```bash
cargo build 2>&1   | themble digest
cargo test 2>&1    | themble digest
pnpm install 2>&1  | themble digest
pytest 2>&1        | themble digest
gradle test 2>&1   | themble digest
tsc --noEmit 2>&1  | themble digest
go test ./... 2>&1 | themble digest
ruff check . 2>&1  | themble digest
mypy . 2>&1        | themble digest
make 2>&1          | themble digest
swift build 2>&1   | themble digest
gh run view <id> --log-failed | themble digest
```

`digest` keeps errors, file locations, tracebacks, panic stacks, and failed CI bodies. It only collapses progress noise.

## Reporting

When summarizing work, keep it short:

- files changed
- key behavior change
- verification command
- remaining risk or low-confidence area

Do not quote fixed whole-session savings unless a workflow benchmark was run. It is okay to cite measured command-level savings, such as `digest` fixture results or byte counts from `wc -c`.
