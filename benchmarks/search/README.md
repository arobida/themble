# Pinned search evaluation: ownership, ranking and representation

**Decision:** keep the parser/cache fixes separately; do not promote any ranking or embedding variant. The corrected parser improves labeled implementation coverage but loses one file R@5, so it is **not** a file quality win. No holdout run: none of the seven screens passed the necessary dev quality gates. No change to the default fusion, boosts, saturation or model inputs.

## Measurement

`e23c3d8` vs `c186281`, locked release builds, seed 42, five paired passes at k=10. Pinned dev only: 44 NL, 24 exact, 12 scenario. Counts below are per pass, not summed over repeated queries. File ranks deduplicate returned paths in order, implementation ranks use actual chunks. Separate diagnostic runs on the original parser with tracing and the corrected parser matched trace-off coordinates and scores across all 80 queries each. `docs/eval_spans_dev.json` has 15 implementation labels and one file-only label. A chunk must cover **all** required lines of an alternative. Declaration and implementation R@1/5/10 counts coincided here; the scorer records them separately. #167 covers lines 1–213 of FieldNamingPolicy.java: it contains the required enum override but also several other translateName methods. Count as evidence coverage, **not** proof of method isolation.

| Stage | File R@1/5/10 | MRR@10 | Span R@1/5/10 | Change |
|---|---:|---:|---:|---|
| Original | 63/77/79 | .86448 | 7/10/11 | 31 NL, 24 exact, 8 scenario top hits |
| TSX grammar | 63/77/79 | .86219 | 7/10/11 | #157 4→5, #159 3→5 |
| Ownership | 63/76/79 | .86177 | 8/11/13 | #159 5→6; #128 gains implementation top hit; #173 enters top ten |
| Snapshot v2 + trace support | 63/76/79 | .86177 | 8/11/13 | No further changes |

Grammar and ownership were also built independently on the uninstrumented original, with a five-pass grammar comparison and single-pass ownership comparisons against grammar and original. The snapshot/trace comparison with ownership used one pass. No file winners changed in these comparisons. The clean local `git archive e23c3d8` screen (100 queries, one pass) had 84/94/97 → 84/95/97; only #68 moved, 6→5.

### Five-pass original → corrected

| Repo | R@1/5/10 | MRR | Chunks | Snapshot bytes | First search ms | Warm median/p95 ms | Corrected warm refresh median ms |
|---|---|---|---|---|---|---|---:|
| requests | 17/20/20 unchanged | .91667 unchanged | 558→558 | 3572329→3640388 | 200→208 | 122.9/131.3→123.6/132.0 | 33.5 |
| cobra | 18/20/20 unchanged | .935 unchanged | 297→295 | 2514682→2570189 | 223→221 | 123.6/134.1→123.9/132.5 | 29.1 |
| zustand | 13/19/20→13/18/20 | .77292→.76208 | 121→106 | 941417→851384 | 225→250 | 114.0/134.1→114.1/159.1 | 23.6 |
| gson | 15/18/19 unchanged | .83333 unchanged | 3397→3487 | 21348378→21761607 | 547→582 | 232.3/268.4→237.7/288.8 | 134.2 |

All warm CLI median/p95: **123.6/246.8 → 124.0/256.0 ms**. Snapshot total 28,376,806 → 28,823,568 bytes. Cold includes process startup and query, not pure indexing. Refresh includes loading, validation and index reconstruction. Some diagnostic work overlapped timing; Zustand p95 exceeded 110% locally despite the aggregate staying within budget. Recheck on an idle host before any release decision.

## Loss attribution

Last observed drop below the specified depth, not necessarily causal. At fusion compare against the better channel. `channel_rank` means neither channel led but at least one retrieved the target inside the cutoff. Zero-count stages omitted.

| Last loss @1 | Original file | Corrected file | Original implementation | Corrected implementation |
|---|---|---|---|---|
| Both below cutoff | 1: 179 | 1: 179 | 1: 179 | 1: 179 |
| Channel rank | 10: 109,115,154–157,159,173–175 | 9: 109,115,154–157,159,173,175 | 4: 119,159,173,175 | same |
| Fusion | 1: 158 | 2: 158,174 | 2: 128,158 | 1: 158 |
| File | 3: 116,129,152 | same | 0 | 0 |
| Sibling | 2: 139,172 | same | 1: 127 | same |

At depth ten only #179 missed its file on both parsers. Original span misses: #179 cutoff, #128 fusion, #173 query, #119 saturation. Corrected misses: #179 cutoff, #119 saturation (reranked 9→33). The first winning **chunk** changed at file/query/sibling/rerank in 37/15/12/2 corrected queries, with 14 unchanged. Only three file top-hit losses were attributed to the file stage. Disabling it recovered #129 and #152; #116 fell again at sibling. Other transitions are observations, not claims of causation.

**#173:** the class description at lines 24–29 stays in the header, not duplicated into `create`. The old 31–38 chunk contained the next member's docs, not the factory implementation. The accepted 48–129 chunk moved dense 17→14, sparse 9→9, fusion 8→5, final miss→6. Corrected file stage rank 4 fell to 11 at query boosting and 29 at sibling before penalties and saturation. `ConstructorConstructor.java` led at file (.01884) and query (.02261), with `ConstructorConstructorTest.java` second at query. The sparse input already repeats the stem. These are competing effects, not evidence for adding the filename again.

## Independent screens

See [hypotheses](experiments.md). All use the corrected baseline with no combined changes. Each screen used trace-on/off CLI runs plus one paired dev pass for quality; a failed screen does not justify a five-pass promotion run. File R@1 changes below include **all** new wins/losses.

| Trial | File R@1/5/10 | MRR | Span R@1 | Result |
|---|---|---:|---:|---|
| nofile | 65/76/79 | .87594 | 7 | +129,+152; #113 right file, wrong method (1→5) |
| small (5%) | 64/77/79 | .86906 | 7 | +129; same #113 loss |
| uniform | 63/76/79 | .85969 | 8 | +152, −119 scenario |
| scope | 62/77/79 | .85385 | 8 | −180 scenario |
| method | 63/76/79 | .86177 | 8 | no gain |
| blend15 | 63/76/79 | .86177 | 8 | no gain |
| blend30 | 62/76/80 | .85677 | 8 | −117; #179 dense 111→47, final implementation miss→10 |

Both blends normalize components and the result, cache only one final row per chunk input and use the body alone without metadata. At 30%, #119 improved dense 50→16 without reaching the final ten; #173 worsened 14→21. No evidence to change query weighting or replace models. Dense prefix token checks found two truncated inputs (Zustand). In a two-chunk Rust fixture, renaming only the impl parent re-encoded 1 dense/1 sparse for corrected, method and blends, versus 2/1 for scope. Repeating re-encoded 0/0. Swapping Blink to the predownloaded Potion model re-encoded 2/0, then 0/0 warm.

Related probes at the first evidence line for each label (first alternative), k=10: original and corrected both returned 36/150 same-file chunks. Top paths changed for #159 (`src/shallow.ts` → `tests/shallow.test.tsx`) and #173 (`UnsafeAllocator.java` → `UnsafeAllocatorInstantiationTest.java`), both production→test. These are potential regressions, not labeled relevance wins. Raw vs path-free enriched queries returned 36→36 same-file chunks for scope, method and blend15; 36→34 for blend30.

## Reproduction and rollback

Use Python 3.12+ with predownloaded models (`THEMBLE_MODEL_PATH` and `THEMBLE_SPARSE_MODEL_PATH` may point to local snapshots). Pin the worktrees and use **distinct Cargo target directories**. Patches are independent, dev-only alternatives on `c186281`, never applied together. Example from the repository root:

```sh
set -eo pipefail
work=$(mktemp -d)
for pair in original:e23c3d8 traced:7d6ca7d corrected:c186281 trial:c186281; do
  name=${pair%:*}
  git worktree add --detach "$work/$name" "${pair#*:}"
  if [ "$name" = trial ]; then
    git -C "$work/trial" apply "$PWD/benchmarks/search/nofile.patch"
  fi
  cargo build --locked --release --bin themble --manifest-path "$work/$name/Cargo.toml" \
    --target-dir "$work/build-$name" 2>&1 | themble digest
done
for name in traced corrected trial; do
  python3 scripts/search_losses.py --binary "$work/build-$name/release/themble" --out "$work/losses-$name"
done
for name in original corrected; do
  python3 scripts/search_ab.py --baseline "$work/build-$name/release/themble" --baseline-source "$work/$name" \
    --candidate "$work/build-trial/release/themble" --candidate-source "$work/trial" --out "$work/$name-trial"
  python3 scripts/eval_spans.py "$work/$name-trial" > "$work/$name-spans.json"
done
python3 scripts/search_gate.py "$work/original-trial" "$work/corrected-trial" > "$work/gate.json"
```

For `scope` use `method.patch` and replace `"method-v1"` with `"scope-v1"` in `src/index/create.rs` before compiling. For `blend30` use `blend15.patch` and replace `WEIGHT: f32 = 0.15` with `WEIGHT: f32 = 0.30`. Run `python3 scripts/probe_members.py --binary "$work/build-trial/release/themble" --out "$work/related" --enriched` for the representation probes. The output directories contain stderr, metadata, traces and scores. `THEMBLE_TRACE_PATH` appends one JSON object per hybrid search, including raw query and paths; keep private traces local. Compare consecutive stages by candidate ID within a query; across binaries use path and source lines. Missing rows distinguish additions/removals from score changes. Sparse-only fallback does not emit a hybrid trace.

Gate exit 1 is expected for rejected recipes. Review every newly lost top hit, per-repo timing, related probes and the local split separately. Only after passing both comparisons and freezing the candidate/config and artifact hashes should the 40-query holdout run once. Discard the isolated trial worktree to roll back a recipe. Changing parser/schema back requires rebuilding the index: version 1 and 2 snapshots are mutually incompatible.
