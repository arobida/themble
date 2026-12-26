# trim-2 techniques in themble search: Blood implementation plan

Base: `4c53f22`. Proposed work; nothing here is implemented.
Inputs: [trim-2 integration](trim-2-integration.md), [search enrichment](search-enrichment.md) and the
promotion rules in the [search implementation plan](search-implementation-plan.md). The first two predate
the Blood port, so their `src/*.rs` references are mapped to `.blood` files here.

## Goal

Show the lines that answer the query, at no more output than today. Then test, separately, whether the same
line scores improve ranking.

## What the baseline says

Measured with the existing `./themble` binary (not rebuilt for this) at `-k 5` on the 80 dev queries, medians per query:

| Queries | Default output | Full bodies of the same hits | `--compact` |
|---|---:|---:|---:|
| Exact symbol (24) | 2,550 B | 5,796 B | 1,958 B |
| Natural language (44) | 4,301 B | 12,516 B | 3,130 B |
| Scenario (12) | 2,668 B | 18,131 B | 2,496 B |
| **All (80)** | **2,801 B** | **9,502 B** | **2,511 B** |

- **Default output is already trimmed.** `search_matches` keeps every line sharing a keyword with the query.
  Only 19 of 390 hits print a full body.
- **It often drops the evidence.** Of 16 labeled queries, 11 have an accepted implementation in the top 5.
  Only 7 of those 11 show every required line (17 of 24 lines), and only 6 show the declaration.
- **It has no ceiling.** The largest output was 29,288 B.

So the problem is choosing better lines, not cutting more of them. Eleven hits is a small sample, hence task 1.

## Decisions

| Research proposal | Decision | Why |
|---|---|---|
| Native query and code line scoring | **Build first** | Targets the measured loss; tokenizer and declaration detection already exist |
| Contiguous windows under a byte budget | **Build first** | Fixes missing neighbours and the missing ceiling |
| Rerank from line scores | **Separate experiment** | Can lose exact-symbol hits; must not be mixed with display changes |
| `trim` subprocess or Go helper | **Not now** | trim bypasses code below 900–1,200 B, and hits average about 1,900 B; it also adds a Go build and a 3.57 MB model |
| Question-aware `digest` | **Not now** | Separate feature with its own risk of hiding diagnostics |

This departs from the research, which starts with the subprocess. Task 6 brings trim back as an offline reference
if native scoring falls short. No trim code or weights are copied, so its Apache-2.0/BSD notices do not apply.

## Design

Add `search_focus.blood`:

```blood
fn search_focus(c: Chunk, terms: [str], budget: u64) -> Vec<MatchLine>
```

It is pure: no effects, model or new dependency. `MatchLine` already carries a line number and text.

1. **Score each line.** Sum the weights of the *distinct* query terms on it, using `text_tokenize`, which already
   splits camelCase and snake_case. Terms on fewer of the chunk's lines weigh more.
2. **Anchor.** Boost declaration lines (`text_is_definition_line`) that match, and keep the declaration enclosing a
   selected line. Give lines next to a match a fraction of its score, so guards and returns can survive.
3. **Penalize repeats.** Reduce the score of a line whose trimmed text already appeared in the chunk.
4. **Select.** Take the best line first, charging its rendered bytes. Prefer lines adjacent to a kept line, stop at
   the budget, and break ties by source order.
5. **Emit in source order**, tracking line indices rather than text, since identical lines can repeat.

Fallbacks:

- No query terms or no matching line: print exactly what is printed today.
- The whole chunk fits the budget: show all its nonblank lines.
- The best line alone exceeds the budget: show that line whole.

`L<number>:` prefixes already reveal gaps, so no omission markers are needed.

**Integration:** a temporary `--focus` flag on `search`, applied in `search_cli_format_results`. Do not change
`SearchResult.match_lines`: `plan.blood`, `--compact`, `--outline` and `--group` all read it. JSON, `find-related`,
indexing and snapshots stay unchanged.

## Tasks

Delegate each task to a Haiku or Sonnet subagent with low or no thinking. The lead reviews the diff and reruns the
check before starting a dependent task.

### Phase 1: focused output

**1. Extend the labels** (Sonnet) — `docs/eval_spans_dev.json`
- Grow from 16 to at least 40 labeled dev queries across requests, cobra, zustand and gson, NL and scenario first.
- Label from source at the pinned SHAs *before* any focus output exists. Do not label fd or Sinatra.
- Check: `cd scripts && python3 -m unittest test_eval_spans`. The lead spot-checks 10 labels against source.

**2. Measure displayed evidence** (Sonnet) — `scripts/eval_focus.py`, `scripts/test_eval_focus.py`
- Run each dev query with and without `--focus`. Pair the text with `--json` hits by rank.
- Report required-line recall, hits with complete evidence, declarations shown, median/p95/max bytes, and every
  query-level win and loss. Fail on process errors or unparseable output.
- Check: fixture tests, then a baseline run. On today's 16 labels it must give 7/11 complete and 17/24 lines.

**3. Implement `search_focus`** (Sonnet) — `search_focus.blood`
- Follow the design above, with inline `test "..."` blocks for repeated lines, Unicode, CRLF, no terms, no match,
  tiny and oversized budgets, stable ties, source order and exact line numbers.
- Check: `blood test -k "focus"`.

**4. Wire up `--focus`** (Haiku) — `search_cli.blood`; depends on 3
- Add the flag, its usage text and a parser test. Reject it with `find-related`, `--json`, `--compact`, `--outline`
  and `--group`.
- Check: `blood test -k "search cli"`. Output without the flag must be byte-identical to a binary built from the base.

**5. Tune and decide** (lead) — depends on 1, 2 and 4
- Try per-hit budgets of 400, 600 and 800 B, then ablate declaration anchors, neighbour credit and repeat penalties
  one at a time. Remove any that does not help.
- Freeze the winner and apply the gate below.

**6. Only if 5 fails: compare with trim-2 offline** (Sonnet)
- Build trim from revision `d5f6dd1` outside this repo. Score the same chunk bodies with `trim.Score`, then apply the
  same byte budgets.
- If trim also misses the gate, stop. If it clearly passes, write a separate proposal covering startup cost,
  packaging and licences.

### Phase 2: rerank experiment

Start only after phase 1 is decided. It does not depend on phase 1 shipping.

**7. Bounded line-score boost** (Sonnet) — `search_rank.blood`
- Work on a branch. In `search_rerank`, before the per-file decay, multiply each score by a boost of at most 1.15,
  built from distinct-term coverage and the mean of the best three line scores. Never sum over all lines, which would
  favour long chunks.
- `search_boost` already applies an uncapped `1 + 0.3n` term boost. Test the new boost both alongside it and in place
  of it, or term overlap is counted twice.
- Check: `blood test -k "search"`, with tests for the cap, stable ties and long-chunk neutrality.

**8. Paired evaluation** (lead) — depends on 7
- Run `scripts/search_ab.py --split dev`, then `scripts/search_gate.py`, against both the original and current baselines.

## Gates

| | Focused output becomes the default | Rerank ships |
|---|---|---|
| Must improve | Complete-evidence hits, by at least 10 percentage points | At least one net NL file R@1 gain out of 44 |
| Must not regress | Required-line recall; median and p95 bytes | Overall MRR@10, exact and scenario R@1, file R@5, labeled span R@1 |
| Latency | Warm median and p95 at most 110% of baseline | Same |
| Also required | Ranks, paths, spans and JSON unchanged | Every newly lost top hit reviewed |

- **Holdout:** after freezing a rerank candidate, run fd and Sinatra (40 queries) once. Report the result; do not tune on it.
- **If focus passes:** make it the default, delete the `--focus` flag, and update `README.md` and smoke expectations.
- **If either fails:** remove its code and record the numbers in this file.

## Finish check

```bash
set -o pipefail
blood check 2>&1 | ./themble digest
blood lint 2>&1 | ./themble digest
blood test 2>&1 | ./themble digest
blood build themble_cli.main --release -o themble
python3 tools/smoke.py
(cd scripts && python3 -m unittest)
```

`blood lint` already exits 1 on the current tree, so compare its findings with the base and add no new ones.

Use `./themble`, not a `themble` on `PATH`, which may be an older install. Stay on the project's Blood 0.0.22; the
skill documents 0.0.23, so check unfamiliar syntax with `blood guide`. A toolchain upgrade is separate work.

## Risks

- **Few labels:** even 40 queries can only screen. Confirm on newly labeled repositories before claiming a general gain.
- **Vocabulary gaps:** line scoring is lexical. If a hit's key lines share no words with the query, only neighbour
  credit can recover them. Task 6 tests whether a learned scorer does better.
- **Hidden context:** focused output can look complete when it is not. Keep the full `path:start-end` in every header.

## Results (2026-12-26): neither phase ships

Dev split, baseline built from `4c53f22`. No product code was kept. Kept: 41 more span labels (57 in total) and
`scripts/eval_focus.py`, which measures the evidence that text output displays.

### Phase 1: focused output

56 labels are scoreable; 36 have an accepted target in the top 5. The gate needs at least 22 complete, 48 lines, and
median and p95 bytes no higher than the baseline.

| Output | Complete /36 | Required lines /74 | Declarations /36 | Median B | p95 B |
|---|---|---|---|---|---|
| Current | 18 | 48 | 19 | 2,800.5 | 14,218 |
| `search_focus` as designed, 600 B | 14 | 36 | 30 | 3,132.5 | 4,576 |
| as designed, 800 B | 16 | 43 | 30 | 3,896 | 4,705 |
| A: comments halved, punctuation-only lines dropped, 1,000 B | 20 | 50 | 32 | 4,573 | 5,426 |
| B: A without neighbour credit, 1,000 B | 16 | 42 | 31 | 3,711.5 | 5,211 |
| C: matching lines and enclosing definitions only, 1,600 B | 17 | 45 | 31 | 2,905 | 7,488 |
| trim-2 `Score`, 1,000 B | 21 | 53 | 28 | 5,022 | 5,356 |
| trim-2 `Score`, baseline's size per hit | 14 | 43 | 25 | 2,770.5 | 14,199 |

- Showing every matching line is already a strong baseline. A fixed budget cuts hits whose matches need slightly more,
  and extra context costs more bytes than it earns.
- Focus reliably shows more declarations and limits very long output. Variant C is the starting point if a plain size
  cap is ever wanted.
- trim-2 was tested through `Score` only, on chunk bodies, without `Compress`'s refinement and padding.
- Repeat, definition and adjacency factors were not ablated individually, since no variant came near the gate.

### Phase 2: bounded rerank boost

| Variant | R@1 /80 | R@5 | MRR@10 | Warm median ms | Warm p95 ms |
|---|---|---|---|---|---|
| Baseline | 63 | 76 | 0.8618 | 39.2 | 108.1 |
| R1: boost added to the existing term boost | 63 | 76 | 0.8625 | 42.3 | 113.4 |
| R2: boost instead of the `1 + 0.3n` score multiplier | 59 | 78 | 0.8416 | 42.6 | 115.7 |

- R1 moves two queries (#154 up, #159 down) and no top hit, for about 3 ms. It misses the required R@1 gain.
- R2 loses four top hits net, so the existing term boost is worth keeping.
- `search_gate.py` was not usable: it needs two distinct baselines and there was one. The table comes from five-pass
  `search_ab.py` runs. The fd and Sinatra holdout was not run, because no candidate qualified.
