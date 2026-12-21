mod service;

use std::sync::LazyLock;

use regex::Regex;
use rusqlite::Connection;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization as _;
use wordperch_core::utf16;

use super::query::{Author, JOINED, View, fts_query, search_terms};

pub fn folded(text: &str) -> String {
    text.nfd()
        .filter(|&c| get_general_category(c) != GeneralCategory::NonspacingMark)
        .collect::<String>()
        .to_lowercase()
}

pub fn view_authors_matching(this: &View, db: &Connection, text: &str) -> rusqlite::Result<Vec<Author>> {
    let Some(matched) = fts_query(text, Some("writers")) else {
        return Ok(Vec::new());
    };
    let terms: Vec<String> = search_terms(text).into_iter().map(folded).collect();
    let found : Vec < (String , String , String) > = db . prepare ("
                SELECT DISTINCT w.connection_id, w.person_id, w.name FROM catalog_search f JOIN catalog_book b ON b.rowid = f.rowid
                JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
                WHERE catalog_search MATCH ?
            " ,) ? . query_map ([& matched] , | r | Ok ((r . get (0) ? , r . get (1) ? , r . get (2) ?))) ? . collect :: < rusqlite :: Result < _ > > () ? ;
    let mut people: Vec<(String, String)> = Vec::new();
    for (from, person, name) in found {
        let words: Vec<String> = search_terms(&name).into_iter().map(folded).collect();
        let named = terms.iter().all(|t| words.iter().any(|w| w.starts_with(t.as_str())));
        let pair = (from, person);
        if named && !people.contains(&pair) {
            people.push(pair);
        }
    }
    crate::catalog::query::view_authors_of(this, db, Some(&people))
}

pub fn view_names(this: &View, db: &Connection) -> rusqlite::Result<Vec<String>> {
    let at = crate::catalog::query::view_visible(this);
    let sql = format ! ("
            SELECT b.title {JOINED} WHERE {at} UNION SELECT s.name {JOINED} WHERE {at}
            UNION SELECT w.name {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                AND w.upstream_chapter=b.upstream_chapter WHERE {at}
        ") ;
    db.prepare_cached(&sql)?.query_map([], |r| r.get(0))?.collect()
}

fn distance(a: &[u16], b: &[u16]) -> usize {
    let mut two_up: Vec<usize> = vec![0; b.len() + 1];
    let mut up: Vec<usize> = (0..=b.len()).collect();
    let mut row: Vec<usize> = Vec::with_capacity(b.len() + 1);
    let mut earlier_a = None;
    for (i, &ca) in a.iter().enumerate() {
        row.clear();
        row.push(i + 1);
        let mut earlier_b = None;
        for (j, (pair, &cb)) in up.windows(2).zip(b).enumerate() {
            let &[diag, above] = pair else { break };
            let left = row.last().copied().unwrap_or_default();
            let mut cell = (above + 1).min(left + 1).min(diag + usize::from(ca != cb));
            if earlier_a == Some(cb)
                && earlier_b == Some(ca)
                && let Some(&far) = j.checked_sub(1).and_then(|k| two_up.get(k))
            {
                cell = cell.min(far + 1);
            }
            row.push(cell);
            earlier_b = Some(cb);
        }
        std::mem::swap(&mut two_up, &mut up);
        std::mem::swap(&mut up, &mut row);
        earlier_a = Some(ca);
    }
    up.last().copied().unwrap_or_default()
}

static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}'’]{3,}").unwrap_or_else(|_| unreachable!()));

fn nearest<'a>(q: &[u16], allowed: usize, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut best: Option<(&str, usize)> = None;
    for name in candidates {
        let lower: Vec<u16> = name.to_lowercase().encode_utf16().collect();
        let d = distance(q, &lower);
        if (1..=allowed).contains(&d) && best.is_none_or(|(_, b)| d < b) {
            best = Some((name, d));
        }
    }
    best.map(|(name, _)| name)
}

pub fn nearest_spelling(query: &str, names: &[String]) -> Option<String> {
    let q = utf16::trim(query).to_lowercase();
    let units: Vec<u16> = q.encode_utf16().collect();
    if units.len() < 3 {
        return None;
    }
    let allowed = match units.len() {
        0..=4 => 1,
        5..=8 => 2,
        _ => 3,
    };
    let near = |text: &str| utf16::utf16_len(text).abs_diff(units.len()) <= allowed;
    let mut whole: Vec<&str> = Vec::new();
    for name in names.iter().map(|n| utf16::trim(n)) {
        if !name.is_empty() && near(name) && !whole.contains(&name) {
            whole.push(name);
        }
    }
    if let Some(found) = nearest(&units, allowed, whole.into_iter()) {
        return Some(found.to_owned());
    }
    if q.contains(' ') {
        return None;
    }
    let mut words: Vec<&str> = Vec::new();
    for word in names.iter().flat_map(|n| WORDS.find_iter(n).map(|m| m.as_str())) {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    nearest(&units, allowed, words.into_iter().filter(|w| near(w))).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        [
            "Dune",
            "Frank Herbert",
            "The Lantern Keeper",
            "The Lantern Books",
            "Small Hours",
            "June Okafor",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    #[test]
    fn offers_the_nearest_name_or_word() {
        let names = names();
        assert_eq!(nearest_spelling("Dnue", &names).as_deref(), Some("Dune"));
        assert_eq!(
            nearest_spelling("frank herbet", &names).as_deref(),
            Some("Frank Herbert")
        );
        assert_eq!(nearest_spelling("lantren", &names).as_deref(), Some("Lantern"));
        assert_eq!(nearest_spelling("okafro", &names).as_deref(), Some("Okafor"));
    }

    #[test]
    fn stays_quiet_when_nothing_is_close() {
        assert_eq!(nearest_spelling("zebra", &names()), None);
        assert_eq!(nearest_spelling("du", &names()), None);
        assert_eq!(nearest_spelling("hours", &[]), None);
        assert_eq!(nearest_spelling("hours", &names()), None);
        assert_eq!(nearest_spelling("lantren keper x", &["Lantern".to_owned()]), None);
    }

    #[test]
    fn folds_accents_and_case() {
        assert_eq!(folded("Élodie"), "elodie");
        assert_eq!(folded("ÖLBERG"), "olberg");
        assert_eq!(folded("Ærø"), "ærø");
    }

    #[test]
    fn edit_distance_counts_one_swap_of_neighbours_as_one_edit() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let d = |a: &str, b: &str| distance(&units(a), &units(b));
        assert_eq!(d("kitten", "sitting"), 3);
        assert_eq!(d("ca", "ac"), 1);
        assert_eq!(d("abcd", "acbd"), 1);
        assert_eq!(d("ca", "abc"), 3);
        assert_eq!(d("", "abc"), 3);
        assert_eq!(d("abc", ""), 3);
        assert_eq!(d("tolkein", "tolkien"), 1);
    }
}
