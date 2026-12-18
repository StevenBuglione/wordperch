//! What the catalogue offers a search besides its books (Kotlin `Catalog.authorsMatching`, `Catalog.names`, `folded`
//! and `Library.kt`'s `nearestSpelling`): the writers whose own names match, and the nearest spelling among the
//! names the reader may see when nothing matched.
//!
//! Lengths and letters are counted as Kotlin counts them, in UTF-16 units.

use std::sync::LazyLock;

use regex::Regex;
use rusqlite::Connection;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization as _;
use wordperch_domain::kotlin;

use super::query::{Author, JOINED, View, fts_query, search_terms};

/// Accents and case left out, as the search index leaves them out (`folded`): NFD without its non-spacing marks,
/// lower-cased.
pub fn folded(text: &str) -> String {
    text.nfd()
        .filter(|&c| get_general_category(c) != GeneralCategory::NonspacingMark)
        .collect::<String>()
        .to_lowercase()
}

impl View {
    /// Writers whose own name has every word of `text`, each as the start of a word, accents and case aside
    /// (`Catalog.authorsMatching`).
    pub fn authors_matching(&self, db: &Connection, text: &str) -> rusqlite::Result<Vec<Author>> {
        let Some(matched) = fts_query(text, Some("writers")) else {
            return Ok(Vec::new());
        };
        let terms: Vec<String> = search_terms(text).into_iter().map(folded).collect();
        // The index finds the books; each of their writers' own names must then have every word.
        let found: Vec<(String, String, String)> = db
            .prepare(
                "
                SELECT DISTINCT w.connection_id, w.person_id, w.name FROM catalog_search f JOIN catalog_book b ON b.rowid = f.rowid
                JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
                WHERE catalog_search MATCH ?
            ",
            )?
            .query_map([&matched], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut people: Vec<(String, String)> = Vec::new();
        for (from, person, name) in found {
            let words: Vec<String> = search_terms(&name).into_iter().map(folded).collect();
            let named = terms.iter().all(|t| words.iter().any(|w| w.starts_with(t.as_str())));
            let pair = (from, person);
            if named && !people.contains(&pair) {
                people.push(pair);
            }
        }
        self.authors_of(db, Some(&people))
    }

    /// The titles, series and writers the reader may see, for suggesting a spelling when a search finds nothing
    /// (`Catalog.names`).
    pub fn names(&self, db: &Connection) -> rusqlite::Result<Vec<String>> {
        let at = self.visible();
        let sql = format!(
            "
            SELECT b.title {JOINED} WHERE {at} UNION SELECT s.name {JOINED} WHERE {at}
            UNION SELECT w.name {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                AND w.upstream_chapter=b.upstream_chapter WHERE {at}
        "
        );
        db.prepare(&sql)?.query_map([], |r| r.get(0))?.collect()
    }
}

/// Damerau-Levenshtein (optimal string alignment) over UTF-16 units: a swap of two letters counts as one.
fn distance(a: &[u16], b: &[u16]) -> usize {
    let mut d = vec![vec![0_usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}'’]{3,}").unwrap_or_else(|_| unreachable!()));

/// The first of `candidates` nearest `q` by spelling, within `allowed` and not equal to it.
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

/// The name or word in `names` nearest to `query` by spelling, when it is near enough to be a typo: whole names are
/// tried first ("Dnue" → "Dune"), then single words in them ("lanturn" → "Lantern") (`nearestSpelling`).
pub fn nearest_spelling(query: &str, names: &[String]) -> Option<String> {
    let q = kotlin::trim(query).to_lowercase();
    let units: Vec<u16> = q.encode_utf16().collect();
    if units.len() < 3 {
        return None;
    }
    let allowed = match units.len() {
        0..=4 => 1,
        5..=8 => 2,
        _ => 3,
    };
    let near = |text: &str| kotlin::utf16_len(text).abs_diff(units.len()) <= allowed;
    let mut whole: Vec<&str> = Vec::new();
    for name in names.iter().map(|n| kotlin::trim(n)) {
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
        // An exact word isn't a misspelling.
        assert_eq!(nearest_spelling("hours", &[]), None);
        assert_eq!(nearest_spelling("hours", &names()), None);
        // Two words are never matched one word at a time.
        assert_eq!(nearest_spelling("lantren keper x", &["Lantern".to_owned()]), None);
    }

    #[test]
    fn folds_accents_and_case() {
        assert_eq!(folded("Élodie"), "elodie");
        assert_eq!(folded("ÖLBERG"), "olberg");
        assert_eq!(folded("Ærø"), "ærø");
    }
}
