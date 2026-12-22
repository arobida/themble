# Incremental index verification

Corpus: source at `080a7ab`, default dense and sparse models, release CLI, five results. The baseline was recorded in the checkout before editing. The comparison used a clean archive of the same commit so changes to the implementation did not move the target lines.

| Query | Baseline | Final (same corpus) |
| --- | --- | --- |
| chunking tree sitter | implementation outside top 5; tests #1 | implementation #4 (0.0205) |
| chunk_with_tree_sitter | #1 (0.1642) | #1 (0.1630) |
| get_selector | #1 (0.1355), displayed search | #1 (0.1276), displayed get_selector |
| test_rust_tree_sitter_chunking | #1 (0.0548) | #1 (0.0489) |
| memoize chunk embedding | search.rs #1 | index/mod.rs #1 |
| webhook polling incremental update | digest.rs #1 | digest.rs #1 |

The last two queries are probes, not labelled relevant hits. On the updated checkout, all six queries kept the same winner at k=1, 5 and 10. Both outline and plan showed the requested selector declaration.

## Startup

One pair of separate invocations of `search "chunking tree sitter" --json -k 5` on the archive with an isolated cache, model files already downloaded. Wall times include CLI startup, model loading and querying; not a filesystem-cold benchmark.

| Index | Wall ms | Files parsed | Dense docs | Sparse docs |
| --- | ---: | ---: | ---: | ---: |
| Empty | 202 | 26 | 244 | 249 |
| Unchanged | 134 | 0 | 0 | 0 |

Switching only the sparse override to a local snapshot on a one-document fixture encoded 0 dense and 1 sparse document; switching only the dense override next encoded 1 dense and 0 sparse. A subsequent reopen encoded neither.

## Calibration

Compared each change independently on the archive after splitting and selector fixes, before adding declaration-aware sibling scoring. With RRF K=60, K=20, an 80:20 RRF/min-max raw score blend, dense path/scope prefixes, or sparse scope plus identifier tokens, the implementation was outside the first five for the natural-language chunking query. All variants kept the exact symbol, selector and explicit test queries at #1, as well as the additional probes `resolve_alpha` and `strip comments`. No variant justified changing the defaults. Giving sibling declarations with multiple matching identifier words the same starting score as their file's strongest matching chunk brought the implementation into the top five.

## Original CLI output

Compact queries, followed by the selector outline. Scores are in rank order.

<details>
<summary>Before changes</summary>

```text
chunking tree sitter
0.0431	src/chunking.rs:286-523
  L290:	fn test_rust_tree_sitter_chunking_small() {
  L311:	fn test_rust_tree_sitter_splits_large() {
  L325:	fn test_python_tree_sitter_chunking() {
  L348:	fn test_javascript_tree_sitter_chunking() {
  L370:	fn test_go_tree_sitter_chunking() {
  L392:	fn test_kotlin_tree_sitter_chunking_small() {
  L420:	fn test_kotlin_tree_sitter_uses_definition_boundaries() {
  L439:	fn test_ruby_tree_sitter_chunking() {
  L470:	fn test_php_tree_sitter_chunking() {
  L496:	fn test_swift_tree_sitter_chunking() {
0.0262	src/graph.rs:1-51
  L4:	use tree_sitter::{Language, Node, Parser};
  L8:	"rust" => tree_sitter_rust::LANGUAGE,
  L9:	"python" => tree_sitter_python::LANGUAGE,
  L10:	"javascript" => tree_sitter_javascript::LANGUAGE,
  L11:	"typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
  L12:	"go" => tree_sitter_go::LANGUAGE,
  L13:	"java" => tree_sitter_java::LANGUAGE,
  L14:	"c" => tree_sitter_c::LANGUAGE,
  L15:	"cpp" => tree_sitter_cpp::LANGUAGE,
  L16:	"kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
  L17:	"ruby" => tree_sitter_ruby::LANGUAGE,
  L18:	"php" => tree_sitter_php::LANGUAGE_PHP,
  L19:	"swift" => tree_sitter_swift::LANGUAGE,
0.0234	src/tokens.rs:100-166
  L142:	let tokens = tokenize("Tree-sitter AST 기반 청킹");
  L143:	assert!(tokens.contains(&"tree".to_string()));
  L144:	assert!(tokens.contains(&"sitter".to_string()));
0.0210	src/chunking.rs:1-31
  L1:	use tree_sitter::{Language, Node, Parser};
  L14:	"rust" => tree_sitter_rust::LANGUAGE,
  L15:	"python" => tree_sitter_python::LANGUAGE,
  L16:	"javascript" => tree_sitter_javascript::LANGUAGE,
  L17:	"typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
  L18:	"go" => tree_sitter_go::LANGUAGE,
  L19:	"java" => tree_sitter_java::LANGUAGE,
  L20:	"c" => tree_sitter_c::LANGUAGE,
  L21:	"cpp" => tree_sitter_cpp::LANGUAGE,
  L22:	"kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
  L23:	"ruby" => tree_sitter_ruby::LANGUAGE,
  L24:	"php" => tree_sitter_php::LANGUAGE_PHP,
  L25:	"swift" => tree_sitter_swift::LANGUAGE,
0.0198	src/tree.rs:60-128
  L67:	opts: &TreeOptions,
chunk_with_tree_sitter
0.1642	src/chunking.rs:142-192
  L142:	fn chunk_with_tree_sitter(source: &str, language: &str) -> Option<Vec<ChunkBoundary>> {
  L146:	let tree = parser.parse(source, None)?;
  L147:	let root = tree.root_node();
  L175:	boundaries.push(ChunkBoundary {
  L188:	DESIRED_CHUNK_LENGTH_CHARS,
0.0270	src/graph.rs:1-51
  L4:	use tree_sitter::{Language, Node, Parser};
  L8:	"rust" => tree_sitter_rust::LANGUAGE,
  L9:	"python" => tree_sitter_python::LANGUAGE,
  L10:	"javascript" => tree_sitter_javascript::LANGUAGE,
  L11:	"typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
  L12:	"go" => tree_sitter_go::LANGUAGE,
  L13:	"java" => tree_sitter_java::LANGUAGE,
  L14:	"c" => tree_sitter_c::LANGUAGE,
  L15:	"cpp" => tree_sitter_cpp::LANGUAGE,
  L16:	"kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
  L17:	"ruby" => tree_sitter_ruby::LANGUAGE,
  L18:	"php" => tree_sitter_php::LANGUAGE_PHP,
  L19:	"swift" => tree_sitter_swift::LANGUAGE,
0.0240	src/tokens.rs:100-166
  L142:	let tokens = tokenize("Tree-sitter AST 기반 청킹");
  L143:	assert!(tokens.contains(&"tree".to_string()));
  L144:	assert!(tokens.contains(&"sitter".to_string()));
0.0202	src/main.rs:552-581
  L556:	r.score, r.chunk.file_path, r.chunk.start_line, r.chunk.end_line
  L567:	let sig = extract_signature_near(&r.chunk.content, r.chunk.start_line, &match_nums)
  L568:	.unwrap_or_else(|| format!("(lines {}-{})", r.chunk.start_line, r.chunk.end_line));
  L576:	r.score, r.chunk.file_path, r.chunk.start_line, r.chunk.end_line, match_suffix, sig
get_selector
0.1355	src/index/mod.rs:32-263
  L162:	let selector = self.get_selector(filter_languages, filter_paths);
  L163:	let selector_ref = selector.as_deref();
  L173:	selector_ref,
  L182:	let selector = source
  L185:	.and_then(|lang| self.language_mapping.get(lang))
  L195:	.query(&query_embedding, top_k + 1, selector);
  L233:	fn get_selector(
  L241:	if let Some(ids) = self.language_mapping.get(lang) {
  L248:	if let Some(ids) = self.file_mapping.get(path) {
0.0294	src/search.rs:145-180
  L150:	selector: Option<&[usize]>,
  L152:	let mask = selector_to_mask(selector, chunks.len());
  L153:	let scores = sparse_index.get_scores(query, mask.as_deref());
0.0231	src/graph.rs:903-1036
  L928:	if let Some(candidates) = stem_index.get(&mod_name.to_lowercase()) {
  L941:	if let Some(candidates) = stem_index.get(&stem) {
  L965:	if let Some(candidates) = stem_index.get(&last_segment.to_lowercase()) {
  L1001:	if let Some(candidates) = stem_index.get(&last_part.to_lowercase()) {
  L1017:	if let Some(candidates) = symbol_index.get(&last_part.to_lowercase()) {
  L1029:	if let Some(candidates) = stem_index.get(&stem) {
0.0203	src/index/create.rs:44-100
0.0203	src/stats.rs:1-52
test_rust_tree_sitter_chunking
0.0548	src/chunking.rs:286-523
  L289:	#[test]
  L290:	fn test_rust_tree_sitter_chunking_small() {
  L302:	let chunks = chunk_source(source, "test.rs", Some("rust"));
  L310:	#[test]
  L311:	fn test_rust_tree_sitter_splits_large() {
  L316:	let chunks = chunk_source(&source, "test.rs", Some("rust"));
  L324:	#[test]
  L325:	fn test_python_tree_sitter_chunking() {
  L329:	let chunks = chunk_source(&source, "test.py", Some("python"));
  L340:	#[test]
  L341:	fn test_fallback_for_unknown_language() {
  L343:	let chunks = chunk_source(source, "test.xyz", None);
  L347:	#[test]
  L348:	fn test_javascript_tree_sitter_chunking() {
  L362:	let chunks = chunk_source(source, "test.js", Some("javascript"));
  L369:	#[test]
  L370:	fn test_go_tree_sitter_chunking() {
  L384:	let chunks = chunk_source(source, "test.go", Some("go"));
  L391:	#[test]
  L392:	fn test_kotlin_tree_sitter_chunking_small() {
  L419:	#[test]
  L420:	fn test_kotlin_tree_sitter_uses_definition_boundaries() {
  L438:	#[test]
  L439:	fn test_ruby_tree_sitter_chunking() {
  L461:	let chunks = chunk_source(source, "test.rb", Some("ruby"));
  L469:	#[test]
  L470:	fn test_php_tree_sitter_chunking() {
  L488:	let chunks = chunk_source(source, "test.php", Some("php"));
  L495:	#[test]
  L496:	fn test_swift_tree_sitter_chunking() {
  L515:	let chunks = chunk_source(source, "test.swift", Some("swift"));
0.0323	src/graph.rs:1-51
  L4:	use tree_sitter::{Language, Node, Parser};
  L8:	"rust" => tree_sitter_rust::LANGUAGE,
  L9:	"python" => tree_sitter_python::LANGUAGE,
  L10:	"javascript" => tree_sitter_javascript::LANGUAGE,
  L11:	"typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
  L12:	"go" => tree_sitter_go::LANGUAGE,
  L13:	"java" => tree_sitter_java::LANGUAGE,
  L14:	"c" => tree_sitter_c::LANGUAGE,
  L15:	"cpp" => tree_sitter_cpp::LANGUAGE,
  L16:	"kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
  L17:	"ruby" => tree_sitter_ruby::LANGUAGE,
  L18:	"php" => tree_sitter_php::LANGUAGE_PHP,
  L19:	"swift" => tree_sitter_swift::LANGUAGE,
0.0288	src/tokens.rs:100-166
  L103:	#[test]
  L104:	fn test_split_identifier_snake_case() {
  L108:	#[test]
  L109:	fn test_split_identifier_camel_case() {
  L116:	#[test]
  L117:	fn test_split_identifier_simple() {
  L121:	#[test]
  L122:	fn test_tokenize() {
  L132:	#[test]
  L133:	fn test_tokenize_korean() {
  L140:	#[test]
  L141:	fn test_tokenize_mixed_korean_english() {
  L142:	let tokens = tokenize("Tree-sitter AST 기반 청킹");
  L143:	assert!(tokens.contains(&"tree".to_string()));
  L144:	assert!(tokens.contains(&"sitter".to_string()));
  L149:	#[test]
  L150:	fn test_query_keywords_strips_stopwords() {
  L158:	#[test]
  L159:	fn test_query_keywords_splits_identifiers() {
0.0244	src/filter.rs:153-213
  L156:	#[test]
  L157:	fn test_strip_line_comments() {
  L159:	let result = strip_comments(code, Some("rust"));
  L164:	#[test]
  L165:	fn test_keep_doc_comments() {
  L167:	let result = strip_comments(code, Some("rust"));
  L171:	#[test]
  L172:	fn test_strip_block_comments() {
  L174:	let result = strip_comments(code, Some("rust"));
  L179:	#[test]
  L180:	fn test_strip_python_comments() {
  L187:	#[test]
  L188:	fn test_collapse_blank_lines() {
  L194:	#[test]
  L195:	fn test_smart_strip_keeps_signatures() {
  L198:	let result = smart_strip(code, Some("rust"));
  L204:	#[test]
  L205:	fn test_smart_strip_keeps_imports() {
  L207:	let result = smart_strip(code, Some("rust"));
0.0235	src/outline.rs:211-318
  L214:	#[test]
  L215:	fn rust_fn_signature() {
  L222:	#[test]
  L223:	fn rust_multiline_signature_joined() {
  L233:	#[test]
  L240:	#[test]
  L248:	#[test]
  L255:	#[test]
  L262:	#[test]
  L285:	#[test]
  L292:	#[test]
  L303:	#[test]
  L311:	#[test]
memoize chunk embedding
0.0283	src/search.rs:180-259
  L185:	chunks: &[Chunk],
  L194:	let query_embedding = match encoder.encode_single(query) {
  L200:	let semantic_results = semantic_index.query(&query_embedding, candidate_count, selector);
  L235:	boost_multi_chunk_files(&mut combined, chunks);
  L250:	chunk: chunks[idx].clone(),
0.0282	src/index/mod.rs:32-263
  L50:	None => StaticEncoder::load(None).context("Failed to load embedding model")?,
  L112:	None => StaticEncoder::load(None).context("Failed to load embedding model")?,
  L181:	pub fn find_related(&self, source: &Chunk, top_k: usize) -> Vec<SearchResult> {
  L188:	let query_embedding = match self.encoder.encode_single(&source.content) {
  L195:	.query(&query_embedding, top_k + 1, selector);
  L201:	chunk: self.chunks[idx].clone(),
  L213:	for chunk in &self.chunks {
  L214:	if let Some(lang) = &chunk.language {
  L226:	pub fn chunks(&self) -> &[Chunk] {
0.0277	src/chunking.rs:192-228
  L192:	fn merge_adjacent_chunks(chunks: &[ChunkBoundary], desired_length: usize) -> Vec<ChunkBoundary> {
  L206:	merged.push(ChunkBoundary {
  L220:	merged.push(ChunkBoundary {
0.0275	src/index/create.rs:44-100
  L51:	) -> Result<(SparseIndex, SemanticIndex, Vec<Chunk>, DependencyGraph)> {
  L55:	let mut chunks: Vec<Chunk> = Vec::new();
  L71:	let chunk_path = file_path
  L76:	chunks.extend(chunk_source(&source, &chunk_path, language));
  L79:	graph.add_file(&chunk_path, &source, lang);
0.0244	src/main.rs:29-212
  L52:	/// Outline output: one signature line per chunk (smallest token footprint)
  L55:	/// Group results by directory + cap match lines at 3 per chunk
  L58:	/// Embedding model (HF repo id or local path).
  L81:	/// Embedding model (HF repo id or local path).
  L156:	/// Embedding model (HF repo id or local path).
  L187:	/// Encode text to a Model2Vec embedding vector (JSON output)
webhook polling incremental update
0.0136	src/digest.rs:616-631
0.0125	src/stats.rs:86-127
0.0115	src/plan.rs:142-180
0.0113	src/ranking/mod.rs:1-8
0.0111	src/index/create.rs:44-100
0.1355 src/index/mod.rs:32-263 [9m]
  pub fn search( &self, query: &str, top_k: usize, alpha: Option<f64>, filter_languages: Option<&[String]>, filter_paths: Option<&[String]>, ) -> Vec<SearchResult>
0.0294 src/search.rs:145-180 [3m]
  pub fn search_sparse( query: &str, sparse_index: &SparseIndex, chunks: &[Chunk], top_k: usize, selector: Option<&[usize]>, ) -> Vec<SearchResult>
0.0231 src/graph.rs:903-1036 [6m]
  fn resolve_import( raw_import: &str, source_file: &str, stem_index: &HashMap<String, Vec<String>>, file_packages: &HashMap<String, Option<String>>, symbol_index: &HashMap<String, Vec<SymbolCandidate>>, all_paths: &[String], ) -> Option<String>
0.0203 src/stats.rs:127-206
  pub fn format_savings_report(verbose: bool) -> String
0.0203 src/sparse.rs:1-13
  pub struct SparseIndex
```

</details>
