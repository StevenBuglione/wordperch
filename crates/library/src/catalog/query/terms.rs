use std::sync::LazyLock;

use regex::Regex;

static TERMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+").unwrap_or_else(|_| unreachable!()));

pub fn search_terms(text: &str) -> Vec<&str> {
    TERMS.find_iter(text).map(|m| m.as_str()).take(8).collect()
}

pub fn fts_query(text: &str, columns: Option<&str>) -> Option<String> {
    let terms = search_terms(text);
    if terms.is_empty() {
        return None;
    }
    let all = terms
        .iter()
        .map(|t| format!("\"{t}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ");
    Some(columns.map_or_else(|| all.clone(), |c| format!("{{{c}}} : ({all})")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_every_word_as_a_prefix() {
        assert_eq!(fts_query("  ", None), None);
        assert_eq!(
            fts_query("Fennel & Fog", None).as_deref(),
            Some(r#""Fennel"* AND "Fog"*"#)
        );
        assert_eq!(
            fts_query("árbol", Some("title")).as_deref(),
            Some(r#"{title} : ("árbol"*)"#)
        );
        assert_eq!(search_terms("a b c d e f g h i j").len(), 8);
        assert_eq!(search_terms("Wren's Atlas, vol.2"), ["Wren", "s", "Atlas", "vol", "2"]);
    }
}
