# Search enrichment: finding the right code and ranking it first

Research proposal against `e23c3d8`. No changes or new performance results are claimed. See [Trim-2 integration](trim-2-integration.md) for query-conditioned line selection and learned scoring.

## Decision

Start with ranking diagnostics and source-boundary fixes. Then test a compact, scope-aware description alongside the original body, storing one vector per chunk. Keep the current models until we can tell whether a miss comes from retrieval, fusion, or reranking.

## What the existing benchmark tells us

The [external comparison](../../benchmarks/2026-12-23T062536Z-themble-vs-semble-external.md) reports these results on 120 queries across six pinned repositories:

| Measure | themble | semble |
|---|---:|---:|
| Overall R@1 / MRR | 78% / .860 | 78% / .852 |
| Natural language R@1 / R@5 / R@10 (66) | 70 / 95 / 98% | 74 / 95 / 100% |
| Exact symbol R@1 (36) | 100% | 94% |
| Scenario R@1 (18) | 67% | 56% |
| CLI median / p95 | 150 / 291 ms | 766 / 795 ms |

The natural-language gap at rank one is three answers. Equal R@5 suggests room to reorder results, but doesn't establish that both tools found the same answers. The [comparison script](../../scripts/compare_semble.py) deduplicates paths **after** requesting ten results. A wrong method in the right file counts as correct, and ten chunks can mean fewer than ten files. Add symbol/span fixtures before drawing conclusions about chunk quality.

## Correct the input before tuning scores

| Observation in the source | Proposed change and regression test |
|---|---|
| [Chunking](../../src/chunking.rs) skips comment siblings and ends each chunk at the next start. Adjacent small definitions can merge. | Track contiguous leading docs across attributes and decorators. Exclude trailing inline comments, module docs and license headers. Force separate chunks in Rust, JS and Python fixtures; assert ownership, exact source reconstruction, UTF-8 boundaries and line numbers. |
| [Walker](../../src/file_walker.rs), [chunker](../../src/chunking.rs) and [graph](../../src/graph.rs) route TSX through TypeScript. | Select TSX by extension in both parse paths. Test JSX inside an exported component, plus a plain `.ts` control. Preserve language filtering. |
| [Index creation](../../src/index/create.rs) chunks and builds the graph separately on a parse miss. The chunker recurses through only selected container shapes. | Share a syntax tree per changed file, not a persisted tree. Extract a list of symbols, signature spans, doc spans, scope and test flags per chunk. Add grammar-specific fixtures before enabling traits, namespaces or nested types. Retain fallback extraction for incomplete syntax. |

Reuse symbol metadata for [definition boosts](../../src/ranking/boosting.rs) and [outlines](../../src/outline.rs). Index a name to **all** matching chunks; disambiguate by scope and query rather than blindly promoting every definition. For oversized functions, compare statement-boundary children inheriting the parent signature against a single enriched vector. Track extra chunks and duplicate file hits.

## Representation experiments

[Dense encoding](../../src/index/create.rs) takes raw content; sparse enrichment already includes path context. Neither input explicitly uses the captured scope. Keep `Chunk.content` verbatim. Construct a bounded metadata string from the meaningful path suffix, enclosing type, original and split names, signature and first documentation sentence. Deduplicate repeated words and omit empty fields.

For the [dev query #173](../eval_external.json), “instantiate objects without calling a constructor”, a method inside `UnsafeAllocator.java` could gain the terms `UnsafeAllocator unsafe allocator` without changing the displayed method. Check whether it beats other methods in the same file, not just whether the file moves up.

1. **A:** Add only scope to sparse input. **B:** Add path and scope to dense input alone. **C:** Add names and docs to B. Compare each against the same corrected baseline.
2. **D:** Instead of prepending metadata, combine separately normalized vectors: `normalize((1-w) * body + w * metadata)`. Try `w = 0.15, 0.30`; fall back to the body for empty metadata. This controls dilution in long bodies but requires extra encoding. Compare indexing time and memory before storing a second searchable vector.
3. **E:** Independently test query weighting. Preserve the original query; compare a blend with a second view emphasizing identifiers and high document-frequency-adjusted terms. Keep negations and quoted strings intact. Cross the winning document variant with query weighting on/off to isolate interactions.

Use identical input builders for encoding and [cache pruning](../../src/index/create.rs). For blends, key on both inputs, weights, model and recipe version. Bump the [snapshot version](../../src/index/cache.rs) for changed parsing. Test warm reuse, deletion, scope-only edits, and [related search](../../src/index/mod.rs). Corpus-dependent document weights would invalidate unrelated vectors after edits; start with query-side statistics instead.

## Diagnose ranking before replacing it

[Search](../../src/search.rs) fuses dense and [learned sparse](../../src/sparse.rs) ranks, then applies file, query, sibling and graph logic before reranking and filtering. Log the target's rank and score after every stage, including absence. Record candidate IDs, raw scores and the first stage where the winner changes.

- **Absent from both pools:** investigate parsing and vocabulary. Test exact-token postings for rare identifiers only after measuring lexical overlap. BM25 cannot translate a Korean query into English identifiers with no shared terms.
- **Present but demoted by fusion:** replay the same candidates at reciprocal-rank constants 10, 20, 40 and 60. At 60, a single channel's rank 10 retains `61/70` of rank 1's score. This is not the final two-channel margin.
- **Demoted after fusion:** isolate each multiplier, then cap cumulative boosts. Graph insertion currently expands missing candidates; boosting existing ones is a separate experiment. Check high-degree utility files for false positives.

## Reproducible evaluation

Use the [GitHub-repo queries](../eval_external.json) for regressions. The [loader](../../scripts/evalset.py) executes all supplied queries, so create a dev-only manifest before tuning. From the repository root with both CLIs installed:

```bash
cargo build --release 2>&1 | themble digest
export PATH="$PWD/target/release:$PATH"
python3 - <<'PY'
import json, pathlib
p = pathlib.Path('docs/eval_external.json')
d = json.loads(p.read_text())
d['repos'] = {k:v for k,v in d['repos'].items() if v['split'] == 'dev'}
d['queries'] = [q for q in d['queries'] if q['repo'] in d['repos']]
assert len(d['queries']) == 80
pathlib.Path('target/eval-dev.json').write_text(json.dumps(d))
PY
python3 scripts/compare_semble.py "$HOME/.cache/themble-eval" target/eval-dev.json
```

Record revision, model fingerprints, per-query wins/losses, file and span accuracy, MRR, cold index time, cache size and repeated warm median/p95. Reject runs with CLI failures. Proposed gates: improve dev natural-language R@1 without reducing overall MRR or exact-symbol accuracy; keep warm median and p95 within 10% of a fresh baseline. Freeze settings before checking the 40 holdout queries (fd and Sinatra). Since previous reports already exposed some holdout misses, confirm on new repositories before claiming generalization.
