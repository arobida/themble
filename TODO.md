# Remaining work

- **Config/doc structure:** Add AST symbol and structural chunking rules for HTML, CSS, JSON, TOML, YAML, and Markdown. These grammars parse today; CSS `@import` extraction is wired, but the remaining config/doc formats use line-based chunks.

- **SQL support:** Deferred. The SQL tree-sitter grammar generates a 45 MB `parser.c`, which exceeds the Blood package-tree size limit. Consider as a future standalone extension if needed.

- **Grammar coverage:** Current state: 27 languages, 28 grammar IDs (including `tsx` and `markdown_inline`). 20 code languages have AST symbol and import rules. Check [themble-grammars v0.4.0](https://github.com/arobida/themble-grammars/releases/tag/v0.4.0) for the full list and license compliance.
