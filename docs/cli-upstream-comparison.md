# Remaining CLI commands: semble 0.9.2

Comparison baseline: MinishLab/semble tag `v0.9.2`, commit
[`3d5e0084de5dc2766f2941a9b0e9d4dcb007b2a0`](https://github.com/MinishLab/semble/tree/3d5e0084de5dc2766f2941a9b0e9d4dcb007b2a0).
Reviewed `src/semble/cli.py` and `src/semble/cache.py`. This is a targeted CLI
comparison, not a refreshed audit of all upstream behavior.

| Upstream command/option | Blood implementation scope |
|---|---|
| `file-types`, default all content types | JSON object listing extensions actually recognized by themble's walker. |
| `file-types --content code docs config all` (one or more) | Same selection names and JSON grouping; themble's smaller extension set is intentional. |
| `clear index` | Remove recognized Blood index cache files, not entire cache directories. |
| `clear savings` | Clear themble's existing savings history, using its existing location rather than upstream's cache location. |
| `clear all` | Index and savings only; keep downloaded models, remote clones and unrelated files. |
| `clear orphans` | Not supported: Blood index filenames hash source roots and have no reverse path metadata. Reject rather than guess which entries are orphaned. |

Upstream indexes many more extensions, and classifies HTML as documentation.
Themble retains its existing walker behavior: Markdown is opt-in documentation;
YAML, TOML and JSON are opt-in configuration; HTML remains included by default.
Listing support does not imply a dedicated tree-sitter grammar for every language.
No grammars or search content-selection options are added by this work.

Other CLI differences remain deliberate: themble keeps its compact/outline/group
formats, filters, graph/tree/pattern/planning/digest tools, explicit `mcp` entry
point and MCP-only installer. This change does not replace them with upstream's
`--format`, `--max-snippet-lines`, default MCP dispatch, HTTP transport or
installer integration types. Search-wide `--content` and multi-root queries
remain separate features, not prerequisites for these two commands.

## Reference fixtures

`fixtures/cli-upstream.json` records actual output from Python semble 0.9.2:
content listing/filtering, invalid choices, empty index/orphan clearing, and
savings clearing while unrelated files survive. Temporary paths are normalized.
These are comparison fixtures, not an assertion that themble supports upstream's
full language set or cache layout.

```sh
uv run --with semble==0.9.2 python tools/cli_reference.py
uv run --with semble==0.9.2 python tools/cli_reference.py --check
```

The generator isolates every clearing command in a fresh temporary cache.
Python is reference tooling only; the Blood CLI does not need Python.
