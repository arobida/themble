// Language ids: the order must match LANGS in main.blood.
const TSLanguage *tree_sitter_rust(void);
const TSLanguage *tree_sitter_python(void);
const TSLanguage *tree_sitter_javascript(void);
const TSLanguage *tree_sitter_typescript(void);
const TSLanguage *tree_sitter_tsx(void);
const TSLanguage *tree_sitter_go(void);
const TSLanguage *tree_sitter_java(void);
const TSLanguage *tree_sitter_c(void);
const TSLanguage *tree_sitter_cpp(void);
const TSLanguage *tree_sitter_kotlin(void);
const TSLanguage *tree_sitter_ruby(void);
const TSLanguage *tree_sitter_php(void);
const TSLanguage *tree_sitter_swift(void);
#define BSG_BUILTIN 13
static const TSLanguage *(*const bsg_builtin[])(void) = {
  tree_sitter_rust,
  tree_sitter_python,
  tree_sitter_javascript,
  tree_sitter_typescript,
  tree_sitter_tsx,
  tree_sitter_go,
  tree_sitter_java,
  tree_sitter_c,
  tree_sitter_cpp,
  tree_sitter_kotlin,
  tree_sitter_ruby,
  tree_sitter_php,
  tree_sitter_swift,
};
