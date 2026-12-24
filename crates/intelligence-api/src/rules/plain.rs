use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16;

type Rule = (LazyLock<Option<Regex>>, &'static str);

static RULES: [Rule; 8] = [
    (LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").ok()), " "),
    (LazyLock::new(|| Regex::new(r"!?\[([^\]]*)\]\([^)]*\)").ok()), "$1"),
    (
        LazyLock::new(|| Regex::new(r"\s*\[\s*[ckp]?[0-9]{1,3}(?:\s*[,;]\s*[ckp]?[0-9]{1,3})*\s*\]").ok()),
        "",
    ),
    (
        LazyLock::new(|| Regex::new(r"^(?:\s*(?:#{1,6}|>|[-*+]|[0-9]{1,3}[.)]|\[[ xX]\])(?:\s+|$))+").ok()),
        "",
    ),
    (LazyLock::new(|| Regex::new(r"`+|\*\*+|__+|~~+").ok()), ""),
    (LazyLock::new(|| Regex::new(r"\*([^\s*](?:[^*]*[^\s*])?)\*").ok()), "$1"),
    (
        LazyLock::new(|| Regex::new(r"(^|[^\w])_([^\s_](?:[^_]*[^\s_])?)_($|[^\w])").ok()),
        "$1$2$3",
    ),
    (LazyLock::new(|| Regex::new(r"(^|\s)[*_]([^\s*_])").ok()), "$1$2"),
];

fn unmarked(line: &str) -> String {
    let bare = RULES
        .iter()
        .fold(line.to_owned(), |line, (rule, with)| match rule.as_ref() {
            Some(rule) => rule.replace_all(&line, *with).into_owned(),
            None => line,
        });
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn plain_line(line: &str) -> String {
    let line = line.trim();
    let says = |text: &str| text.chars().any(char::is_alphanumeric);
    if line.starts_with("```") || line.starts_with("~~~") || !says(line) {
        return String::new();
    }
    if line.starts_with('|') {
        let cells = line.split('|').map(unmarked).filter(|cell| says(cell));
        return cells.collect::<Vec<_>>().join(", ");
    }
    unmarked(line)
}

pub fn first_line(text: &str) -> Option<String> {
    let mut lines = utf16::lines(text).into_iter().map(plain_line);
    lines.find(|line| !line.is_empty())
}

pub fn last_line(text: &str) -> Option<String> {
    let mut lines = utf16::lines(text).into_iter().rev().map(plain_line);
    lines.find(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        marked: String,
        plain: String,
    }

    #[test]
    fn a_line_out_of_an_answer_reads_as_plain_words() {
        let cases = include_str!("../../../../tests/fixtures/intelligence/plain-lines.json");
        let cases: Vec<Case> = serde_json::from_str(cases).unwrap();
        for Case { marked, plain } in cases {
            assert_eq!(plain_line(&marked), plain, "{marked}");
            assert_eq!(plain_line(&plain), plain, "{plain}");
        }
    }

    #[test]
    fn a_text_gives_its_first_and_last_words_and_skips_rules() {
        let text = "---\n\n## *The Lantern Road*\n\nMara waits. [1]\n\n- **Bell** sleeps\n\n***\n";
        assert_eq!(first_line(text).as_deref(), Some("The Lantern Road"));
        assert_eq!(last_line(text).as_deref(), Some("Bell sleeps"));
        assert_eq!((first_line("---\n"), last_line("")), (None, None));
    }
}
