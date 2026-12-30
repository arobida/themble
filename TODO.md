# Remaining work

- **SQL and Blood support:** Completed via zero-FFI pure-Blood parsers (`sql_parse.blood`, `blood_parse.blood`) built on reusable scanning and native-parser abstractions (`scanner.blood`, `native_parse.blood`). No `themble-grammars` bloat or 45 MB `parser.c` required.

- **Grammar coverage:** Current state: 27 Tree-sitter languages (28 grammar IDs including `tsx` and `markdown_inline`) plus 2 native pure-Blood languages (`sql`, `blood`). 28 languages have structural chunking and symbol rules. HTML resource references, CSS imports, and SQL `\i`/`\ir`/`\include`/`\include_relative`/`\.`/`SOURCE` directives feed dependency graphs. Check [themble-grammars v0.4.0](https://github.com/arobida/themble-grammars/tree/v0.4.0) for the Tree-sitter list and license compliance.
