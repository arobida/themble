# trim-2 in themble: focus output before changing ranking

**Recommendation:** prototype an opt-in focused view of long search hits. Keep retrieval, indexing, default output and `digest` unchanged. Measure whether readers still find the evidence they need at a smaller output budget. A model trained to keep lines need not know which file best answers a query.

## What the pinned implementation provides

Despite the repository and Go module name `github.com/caveman-ai/trim-1`, [revision d5f6dd1 ships trim-2][readme]. It requires Go 1.23+, embeds a 3.57 MB two-stage boosted-tree model and runs locally on CPU. The first stage uses lexical, sub-identifier, structural and query features; the second adds surrounding lines, repeated templates and propagated matches. [Selection][policy] rewards adjacent kept lines and charges for tokens and omission markers. This is a cost tradeoff, not a hard output ceiling. Kept lines remain verbatim and ordered; gaps get markers.

- **CLI:** build `./cmd/trim` from the pinned checkout. Pipe text to `trim --query 'why did compilation fail' --point conservative`. Read stdout separately from stderr statistics. Missing query or invalid point exits 2. [CLI source][cli].
- **Go:** `trim.Compress(context, query, trim.Options{Point: "balanced"})` returns `Output`, line counts, `Unchanged` and `Reason`. `trim.Score(context, query)` returns `([]string, []float64, error)` for custom selection. [API][api].
- **Limits:** above 8 MiB or 200,000 lines, `Compress` passes through but `Score` errors. [Long queries][query] retain the head and tail around an 8 KiB limit. Compression also skips vague or exhaustive requests, existing markers, inputs below 512 bytes and cuts saving under 5%. Code thresholds rise to 900 bytes at balanced and 1,200 at conservative. [Operating points and guards][readme].
- **Distribution:** [Apache-2.0][license]; copied Go `math.Exp` has a separate [BSD notice][bsd]. Ship both licenses with binaries, retain applicable notices and mark modified upstream files.

## Direct integration

Start with an optional subprocess, not a mandatory Go build. After [search ranking][search], send only long raw hit bodies, never headers, JSON or already [compact output][output]. Preserve rank, path and original span outside the model. On timeout, missing binary or nonzero exit, render the original. Measure startup per hit; if costly, batch requests through a persistent Go helper using `Score`. Map by line index, not text matching: identical lines can occur at different offsets.

For [digest][digest], require an explicit question. Run existing format handlers first; protect diagnostics, locations, traceback chains and failed CI bodies as complete blocks. Trim only long residual noise. Compare against digest alone: deterministic filtering may already leave too little to cut safely.

## Rust experiments without shipping trim

1. **Query and code importance:** split camelCase and snake_case; weight rare exact identifiers over common words. Anchor matching declarations and calls, retain enclosing signatures and nearby guards, penalize repeated boilerplate. Choose contiguous windows under a byte budget including gap markers. Never delete indexed content.
2. **Reranking:** independently test a bounded boost before [final top-k selection][search]. Combine distinct query-term coverage with the mean of the strongest three line scores. Compare native features against Go scores offline. Avoid sums favoring long chunks; keep original order on ties.

## Acceptance tests

- Golden-test repeated lines, Unicode, CRLF, markers, vague queries, code thresholds and oversized inputs. Assert exact source offsets, stable ordering, unchanged JSON and byte-identical fallback on helper failure.
- Seed Cargo, pytest and CI logs with an early cause and a misleading final error. Require every labeled diagnostic block intact. Record bytes, tokens, bypass rate and cold/warm p50/p95 latency versus unmodified output.
- On held-out symbol and natural-language queries, compare baseline, focus only, rerank only and both. Measure evidence recall at equal displayed tokens separately from file Recall@10 and MRR. Reject ranking changes that lose exact-symbol hits.

[readme]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/README.md
[policy]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/trim.go#L43-L60
[cli]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/cmd/trim/main.go
[api]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/trim.go#L158-L285
[query]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/trim.go#L624-L632
[license]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/LICENSE
[bsd]: https://github.com/caveman-ai/trim-1/blob/d5f6dd1c47e2e26a6abe12cd38cb326e44bc0624/LICENSE-go
[search]: https://github.com/arobida/themble/blob/e23c3d833604f84cec586db9ee3bcf40f948f956/src/search.rs#L331
[output]: https://github.com/arobida/themble/blob/e23c3d833604f84cec586db9ee3bcf40f948f956/src/main.rs#L533
[digest]: https://github.com/arobida/themble/blob/e23c3d833604f84cec586db9ee3bcf40f948f956/src/digest.rs#L159-L201
