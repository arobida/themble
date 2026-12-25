# Search improvement implementation plan

Base: `e23c3d8`. Proposed work, not benchmark results. Inputs: [search enrichment](search-enrichment.md), adversarial review, and targeted investigations by Luna 6, Haiku 5.5 and DeepSeek V4.1 Flash.

**Goal:** put the right implementation first for natural-language queries without trading away exact symbols, scenarios or warm CLI speed. Start with measurement. A change that finds the right file but returns the wrong method is not a method-level win.

The reported three-answer gap is across all 66 natural-language queries, not the dev baseline. [Earlier calibration](../incremental-index.md#calibration) found that K=20, dense path/scope prefixes and sparse scope plus identifiers failed to rescue one chunking query. Sibling scoring helped. That small probe warrants a targeted ablation, not another blanket prefix rollout or a conclusion that enrichment never works.

## PR 1 — Build a paired evaluator before changing search

Extend `scripts/evalset.py` and add `scripts/search_ab.py` with Python fixture tests. Keep `scripts/compare_semble.py` for historical comparisons, not release decisions. Proposed interface:

```sh
python3 scripts/search_ab.py --baseline target/base/themble --candidate target/trial/themble \
  --repos "$HOME/.cache/themble-eval" --split dev --warm-passes 5 --out target/search-ab
```

- Build separate release binaries. Record revisions, dirty diffs, binary and model hashes, flags, manifest hash, repository SHAs and seed. Verify pinned checkouts. Run local regressions against the same clean archive of `e23c3d8`, never the edited checkout.
- Default to requests, cobra, zustand and gson. Assert **44 NL, 24 exact, 12 scenario**. Reject missing/duplicate IDs, process errors, timeouts, empty stdout and malformed or incomplete result records. A valid `[]` is a miss. Save stderr and invalidate failed runs rather than dropping samples.
- Isolate cache and stats writes per binary/repo with identical predownloaded models. Measure first search on an empty index separately (not pure indexing time); record build timing where instrumented, cache bytes and encoded counts. Warm once, then alternate baseline/candidate order over five paired passes in seeded query order. Trace off. Report median and nearest-rank p95 overall and per repo.
- Save JSONL by query, variant and pass: ordered chunk paths, line ranges, scores, first relevant ranks and latency. Emit **all** paired wins/losses including 1↔2. Primary metric: first relevant file after stable path deduplication of the actual `-k 10` chunks; report R@1/5/10, MRR@10 (miss = 0) and unique files returned. Report deeper retrieval separately: changing `k` changes the candidate pool.

**Exit:** stub CLIs cover failure vs empty results, repeated paths, rank swaps, cold outliers and quantile boundaries. Run baseline against itself; require identical ranks and zero quality deltas. If timing noise exceeds the release budget, stabilize the environment before tuning.

## PR 2 — Label implementations and trace losses

Can start alongside PR 1. Add `docs/eval_spans_dev.json` keyed by repo SHA and query ID. Before inspecting trial outputs, label at least 12 dev queries across all four repos, including sibling methods, overloaded names, tests vs production and a cross-file scenario. Record acceptable path, qualified symbol, declaration line and required implementation line(s); permit alternatives. Mark file-only questions separately. Score a chunk hit only when the returned chunk covers the required implementation evidence for an accepted target. Report declaration coverage separately and review oversized matches. Compare by source coordinates, not unstable chunk IDs.

In `src/search.rs` and `src/ranking/`, add an opt-in trace sink separate from normal JSON. Record candidate IDs mapped to source spans, channel scores/ranks before cutoff, cutoff (`5 × max(k,10)`), resolved alpha, RRF contributions, and before/after ranks and scores for file, query, sibling, graph, reranking, saturation and filtering. Distinguish insertion, score change and removal; include stage maxima. Compute expensive full target ranks only in diagnostics. Log absent targets explicitly.

**Exit:** deterministic fixtures cover ties, rank 51 at k=10, insertion of an absent sibling/graph candidate, same-file saturation and filtered targets. Trace on/off returns identical results. Join traces to dev labels and publish a count plus example IDs for each loss stage. Distinguish first winner change from actual target loss; confirm causation by ablation.

## PR 3 — Correct source ownership independently of ranking

Split into independently measured commits. Use `themble deps` and `themble impact` before editing central Rust files. Compare each commit to its parent and the original baseline.

1. **Grammar identity:** in `src/file_walker.rs`, `src/chunking.rs`, `src/graph.rs` and `src/index/create.rs`, select TSX by extension in both parsers. Include grammar ID in parsed-cache keys while retaining TypeScript as the public language family. Test identical bytes under `.ts` and `.tsx` in both indexing orders, exported JSX, plain TS, graph symbols, language filtering and cross-extension related search.
2. **Ownership:** track contiguous leading docs through attributes/decorators. Keep inline comments, module docs and licenses in the source but out of the next definition's docs. End inner scope/test ownership on container exit. Preserve small-item merging initially; retain individual symbol spans in merged chunks. Test forced splits and real unpadded adjacent definitions in Rust, JS and Python, plus nested containers with trailing code.
3. **Cache contract:** bump `src/index/cache.rs` snapshot version for changed parsing. Concatenated chunk bytes must equal the source, with valid UTF-8 boundaries and exact line ranges. Parent signatures are metadata only. Test cold/warm equivalence, old snapshot rebuild, rename, deletion and scope-only edits. Record chunk counts, snapshot bytes and warm load time.

**Exit:** all invariants pass; report any quality changes separately. Re-run PR 2 traces on the corrected baseline before choosing experiments. Defer shared-tree refactoring unless duplicate parse cost is material or metadata extraction needs it. Preserve fallback extraction for unsupported grammars and syntax errors.

## PR 4 — Fix the largest measured loss first

Choose one row using dev counts. Record the hypothesis, affected IDs and expected stage change before running it. Stop if no repeatable loss pattern exists.

| Observed loss | First controlled experiment | What would rule it out |
|---|---|---|
| Correct span below both cutoffs | Increase channel depth at fixed output k; inspect lexical overlap and symbol coverage | No additional relevant candidates, or unacceptable cost |
| Strong channel rank lost at fusion | Replay identical pools at K=10/20/40/60 with alpha fixed per query. Separately test acronym handling in `src/ranking/weighting.rs` | Better fused ranks vanish after final ranking |
| Correct result displaced after fusion | Disable one stage at a time, including penalties. Separate insertion from additive boosts. If repeated boosts dominate, cap cumulative gain relative to the original fused maximum | Ablation fails to recover targets or harms exact/scenario hits |
| Right file, wrong member | Compare scope-qualified symbol lookup and method-local doc/signature ownership against current sibling scoring | Only file scores change, not span hits |

For #173, inspect `UnsafeAllocator.java` member ranks, class-doc ownership and competing filename boosts. Sparse input already includes the stem. Treat the competing explanations as hypotheses, not established causes. Replay is for screening; rerun the full CLI for decisions.

## PR 5 — Conditional representation experiments

Only proceed for unresolved retrieval or member failures. Keep existing models, raw `Chunk.content` and one searchable vector per chunk. Start with a bounded method-specific signature and first doc sentence versus the corrected baseline; compare scope alone as a control. Log token truncation. If long bodies dilute metadata, test normalized body/metadata blends at 0.15 and 0.30, falling back to body for empty metadata. Test query weighting separately only with defined term statistics; learned sparse dimensions are not words, and preserving negation tokens does not enforce negation.

- Share builders for encoding and pruning. Key blends on model, recipe version, both inputs and weight. Measure extra encoding on scope-only edits; avoid persistent component caches unless justified. Test model swaps and unchanged warm reuse.
- If adding AST metadata, share one transient tree on parse misses, map names to all scoped definitions, and preserve regex outlines/boosts for unsupported languages. Test lowercase and snake_case queries. Compare raw-body vs path-free enriched `find_related` queries for sibling bias.
- Defer model replacement, learned reranking and oversized-function splitting until traces justify their costs. Do not combine experiments before individual effects are known.

## Promotion and rollback

1. Run `cargo test 2>&1 | themble digest` with shell `pipefail`, evaluator tests and paired dev runs. Review per-repo deltas and every newly lost top hit. Report raw counts, not rounded percentages.
2. For a ranking default, require **at least one net NL file R@1 gain out of 44**, no drop in overall MRR@10, exact or scenario R@1 counts, file R@5 or labeled span R@1, and warm median and p95 each ≤110% of baseline. A member-only improvement can ship separately with a strict span gain and no file regression. Compare against both corrected and original baselines. Report cold time, cache growth and related-search regressions explicitly. One hit is a screening threshold, not evidence of generalization.
3. Freeze the winning binary/config and dev artifact hashes before running fd and Sinatra once (40 queries). Report regressions without tuning on them. Historical exposure means these are regression checks; confirm on newly labeled repositories before claiming generalization.
4. Keep ranking recipes independently switchable during evaluation. If a gate fails, retain the prior default and save the negative result, traces and reproduction command. Reverting a parser/schema change must rebuild incompatible caches.
