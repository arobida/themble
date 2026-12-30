# Remaining work

- **Native pure-Blood parsers:** Completed for all non-Tree-sitter languages in `walker.blood`: SQL (`sql_parse.blood`), Blood (`blood_parse.blood`), SCSS/Sass (`scss_parse.blood`), and Vue/Svelte SFCs (`sfc_parse.blood`), built on reusable scanning and native-parser abstractions (`scanner.blood`, `native_parse.blood`).

- **Grammar coverage:** Current state: 27 Tree-sitter languages (28 grammar IDs including `tsx` and `markdown_inline`) plus 5 native pure-Blood languages (`sql`, `blood`, `scss`, `vue`, `svelte`). All 31 languages (43 extensions) in `walker.blood` have structural chunking and symbol rules. Check [themble-grammars v0.4.0](https://github.com/arobida/themble-grammars/tree/v0.4.0) for the Tree-sitter list and license compliance.
