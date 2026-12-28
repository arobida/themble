# Remaining work

- **SQL support:** Deferred. The SQL tree-sitter grammar generates a 45 MB `parser.c`, which exceeds the Blood package-tree size limit. Consider as a future standalone extension if needed.

- **Grammar coverage:** Current state: 27 languages, 28 grammar IDs (including `tsx` and `markdown_inline`). 26 languages have AST structural chunking and symbol rules. HTML resource references and CSS imports feed dependency graphs. Check [themble-grammars v0.4.0](https://github.com/arobida/themble-grammars/tree/v0.4.0) for the full list and license compliance.
