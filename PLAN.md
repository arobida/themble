# `themble` Search & CLI Improvement Plan

## Part 1: Real-World Issues Encountered While Using the `themble` CLI

While running `themble tree`, `themble plan`, `themble search`, `themble deps`, and `themble impact` against this repository to design this plan, the following concrete issues surfaced:

1. **Duplicate Symbols in `themble tree . --symbols`**
   * **Observed:**
     * `src/encoder.rs  (StaticEncoder, StaticEncoder, SemanticIndex, SemanticIndex)`
     * `src/sparse.rs   (SparseIndex, SparseIndex)`
     * `src/types.rs    (Chunk, Chunk, MatchLine, SearchResult, CallType, CallType, +1)`
   * **Cause:** `tree` extracts both `struct Foo` and `impl Foo` as separate top-level symbols with the same name (`Foo`), consuming the 6-symbol display cap before showing functions or methods.

2. **Inline `#[cfg(test)] mod tests` Chunks Pollute Production Search & Lack Test Penalty**
   * **Observed:** Running `themble search "chunking tree sitter" . --compact -k 5` returned `src/chunking.rs:286-523` (`fn test_rust_tree_sitter_chunking_small`, etc.) as **#1** (`0.0431`), while the actual `chunk_with_tree_sitter` implementation wasn't in the top 5 (though the exact identifier query `chunk_with_tree_sitter` did rank the implementation first). Similarly, `themble search "improve hybrid search ranking and chunking" . --outline -k 8` ranked `src/chunking.rs:286-523` (`fn test_rust_tree_sitter_chunking_small`) at **#4** ahead of actual ranking/chunking code.
   * **Cause:** `src/ranking/penalties.rs` only penalizes separate test *files* (`test_*.py`, `*_test.go`, `tests/`). In Rust, inline `#[cfg(test)] mod tests` blocks live inside `src/*.rs` files and receive **zero penalty**, while repeating domain keywords dozens of times across `test_*` functions.

3. **Zero-Match Chunks in `--compact` Output Give No Signal Why They Matched**
   * **Observed:** In `themble search "get_selector" . --compact -k 5`, hits #4 and #5 were bare headers with no lines underneath (`src/index/create.rs:44-100`, `src/stats.rs:127-206`, or `src/encoder.rs:1-13`).
   * **Cause:** When a chunk enters results via `boost_from_graph` or pure semantic similarity and has no exact token match for `find_match_lines`, `print_compact` prints only `score path:start-end` with 0 lines of context—neither a signature nor a non-blank source preview line.

4. **Multi-Definition Chunks Show the Wrong Signature in `--outline` & `plan`**
   * **Observed:** `src/index/mod.rs:32-263` is a single 231-line chunk containing `impl ThembleIndex`. In `themble search get_selector . --outline -k 2`, `src/index/mod.rs:32-263` ranked first, but `extract_signature_near` printed `pub fn search(...)` instead of `fn get_selector(...)` because `match_lines` had its first occurrence inside `search()` (`L162: let selector = self.get_selector(...)`) before the declaration at `L233: fn get_selector(...)`.

5. **CLI `search` Drops Library Filter Capabilities & Post-Retrieval Boosts Bypass Selector**
   * **Observed:** `ThembleIndex::search` accepts `alpha`, `filter_languages`, and `filter_paths`, and `themble tree` supports `--lang`, but `Commands::Search` in `src/main.rs:501` hardcodes `index.search(query.as_str(), top_k, None, None, None)`. Furthermore, in `src/search.rs:235-243`, post-retrieval boosts (`boost_sibling_chunks`, `boost_from_graph`, and `scan_non_candidates` in `apply_query_boost`) insert previously unscored chunks into `combined` without checking `selector`.

6. **Missing Cross-Module Re-Export / Qualified Path Resolution in `themble deps` & `impact`**
   * **Observed:** `themble deps src/search.rs . --tree` listed `src/graph.rs`, `src/sparse.rs`, `src/tokens.rs`, `src/encoder.rs`, and `src/types.rs`, **completely omitting `src/ranking/*`** despite `use crate::ranking::{apply_query_boost, boost_multi_chunk_files, rerank_topk, resolve_alpha};` on line 6 of `src/search.rs`. Conversely, `themble impact src/ranking/mod.rs . --tree` showed only `src/lib.rs`.
   * **Cause:** `DependencyGraph::resolve_import` checks file stems (`mod` instead of `ranking` for `src/ranking/mod.rs`) rather than resolving qualified module paths (`crate::ranking::...`) and following `pub use` re-exports to their defining files.

7. **Unnecessary Neural Model Loading on Structural CLI Commands (`tree`, `deps`, `impact`)**
   * **Observed:** `themble tree`, `themble deps`, and `themble impact` call `build_index`, which loads `blink-code-16M-int8` and `shimmer` and encodes all chunks even though structural commands only inspect `chunks` and `graph` and must work even when model files are unavailable.

---

## Review Annotations (`themble 0.9.1` on this checkout)

* **Fix filter correctness before exposing flags.** `src/search.rs:235-243` expands the candidate set after retrieval. `boost_from_graph`, `boost_sibling_chunks`, and `scan_non_candidates` insert previously unscored chunks without checking the selector. A correct intersection in `get_selector` alone can still return excluded files. Enforce selector eligibility on every insertion before reranking. Test both graph directions, disjoint filters, and no matches. Keep exact library `filter_paths` matching distinct from any new CLI prefix/substring mode. Explicitly defer exposing `alpha` on the CLI (keep `resolve_alpha` automatic).
* **Separate finding the answer from displaying it.** `themble search get_selector . --outline -k 2` ranked the right chunk first but printed `pub fn search`; `plan` showed `fn get_selector` alongside that conflicting signature. Prefer the declaration whose name matches the query in both `--outline` and `plan`, even for small merged chunks where a call site appears above the declaration. In `--compact`, when `match_lines` is empty, a signature alone won't help imports-only chunks (`src/encoder.rs:1-13`); fall back to a signature if present, or else the first short non-blank, non-comment source line, formatted distinctly so it is not mistaken for a literal `L<n>:` match.
* **Keep test context through splitting.** Carry test ancestry from the AST into child boundaries (`is_test: bool` on `Chunk` or boundary metadata): a split method inside `#[cfg(test)] mod tests` may contain neither the module header nor a `#[test]` attribute (e.g. a test helper). Do not penalize production code that was merged into a chunk before a test block; instead, never merge non-test and test AST boundaries together. Keep synthetic scope text out of `Chunk.content` and source line spans so displayed content and line numbers remain exact.
* **Verify graph edges, not just filenames.** Resolve qualified paths (`crate::ranking::...`) before falling back to bare file stems. Test two directories with the same stem (e.g. `a/ranking/mod.rs` vs `b/ranking/mod.rs`) and distinguish reaching `src/ranking/mod.rs` from following a `pub use` re-export to its defining submodule (`src/ranking/boosting.rs`, `src/ranking/penalties.rs`, `src/ranking/weighting.rs`). When boosting graph neighbors in `boost_from_graph`, avoid blindly picking chunk #0 by position (which may be imports-only); pick the neighbor file's primary definition chunk.
* **Measure startup and retrieval baselines separately.** Record cold vs. warm wall time and parse/encode counts separately, and verify structural commands (`tree`, `deps`, `impact`) succeed with no model files present. Record baseline search ranks before changing chunking or scoring, and evaluate chunk splitting, input enrichment, RRF K, and score blending independently.

---

## Part 2: Detailed Implementation Plan

### Phase 0: Persistent, Incremental Indexing (`src/index/mod.rs`, `src/index/create.rs`, `src/encoder.rs`, `src/sparse.rs`)

**Freshness contract:** Every CLI index open reconciles the working tree before answering. For a stable tree and identical settings, a warm run must produce the exact same chunks, locations, graph edges, and search results as a clean cold build. A cache hit never means "skip checking the source." An open library `ThembleIndex` remains a snapshot. No background daemon or watcher is required between CLI calls.

Borrow [CocoIndex's incremental dataflow](https://github.com/cocoindex-io/cocoindex) and [Code Plus's continuously maintained repository view](https://github.com/cocoindex-io/cocoindex-code-plus-pub/blob/main/docs/overview.md). Adapt the behavior locally without introducing a service, external database, or CocoIndex runtime dependency.

1. **Persist reusable outputs, not process-local IDs.**
   * Store a versioned, user-private cache outside the checkout under the OS cache directory for `themble` (independent of `semble`).
   * Namespace by canonical worktree root and effective input scope (`extensions`, `ignore`, `include_text_files`). Start with local `from_path`; keep temporary `from_git` checkouts uncached.
   * Store a relative-path manifest, content hashes (BLAKE3/SHA-256 of actual parsed bytes), chunk boundaries (`start_byte`, `end_byte`, `start_line`, `end_line`, `scope_header`, `is_test`), structural metadata (`FileNode` imports/symbols), dense vectors, and sparse document weights (`(token_id, weight)`).
   * Do not duplicate raw source bodies in the cache; reconstruct `Chunk.content` from verified disk bytes during assembly.
   * Cache only identifiable model artifacts (model repo/path + config/weights fingerprint); bypass vector cache reuse for opaque custom encoder instances.
2. **Reconcile inputs on every open.**
   * Run the same file walker and eligibility rules as a cold build. Hash the bytes actually read, including uncommitted edits and eligible untracked files (do not rely on `HEAD` or `mtime` alone).
   * Diff against the last committed manifest: rechunk only new or modified files, and drop deleted, newly ignored, or ineligible paths. Treat renames as removal plus addition.
   * If a file changes mid-scan (size/hash mismatch between scan and read), retry; on incomplete traversal or read failure, report the error rather than publishing a partial snapshot or silently serving stale data.
3. **Propagate changes only to affected stages.**
   * Key AST parsing/chunking by `(content_hash, language, chunker_version)`.
   * Keep **occurrences** (`(file_path, start_byte, end_byte, start_line, end_line)`) distinct from **reusable computation**: key dense and sparse encodings separately by `(embedding_input_hash, preprocess_version, model_fingerprint)`.
   * Two identical methods in different locations produce two searchable chunk occurrences sharing the same cached vector. If lines shift above an unchanged method, refresh its line/byte span without re-encoding its vector (unless its path/scope header changed, e.g. on file move).
   * A sparse model change must not invalidate dense vectors, and ranking-only code changes require no re-encoding.
4. **Assemble one consistent view.**
   * Feed cached and newly computed file records through a single deterministic assembly path (sorted by relative `file_path`, then `start_byte`).
   * Rebuild positional chunk IDs (`0..N`), `file_mapping`, `language_mapping`, `SemanticIndex` matrix, `SparseIndex` postings, and `DependencyGraph::resolve_dependencies()` from the current snapshot records.
   * Re-resolve unchanged importers whenever target files appear, disappear, or change exported symbols.
   * Structural commands (`tree`, `deps`, `impact`) reuse or populate the structural stage without loading dense or sparse models; never mark a cache entry's vectors as complete if only structural metadata was computed.
5. **Publish safely.**
   * Serialize cache refreshes per namespace with an advisory lock, recheck the manifest after acquiring the lock, write new artifacts to a staging file, and atomically rename over the committed manifest only after all stages succeed.
   * Validate schema version, embedding dimensions, and byte bounds against current file lengths before reuse; discard corrupt or incompatible cache files and fall back to a clean rebuild.
   * Prune unreferenced vectors/records after a successful commit. Document the cache path and safe deletion command.

**Phase 0 Acceptance Tests:**
* Separate CLI invocations on a temporary repo fixture comparing warm refreshes against isolated cold builds (asserting identical chunks, spans, graph edges, and search rankings).
* Counters for `files_parsed`, `dense_docs_encoded`, and `sparse_docs_encoded` (excluding the query): assert `0` for all three on an unchanged reopen.
* Test coverage for: single-method edit (only changed chunks re-encode; shifted sibling methods keep cached vectors with updated line numbers), identical methods in two locations (deleting one preserves the other), same-size edit with restored `mtime`, file add/delete/rename, `.gitignore` updates, newly resolvable imports, model override changes, injected crash mid-refresh (atomic rollback/retry), corrupt cache recovery, and concurrent readers/writers.

---

### Phase 1: Chunking, AST Context & Display Selection (`src/chunking.rs`, `src/outline.rs`, `src/plan.rs`, `src/ranking/penalties.rs`, `src/index/create.rs`)

1. **Recursive Sub-Chunking with Separate Scope Metadata & Test Ancestry (`src/chunking.rs`, `src/types.rs`)**
   * Extend `Chunk` with structural metadata fields kept separate from `content`:
     * `scope: Option<String>` (e.g. `impl ThembleIndex` or `class MyClass`)
     * `is_test: bool` (true when inside `#[cfg(test)]`, `mod tests`, or a `#[test]` / test-annotated definition)
   * When walking AST nodes in `chunk_with_tree_sitter`:
     * Propagate `is_test` down the AST so helper functions and individual test methods inside `#[cfg(test)] mod tests` inherit `is_test = true` even after splitting.
     * Never merge a boundary with `is_test == false` and a boundary with `is_test == true` in `merge_adjacent_chunks`.
     * When a container node (`impl_item`, `mod_item`, `class_definition`, `class_declaration`, `interface_declaration`) exceeds `DESIRED_CHUNK_LENGTH_CHARS` (1,500 chars), recurse into its body child definitions, attaching the container's signature header to `chunk.scope` while keeping `chunk.content`, `start_line`, and `end_line` strictly equal to the exact source slice.
2. **Inline Test Penalty (`src/ranking/penalties.rs`)**
   * In `rerank_topk`, apply `STRONG_PENALTY` (`0.3`) to chunks where `chunk.is_test` is true (in addition to `file_path_penalty`), unless the query itself contains explicit test intent (`test`, `tests`, `testing`, `spec`, `assert`, `fixture`, `mock`).
3. **Query-Aware Signature Selection & Non-Blank Compact Fallback (`src/outline.rs`, `src/plan.rs`, `src/main.rs`)**
   * Update `extract_signature_near(content, chunk_start_line, match_lines, query: Option<&str>)`:
     * When `query` is provided, tokenize query keywords/identifiers and first check if any definition line in the chunk defines a matching symbol name (e.g. `fn get_selector` for query `"get_selector"`, or `def process_chunk` for `"memoize chunk embedding"`). If so, prefer that definition over an earlier call-site match inside the same chunk.
     * Use this query-aware selector in both `print_outline` (`src/main.rs`) and `build_plan` (`src/plan.rs`).
   * In `print_compact` (`src/main.rs`), when `r.match_lines.is_empty()`:
     * Fall back to `extract_signature_near(&r.chunk.content, r.chunk.start_line, &[], Some(&query))` or, for imports-only chunks with no definition (`src/encoder.rs:1-13`), the first non-blank, non-comment line.
     * Print this preview with an indented `sig:` / `preview:` prefix (not `L<n>:`) so callers and agents do not mistake it for a literal keyword match line.
4. **Controlled Input Enrichment (`src/index/create.rs`)**
   * `enrich_for_sparse` already appends file stem and directory parts. Extend it to also include `chunk.scope` (if any) and split identifier sub-tokens (`crate::tokens::tokenize`) only if benchmarked against the baseline without degrading exact-symbol precision.
   * For dense encoding (`SemanticIndex`), evaluate prepending `file_path` and `chunk.scope` to the encoding input buffer (never mutating `chunk.content`) against held-out natural-language and symbol queries before enabling by default.

---

### Phase 2: Filter Enforcement, Scoped Boosting & Score Calibration (`src/index/mod.rs`, `src/search.rs`, `src/ranking/boosting.rs`)

1. **Strict Filter Intersection & Universal Selector Enforcement (`src/index/mod.rs`, `src/search.rs`, `src/ranking/boosting.rs`)**
   * **In `ThembleIndex::get_selector` (`src/index/mod.rs:233-256`):**
     * Compute `lang_indices: Option<HashSet<usize>>` when `filter_languages` is `Some` (case-insensitive, supporting language names like `"rust"` and extensions like `"rs"`).
     * Compute `path_indices: Option<HashSet<usize>>` when `filter_paths` is `Some`. Keep library `filter_paths` exact-match (or normalized relative path match) for backward compatibility, and support prefix/directory matching when explicitly requested via CLI `--path-filter`.
     * Intersect `lang_indices` and `path_indices` when both are `Some`.
     * When either filter is `Some` and the resulting set is empty, return `Some(vec![])` (not `None`), and immediately return `Vec::new()` in `ThembleIndex::search` when `selector == Some(&[])`.
   * **In `search_hybrid`, `apply_query_boost`, `boost_sibling_chunks`, and `boost_from_graph`:**
     * Pass `selector_mask: Option<&[bool]>` (via `selector_to_mask`) into all post-retrieval boost functions.
     * Every candidate insertion (`scan_non_candidates`, `boost_sibling_chunks`, `boost_from_graph`) must check `selector_mask.is_none_or(|m| m[idx])` before inserting into `combined`. Assert in tests that `0` out-of-selector chunks ever appear in results regardless of sibling or graph edges.
   * **In `Commands::Search` (`src/main.rs`):**
     * Expose `--lang <LANGS>` (comma-separated) and `--path <PATHS>` / `--path-filter`.
     * Explicitly defer exposing `--alpha` on the CLI; `resolve_alpha` remains internal.
2. **Scope `boost_sibling_chunks` and `boost_from_graph` via `file_mapping` (`src/search.rs`)**
   * Pass `file_mapping: &HashMap<String, Vec<usize>>` into `search_hybrid`.
   * **`boost_sibling_chunks`**: Only inspect chunks belonging to files already present in `combined` (via `file_mapping`), and match query keywords against tokenized chunk words (`crate::tokens::tokenize`) rather than substring `.contains()`.
   * **`boost_from_graph`**: Look up dependency and dependent chunks in `O(1)` via `file_mapping.get(dep_fp)`. Instead of inserting chunk #0 (which is often imports-only), select the neighbor file's best eligible definition chunk (non-test chunk containing a definition signature, or highest-scoring chunk if already present).
3. **Pre-compile Definition Regex per Query (`src/ranking/boosting.rs:132-143`)**
   * Compile the symbol definition regex pair (`general`, `sql`) once per query in `boost_symbol_definitions` and `boost_embedded_symbols` instead of calling `Regex::new` inside `chunk_defines_symbol` for every chunk.
4. **Independent Evaluation of RRF & Score Calibration (`src/search.rs`)**
   * Keep `RRF_K = 60.0` as the baseline until Phase 1 and Phase 2 filter/boost fixes are measured.
   * Test `RRF_K` adjustments (`20.0` vs `60.0`) and raw-score blending independently against recorded baseline queries (`chunking tree sitter`, `chunk_with_tree_sitter`, `get_selector`, `memoize chunk embedding`, `webhook polling incremental update`), verifying single-candidate and equal-score edge cases and ensuring `-k` changes do not flip the top-1 winner. Only adopt parameter changes that improve natural-language recall without regressing exact-symbol rank 1.

---

### Phase 3: Dependency Graph Accuracy & Structural-Only CLI Path (`src/graph.rs`, `src/main.rs`, `src/tree.rs`)

1. **Qualified Module Paths & Re-Export Resolution in `DependencyGraph` (`src/graph.rs`)**
   * **Qualified path resolution before stem fallback:**
     * For Rust `crate::a::b::Item` / `super::a::Item` (and analogous TS/Python module paths), resolve the module path prefix (`src/a/b.rs`, `src/a/b/mod.rs`, `src/a.rs`, `src/a/mod.rs`) against known repository paths before falling back to bare `stem_index`. This prevents ambiguity when two directories share the same module name (e.g. `foo/ranking/mod.rs` vs `bar/ranking/mod.rs`).
     * Index `mod.rs`, `index.ts`/`index.js`, and `__init__.py` under their parent directory module path as well as their file path.
   * **Following `pub use` / re-exports:**
     * Record `pub use` / `export * from` / `__all__` re-export declarations in `FileNode`.
     * When `src/search.rs` imports `crate::ranking::{apply_query_boost, rerank_topk, resolve_alpha}` and `src/ranking/mod.rs` re-exports them from `boosting`, `penalties`, and `weighting`, add dependency edges both to the module entrypoint (`src/ranking/mod.rs`) and to the defining submodules (`src/ranking/boosting.rs`, `src/ranking/penalties.rs`, `src/ranking/weighting.rs`) so both `deps src/search.rs` and `impact src/ranking/mod.rs` / `impact src/ranking/boosting.rs` are complete.
2. **Structural-Only Index Path for `tree`, `deps`, and `impact` (`src/index/mod.rs`, `src/main.rs`)**
   * Add a structural constructor (`ThembleIndex::from_path_structural` or `StructuralIndex`) that runs file walking, Tree-sitter chunking, and `DependencyGraph` resolution (backed by Phase 0's structural cache stage) **without** loading `StaticEncoder` or `SparseIndex`.
   * Route `Commands::Tree`, `Commands::Deps`, and `Commands::Impact` through this path so they succeed even in environments with no embedding models present and avoid all neural model initialization overhead.
3. **Deduplicate `tree --symbols` (`src/tree.rs`)**
   * In `src/tree.rs:top_level_symbols`, deduplicate symbol names per file while preserving declaration order so `struct Foo` + `impl Foo` only emits `Foo` once within the per-file symbol list.

---

## Baseline & Acceptance Verification Suite

1. **Baseline Recording (Before Code Changes)**
   * Record exact ranks, scores, and displayed signatures/lines for:
     * `themble search "chunking tree sitter" . --compact -k 5` (must lift `src/chunking.rs` `chunk_with_tree_sitter` into top 5 and demote `#[cfg(test)]` chunk)
     * `themble search "chunk_with_tree_sitter" . --compact -k 5` (must preserve `src/chunking.rs` `chunk_with_tree_sitter` at rank 1)
     * `themble search "get_selector" . --outline -k 5` (must display `fn get_selector` signature on the top hit, not `pub fn search`)
     * `themble search "get_selector" . --compact -k 5` (must show `preview:` / `sig:` fallback on 0-match chunks instead of blank headers)
     * `themble search "test_rust_tree_sitter_chunking" . --compact -k 5` (explicit test query must still surface test chunks without penalty suppression)
2. **Filter & Graph Verification**
   * Unit and CLI tests asserting `0` out-of-filter results when `--lang` and/or `--path` are active, including when graph neighbors or sibling chunks exist outside the filter, when filters are disjoint, and when a filter matches 0 files.
   * `themble deps src/search.rs . --tree` must include `src/ranking/mod.rs` (and re-exported submodules), and `themble impact src/ranking/mod.rs . --tree` must include `src/search.rs`.
   * Unit test with two identically named module directories (`a/ranking/mod.rs` and `b/ranking/mod.rs`) verifying qualified path resolution picks the right one.
3. **Startup & Offline Structural Verification**
   * Run `themble tree . --symbols`, `themble deps src/search.rs . --tree`, and `themble impact src/search.rs . --tree` with `THEMBLE_MODEL_PATH=/nonexistent` and `THEMBLE_SPARSE_MODEL_PATH=/nonexistent` to prove structural commands require no model files.
   * Measure cold vs. warm index open times and assert `0` files parsed / `0` chunks encoded on warm unchanged runs.

```bash
cargo test 2>&1 | themble digest
themble tree . --symbols
themble deps src/search.rs . --tree
themble impact src/ranking/mod.rs . --tree
themble search "chunking tree sitter" . --compact -k 5
themble search "chunk_with_tree_sitter" . --compact -k 5
themble search "get_selector" . --outline -k 5
themble search "get_selector" . --compact -k 5
themble search "rrf_scores" . --lang python --compact -k 3
```
