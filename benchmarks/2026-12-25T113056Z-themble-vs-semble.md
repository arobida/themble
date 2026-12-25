# themble vs semble

- **Date (UTC):** 2026-12-25T113056Z
- **Context:** full benchmark of Blood port on HEAD, fresh build first on PATH
- **Command:** `python3 scripts/compare_semble.py . docs/eval_set_100.json`
- **Git:** 961cb48 (dirty (1 files))

## Results

```
cat              n | tool       R@1   R@5  R@10    MRR
all            100 | themble    62%   94%   97%  0.743
all            100 | semble      0%    1%    1%  0.003
acronym         10 | themble    30%   90%  100%  0.493
acronym         10 | semble      0%   10%   10%  0.025
exact_symbol    30 | themble    77%   97%  100%  0.866
exact_symbol    30 | semble      0%    0%    0%  0.000
korean          10 | themble    10%   60%   70%  0.272
korean          10 | semble      0%    0%    0%  0.000
nl_feature      40 | themble    68%  100%  100%  0.797
nl_feature      40 | semble      0%    0%    0%  0.000
scenario        10 | themble    80%  100%  100%  0.883
scenario        10 | semble      0%    0%    0%  0.000
themble: latency median 59ms p95 69ms | k=5 text output median 1431.0B mean 1500B
semble: latency median 584ms p95 614ms | k=5 text output median 3175.5B mean 3139B
themble better: 96 semble better: 0 tie: 4
  diff #1 [exact_symbol] 'filter_low_scores': themble=1 semble=None
  diff #2 [exact_symbol] 'search_hybrid': themble=2 semble=None
  diff #3 [exact_symbol] 'tokenize': themble=1 semble=None
  diff #4 [exact_symbol] 'rerank_topk': themble=1 semble=None
  diff #5 [exact_symbol] 'apply_query_boost': themble=1 semble=None
  diff #6 [exact_symbol] 'extract_signature': themble=2 semble=None
  diff #7 [exact_symbol] 'find_match_lines': themble=2 semble=None
  diff #8 [exact_symbol] 'boost_sibling_chunks': themble=1 semble=None
  diff #9 [exact_symbol] 'smart_strip': themble=2 semble=None
  diff #10 [exact_symbol] 'resolve_alpha': themble=1 semble=None
  diff #11 [exact_symbol] 'split_identifier': themble=3 semble=None
  diff #12 [exact_symbol] 'DependencyGraph': themble=1 semble=None
  diff #13 [exact_symbol] 'StaticEncoder': themble=7 semble=None
  diff #14 [exact_symbol] 'format_savings_report': themble=1 semble=None
  diff #15 [exact_symbol] 'truncate_line': themble=1 semble=None
  diff #16 [exact_symbol] 'digest_cargo': themble=1 semble=None
  diff #17 [exact_symbol] 'digest_ci': themble=1 semble=None
  diff #18 [exact_symbol] 'digest_tsc': themble=1 semble=None
  diff #19 [exact_symbol] 'digest_pnpm': themble=1 semble=None
  diff #20 [exact_symbol] 'digest_pytest': themble=1 semble=None
  diff #21 [exact_symbol] 'digest_go_test': themble=1 semble=None
  diff #22 [exact_symbol] 'digest_gradle': themble=1 semble=None
  diff #23 [exact_symbol] 'digest_ruff': themble=1 semble=None
  diff #24 [exact_symbol] 'digest_mypy': themble=1 semble=None
  diff #25 [exact_symbol] 'digest_compiler': themble=1 semble=None
  diff #26 [exact_symbol] 'extract_signature_near': themble=2 semble=None
  diff #27 [exact_symbol] 'is_well_formed': themble=1 semble=None
  diff #28 [exact_symbol] 'build_plan': themble=1 semble=None
  diff #29 [exact_symbol] 'print_plan': themble=1 semble=None
  diff #30 [exact_symbol] 'is_likely_minified': themble=1 semble=None
  diff #31 [nl_feature] 'noise filter threshold low score': themble=1 semble=None
  diff #32 [nl_feature] 'tree-sitter AST function chunking': themble=2 semble=None
  diff #33 [nl_feature] 'BM25 keyword scoring': themble=1 semble=None
  diff #34 [nl_feature] 'semantic embedding model loading safetensors': themble=1 semble=None
  diff #35 [nl_feature] 'dependency graph imports symbols': themble=1 semble=None
  diff #36 [nl_feature] 'compact output format with line numbers': themble=1 semble=None
  diff #37 [nl_feature] 'JSON output strip comments': themble=2 semble=None
  diff #38 [nl_feature] 'hybrid search RRF fusion': themble=2 semble=None
  diff #39 [nl_feature] 'unicode tokenizer non-ASCII': themble=3 semble=None
  diff #40 [nl_feature] 'git url clone shallow': themble=1 semble=None
  diff #41 [nl_feature] 'command line subcommand clap parser': themble=1 semble=None
  diff #42 [nl_feature] 'file walker gitignore respect': themble=1 semble=None
  diff #43 [nl_feature] 'multi-line function signature join': themble=3 semble=None
  diff #44 [nl_feature] 'matching line numbers extraction from chunk': themble=5 semble=None
  diff #45 [nl_feature] 'directory grouping output mode': themble=4 semble=None
  diff #46 [nl_feature] 'impact analysis transitive file changes': themble=3 semble=None
  diff #47 [nl_feature] 'find related similar code chunk': themble=2 semble=None
  diff #48 [nl_feature] 'test file penalty path': themble=1 semble=None
  diff #49 [nl_feature] 'definition boost symbol query': themble=1 semble=None
  diff #50 [nl_feature] 'save token savings stats history': themble=1 semble=None
  diff #51 [nl_feature] 'build output cargo progress lines stripped': themble=1 semble=None
  diff #52 [nl_feature] 'GitHub Actions log compression group block': themble=1 semble=None
  diff #53 [nl_feature] 'TypeScript error grouping by code': themble=1 semble=None
  diff #54 [nl_feature] 'pytest failed test traceback preserved': themble=1 semble=None
  diff #55 [nl_feature] 'go test panic stack trace framework strip': themble=1 semble=None
  diff #56 [nl_feature] 'gradle build banner welcome removal': themble=1 semble=None
  diff #57 [nl_feature] 'ruff lint rule code grouping': themble=1 semble=None
  diff #58 [nl_feature] 'ANSI escape sequence stripping': themble=3 semble=None
  diff #59 [nl_feature] 'compiler diagnostic context caret line': themble=1 semble=None
  diff #60 [nl_feature] 'outline definition near matching line': themble=2 semble=None
  diff #61 [nl_feature] 'outline signature paren depth balanced': themble=1 semble=None
  diff #62 [nl_feature] 'plan exploration flow recommendation': themble=1 semble=None
  diff #63 [nl_feature] 'plan candidate confidence ranking': themble=1 semble=None
  diff #64 [nl_feature] 'skip minified bundled assets filename': themble=1 semble=None
  diff #65 [nl_feature] 'auto detect log format pipeline': themble=1 semble=None
  diff #66 [nl_feature] 'Kotlin language tree-sitter support': themble=4 semble=None
  diff #67 [nl_feature] 'Tokenizers BPE camelCase split': themble=3 semble=None
  diff #68 [nl_feature] 'vector index cosine similarity ndarray': themble=1 semble=None
  diff #69 [nl_feature] 'graph boost score propagate dependents': themble=1 semble=None
  diff #70 [nl_feature] 'chunk language detection extension map': themble=1 semble=None
  diff #71 [acronym] 'RRF': themble=7 semble=None
  diff #72 [acronym] 'AST': themble=4 semble=None
  diff #73 [acronym] 'BM25': themble=5 semble=None
  diff #74 [acronym] 'CLI': themble=1 semble=None
  diff #75 [acronym] 'HF hub download model': themble=4 semble=None
  diff #76 [acronym] 'ANSI escape code': themble=1 semble=None
  diff #77 [acronym] 'CI log': themble=1 semble=None
  diff #78 [acronym] 'PCA dimension reduction': themble=2 semble=None
  diff #80 [acronym] 'JSON output structured': themble=3 semble=None
  diff #83 [korean] '검색 결과 점수 필터링': themble=4 semble=None
  diff #84 [korean] '의존성 분석': themble=3 semble=None
  diff #85 [korean] '트리시터 청크 분할': themble=2 semble=None
  diff #87 [korean] 'GitHub Actions 로그 압축': themble=3 semble=None
  diff #88 [korean] '에러 보존 traceback': themble=5 semble=None
  diff #89 [korean] '탐색 계획 신뢰도 후보 파일': themble=10 semble=None
  diff #90 [korean] 'minified 파일 스킵 필터': themble=1 semble=None
  diff #91 [scenario] 'long file chunks missed in search': themble=1 semble=None
  diff #92 [scenario] 'encode text into static embedding vector': themble=1 semble=None
  diff #93 [scenario] 'smart ranking definition file stem boost': themble=1 semble=None
  diff #94 [scenario] 'build index from local path': themble=1 semble=None
  diff #95 [scenario] 'outline signature one line per chunk': themble=2 semble=None
  diff #96 [scenario] 'stdin pipe digest auto detect': themble=1 semble=None
  diff #97 [scenario] 'skip vendor minified js library': themble=1 semble=None
  diff #98 [scenario] 'ground truth top-k retrieval candidate': themble=1 semble=None
  diff #99 [scenario] 'JSON output for tool integration pipeline': themble=3 semble=None
  diff #100 [scenario] 'low confidence candidate lead not fact': themble=1 semble=None
```
