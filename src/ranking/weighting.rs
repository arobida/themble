use crate::ranking::boosting::is_symbol_query;

const ALPHA_SYMBOL: f64 = 0.3;
const ALPHA_NL_IDENT: f64 = 0.5;
const ALPHA_PROSE: f64 = 0.7;

pub fn resolve_alpha(query: &str, alpha: Option<f64>) -> f64 {
    if let Some(a) = alpha {
        return a;
    }
    if is_symbol_query(query) {
        ALPHA_SYMBOL
    } else if query.split_whitespace().count() > 1 && !contains_code_identifier(query) {
        ALPHA_PROSE
    } else {
        ALPHA_NL_IDENT
    }
}

/// True if the query names code identifiers (snake_case, dotted/:: chain, or camelCase).
fn contains_code_identifier(query: &str) -> bool {
    query.split_whitespace().any(|word| {
        let w: String = word
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':'))
            .collect();
        if w.len() < 2 {
            return false;
        }
        w.contains('_')
            || w.contains('.')
            || w.contains(':')
            || w.chars().skip(1).any(|c| c.is_uppercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_gets_higher_semantic_weight() {
        assert_eq!(resolve_alpha("how does authentication work", None), ALPHA_PROSE);
        assert_eq!(resolve_alpha("refresh_token logic", None), ALPHA_NL_IDENT);
        assert_eq!(resolve_alpha("TokenService", None), ALPHA_SYMBOL);
        // a bare lowercase word is an ambiguous symbol, not prose
        assert_eq!(resolve_alpha("tokenize", None), ALPHA_NL_IDENT);
    }
}
