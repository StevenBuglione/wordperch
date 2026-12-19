use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16;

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

pub fn surname_key(name: &str) -> String {
    let n = utf16::trim(name).to_lowercase();
    if n.contains(',') {
        return n;
    }
    let parts: Vec<&str> = n
        .split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'])
        .filter(|p| !p.is_empty())
        .collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{last} {}", rest.join(" ")),
        _ => n,
    }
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

    #[test]
    fn sorts_writers_by_surname() {
        assert_eq!(surname_key(" Frank Herbert "), "herbert frank");
        assert_eq!(surname_key("Le Guin, Ursula K."), "le guin, ursula k.");
        assert_eq!(surname_key("Plato"), "plato");
        assert_eq!(surname_key("Ana\u{A0}Ruiz"), "ana\u{A0}ruiz");
    }
}
