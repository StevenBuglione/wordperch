//! Home's curated rows for one reader (Kotlin `HomeShelves`, #99): plain rules over their own library and history,
//! and the household edition's themed rows narrowed to what they may open and haven't read.
//!
//! - Each row needs [`MIN_BOOKS`] books or it's left out, holds at most [`MAX_BOOKS`], and a book appears in one row.
//! - At most [`MAX_ROWS`]: Next in your series, Unread from authors you finish, Short reads for tonight, Back on your
//!   shelf, Because you read, and the edition's themed rows. When there are more, a pinned or leading theme and the
//!   reader's own shelf come first.
//! - The choice and order hold for the whole day, from the reader and the date: Home doesn't shuffle on every open.
//! - A themed row puts the books nearest the reader's taste first: the genres of the books they finished.

use std::collections::{HashMap, HashSet};

use sha2::{Digest as _, Sha256};

use super::date::Date;

pub const MIN_BOOKS: usize = 3;
pub const MAX_BOOKS: usize = 12;
pub const MAX_ROWS: usize = 5;
/// A short read takes under this long at the reader's Reading speed.
const SHORT_MINUTES: i64 = 120;
/// A started book untouched this long is back on the shelf.
const STALE_SECONDS: i64 = 183 * 24 * 3600;
pub const DEFAULT_WPM: i64 = 250;

/// A book the reader may open, as the rules see it. `genres` holds the library's genres and tags.
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: String,
    pub series: String,
    pub series_books: i64,
    pub position: i64,
    pub words: i64,
    pub writers: Vec<String>,
    pub genres: Vec<String>,
    pub title: String,
    /// Its number in the series, when the library gives one: the series' order, and its gaps (#136).
    pub number: Option<f64>,
}

/// What the reader has done (`History`): `finished` and `started` books in the order Kotlin's sets keep them,
/// `touched` each started book's last reading in epoch seconds, and `taken` books Home already shows elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub finished: Vec<String>,
    pub started: Vec<String>,
    pub touched: HashMap<String, i64>,
    pub taken: Vec<String>,
    pub last_finished: Option<String>,
}

/// A themed row of the household edition: its theme and the books it offers, in the edition's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

/// One row. Themed rows all have the id `season`, so Settings turns them off together; `theme` tells them apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: &'static str,
    pub title: String,
    pub books: Vec<String>,
    pub why: String,
    pub theme: Option<String>,
    pub accent: Option<String>,
    pub lead: bool,
    /// A line under a book, by its ID: what reading on to it skips, "Book 4 isn't in your library" (#136).
    pub notes: Vec<(String, String)>,
}

impl Row {
    fn plain(id: &'static str, title: impl Into<String>, books: Vec<String>, why: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            books,
            why: why.into(),
            theme: None,
            accent: None,
            lead: false,
            notes: Vec::new(),
        }
    }
}

/// A well-mixed sort key (`HomeShelves.key`): the first eight bytes of the text's SHA-256, as a signed number.
pub fn key(text: &str) -> i64 {
    let digest = Sha256::digest(text.as_bytes());
    let mut first = [0_u8; 8];
    first.copy_from_slice(&digest[..8]);
    i64::from_be_bytes(first)
}

/// `SeriesVolumes.missing`: the whole numbers from 1 up to the highest volume owned that no owned book carries;
/// empty when the numbering can't be a run of volumes.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin's Double.toInt")]
fn missing(owned: &[Option<f64>]) -> Vec<i32> {
    let numbers: Vec<f64> = owned
        .iter()
        .flatten()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    let wholes: HashSet<i32> = numbers
        .iter()
        .filter(|n| *n % 1.0 == 0.0 && **n >= 1.0)
        .map(|n| *n as i32)
        .collect();
    let highest = numbers.iter().copied().reduce(f64::max).map_or(0, |n| n as i32);
    if highest > 1000 || highest == 0 {
        return Vec::new();
    }
    let gaps: Vec<i32> = (1..=highest).filter(|n| !wholes.contains(n)).collect();
    if gaps.len() > 100 { Vec::new() } else { gaps }
}

/// `SeriesVolumes.skipped` then `skippedText`: the whole volumes between two books the reader doesn't have.
fn skipped_text(from: Option<f64>, to: Option<f64>, missing: &[i32]) -> Option<String> {
    let (from, to) = (from?, to?);
    if to <= from {
        return None;
    }
    let mut numbers: Vec<i32> = missing
        .iter()
        .copied()
        .filter(|n| f64::from(*n) > from && f64::from(*n) < to)
        .collect();
    numbers.sort_unstable();
    let (first, last) = (*numbers.first()?, *numbers.last()?);
    let run = numbers.len() > 2 && usize::try_from(last - first).is_ok_and(|span| span == numbers.len() - 1);
    let which = if numbers.len() == 1 {
        format!("Book {first}")
    } else if run {
        format!("Books {first} to {last}")
    } else {
        let head: Vec<String> = numbers[..numbers.len() - 1].iter().map(i32::to_string).collect();
        format!("Books {} and {last}", head.join(", "))
    };
    Some(format!(
        "{which} {} in your library",
        if numbers.len() == 1 { "isn't" } else { "aren't" }
    ))
}

/// What one reader's rows are worked out from.
#[derive(Debug)]
pub struct Ask<'a> {
    pub reader: &'a str,
    pub day: Date,
    pub now: i64,
    pub wpm: i64,
    pub books: &'a [Book],
    pub history: &'a History,
    pub themes: &'a [Theme],
    /// Whether Next in your series says which volumes it skips; off when the reader hides missing volumes (#136).
    pub missing_notes: bool,
}

struct Rules<'a> {
    ask: &'a Ask<'a>,
    by_id: HashMap<&'a str, &'a Book>,
    /// Series of more than one book, in order of first appearance, each in its own order.
    by_series: Vec<(&'a str, Vec<&'a Book>)>,
    used: HashSet<String>,
    finished: HashSet<&'a str>,
    started: HashSet<&'a str>,
    taste: HashMap<String, i64>,
}

impl<'a> Rules<'a> {
    fn new(ask: &'a Ask<'a>) -> Self {
        let mut by_series: Vec<(&str, Vec<&Book>)> = Vec::new();
        for b in ask.books.iter().filter(|b| b.series_books > 1) {
            match by_series.iter_mut().find(|(s, _)| *s == b.series) {
                Some((_, list)) => list.push(b),
                None => by_series.push((&b.series, vec![b])),
            }
        }
        for (_, list) in &mut by_series {
            // `compareBy({ it.number == null }, { it.number }, { it.position })`, with `Double.compareTo`.
            list.sort_by(|a, b| {
                let numbers = match (a.number, b.number) {
                    (Some(x), Some(y)) => x.total_cmp(&y),
                    (x, y) => x.is_none().cmp(&y.is_none()),
                };
                numbers.then(a.position.cmp(&b.position))
            });
        }
        let finished: HashSet<&str> = ask.history.finished.iter().map(String::as_str).collect();
        let mut taste: HashMap<String, i64> = HashMap::new();
        for b in ask.books.iter().filter(|b| finished.contains(b.id.as_str())) {
            let mut seen: Vec<String> = Vec::new();
            for g in b.genres.iter().map(|g| g.to_lowercase()) {
                if !seen.contains(&g) {
                    *taste.entry(g.clone()).or_default() += 1;
                    seen.push(g);
                }
            }
        }
        Self {
            ask,
            by_id: ask.books.iter().map(|b| (b.id.as_str(), b)).collect(),
            by_series,
            used: ask.history.taken.iter().cloned().collect(),
            finished,
            started: ask.history.started.iter().map(String::as_str).collect(),
            taste,
        }
    }

    fn series_of(&self, series: &str) -> Option<&[&'a Book]> {
        self.by_series
            .iter()
            .find(|(s, _)| *s == series)
            .map(|(_, l)| l.as_slice())
    }

    fn untouched(&self, b: &Book) -> bool {
        !self.finished.contains(b.id.as_str()) && !self.started.contains(b.id.as_str()) && !self.used.contains(&b.id)
    }

    /// A book that opens what the reader hasn't begun: a single book, or the first of a series they haven't started.
    fn opening(&self, b: &Book) -> bool {
        let Some(series) = self.series_of(&b.series) else {
            return true;
        };
        series
            .iter()
            .all(|s| !self.finished.contains(s.id.as_str()) && !self.started.contains(s.id.as_str()))
            && series.first().is_some_and(|f| f.id == b.id)
    }

    fn take(&mut self, picks: Vec<String>) -> Option<Vec<String>> {
        let kept: Vec<String> = picks
            .into_iter()
            .filter(|p| !self.used.contains(p))
            .take(MAX_BOOKS)
            .collect();
        if kept.len() < MIN_BOOKS {
            return None;
        }
        self.used.extend(kept.iter().cloned());
        Some(kept)
    }

    /// The same reader on the same day gets the same picks in the same order.
    fn daily(&self, ids: Vec<String>) -> Vec<String> {
        let mut keyed: Vec<(String, i64)> = ids
            .into_iter()
            .map(|id| {
                let k = key(&format!("{}|{}|{id}", self.ask.reader, self.ask.day));
                (id, k)
            })
            .collect();
        keyed.sort_by_key(|(_, k)| *k);
        keyed.into_iter().map(|(id, _)| id).collect()
    }

    fn affinity(&self, b: &Book) -> i64 {
        b.genres
            .iter()
            .map(|g| self.taste.get(&g.to_lowercase()).copied().unwrap_or(0))
            .sum()
    }

    fn shelf(&mut self) -> Option<Row> {
        let h = self.ask.history;
        let mut stale: Vec<String> = h
            .started
            .iter()
            .filter(|id| {
                !self.finished.contains(id.as_str())
                    && self.by_id.contains_key(id.as_str())
                    && self.ask.now - h.touched.get(*id).copied().unwrap_or(self.ask.now) >= STALE_SECONDS
            })
            .cloned()
            .collect();
        stale.sort_by_key(|id| std::cmp::Reverse(h.touched.get(id).copied().unwrap_or(0)));
        let picked = self.take(stale)?;
        Some(Row::plain(
            "shelf",
            "Back on your shelf",
            picked,
            "Started, then left for six months or more",
        ))
    }

    fn themed(&mut self, t: &Theme) -> Option<Row> {
        let picks: Vec<&Book> = t
            .books
            .iter()
            .filter_map(|id| self.by_id.get(id.as_str()).copied())
            .filter(|b| self.untouched(b) && self.opening(b))
            .collect();
        let mut ranked: Vec<(usize, i64, &Book)> = picks
            .into_iter()
            .enumerate()
            .map(|(i, b)| (i, self.affinity(b), b))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let picked = self.take(ranked.into_iter().map(|(_, _, b)| b.id.clone()).collect())?;
        Some(Row {
            theme: Some(t.theme.clone()),
            accent: Some(t.accent.clone()),
            lead: t.lead || t.pinned,
            ..Row::plain("season", t.title.clone(), picked, t.why.clone())
        })
    }

    fn series(&mut self) -> Option<Row> {
        let mut notes: Vec<(String, String)> = Vec::new();
        let mut next: Vec<String> = Vec::new();
        for (_, s) in &self.by_series {
            let Some(last) = s.iter().rposition(|b| self.finished.contains(b.id.as_str())) else {
                continue;
            };
            let Some(book) = s[last + 1..].iter().find(|b| !self.finished.contains(b.id.as_str())) else {
                continue;
            };
            if !self.untouched(book) {
                continue;
            }
            if self.ask.missing_notes {
                let gaps = missing(&s.iter().map(|b| b.number).collect::<Vec<_>>());
                if let Some(text) = skipped_text(s[last].number, book.number, &gaps) {
                    notes.retain(|(id, _)| *id != book.id);
                    notes.push((book.id.clone(), text));
                }
            }
            next.push(book.id.clone());
        }
        let next = self.daily(next);
        let picked = self.take(next)?;
        notes.retain(|(id, _)| picked.contains(id));
        Some(Row {
            notes,
            ..Row::plain(
                "series",
                "Next in your series",
                picked,
                "What comes next in series you're reading",
            )
        })
    }

    fn authors(&mut self) -> Option<Row> {
        let books = self.ask.books;
        let favourites: HashSet<&str> = books
            .iter()
            .filter(|b| self.finished.contains(b.id.as_str()))
            .flat_map(|b| b.writers.iter().map(String::as_str))
            .collect();
        let ids: Vec<String> = books
            .iter()
            .filter(|b| {
                self.untouched(b) && self.opening(b) && b.writers.iter().any(|w| favourites.contains(w.as_str()))
            })
            .map(|b| b.id.clone())
            .collect();
        let ids = self.daily(ids);
        let picked = self.take(ids)?;
        Some(Row::plain(
            "authors",
            "Unread from authors you finish",
            picked,
            "By writers whose books you've finished",
        ))
    }

    fn because(&mut self) -> Option<Row> {
        let seed = *self.by_id.get(self.ask.history.last_finished.as_deref()?)?;
        let first = seed.genres.first()?;
        let labels: HashSet<String> = seed.genres.iter().map(|g| g.to_lowercase()).collect();
        let mut near: Vec<(i64, i64, String)> = self
            .ask
            .books
            .iter()
            .filter(|b| {
                b.series != seed.series
                    && b.writers.iter().all(|w| !seed.writers.contains(w))
                    && self.untouched(b)
                    && self.opening(b)
            })
            .map(|b| {
                let count = b.genres.iter().filter(|g| labels.contains(&g.to_lowercase())).count();
                (i64::try_from(count).unwrap_or(i64::MAX), b)
            })
            .filter(|(count, _)| *count > 0)
            .map(|(count, b)| {
                (
                    count,
                    key(&format!("{}|{}|{}", self.ask.reader, self.ask.day, b.id)),
                    b.id.clone(),
                )
            })
            .collect();
        near.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let picked = self.take(near.into_iter().map(|(_, _, id)| id).collect())?;
        Some(Row::plain(
            "because",
            format!("Because you read {}", seed.title),
            picked,
            format!("{first}, like the last book you finished"),
        ))
    }

    fn short(&mut self) -> Option<Row> {
        let speed = if (60..=2400).contains(&self.ask.wpm) {
            self.ask.wpm
        } else {
            DEFAULT_WPM
        };
        let ids: Vec<String> = self
            .ask
            .books
            .iter()
            .filter(|b| self.untouched(b) && self.opening(b) && b.words > 0 && b.words / speed < SHORT_MINUTES)
            .map(|b| b.id.clone())
            .collect();
        let ids = self.daily(ids);
        let picked = self.take(ids)?;
        Some(Row::plain(
            "short",
            "Short reads for tonight",
            picked,
            "Under two hours at your reading speed",
        ))
    }
}

/// One claim on a place among the rows.
enum Claim<'t> {
    Theme(&'t Theme),
    Shelf,
    Series,
    Authors,
    Because,
    Short,
}

/// The reader's rows (`HomeShelves.curate`), in the order Home shows them.
pub fn curate(ask: &Ask<'_>) -> Vec<Row> {
    let mut rules = Rules::new(ask);
    // In order of claim: when there are more rows than room, or two rows want one book, the earlier one wins.
    let first: Vec<&Theme> = ask.themes.iter().filter(|t| t.pinned || t.lead).collect();
    let mut claims: Vec<Claim<'_>> = first.iter().map(|t| Claim::Theme(t)).collect();
    claims.extend([Claim::Shelf, Claim::Series, Claim::Authors, Claim::Because]);
    claims.extend(ask.themes.iter().filter(|t| !first.contains(t)).map(Claim::Theme));
    claims.push(Claim::Short);
    let mut rows: Vec<(String, Row)> = Vec::new();
    for claim in claims {
        if rows.len() >= MAX_ROWS {
            break;
        }
        let (name, row) = match claim {
            Claim::Theme(t) => (format!("theme:{}", t.theme), rules.themed(t)),
            Claim::Shelf => ("shelf".to_owned(), rules.shelf()),
            Claim::Series => ("series".to_owned(), rules.series()),
            Claim::Authors => ("authors".to_owned(), rules.authors()),
            Claim::Because => ("because".to_owned(), rules.because()),
            Claim::Short => ("short".to_owned(), rules.short()),
        };
        if let Some(row) = row {
            match rows.iter_mut().find(|(n, _)| *n == name) {
                Some(slot) => slot.1 = row,
                None => rows.push((name, row)),
            }
        }
    }
    let get = |name: &str| rows.iter().find(|(n, _)| n == name).map(|(_, r)| r.clone());
    let mut out: Vec<Row> = ["series", "authors", "short", "shelf", "because"]
        .into_iter()
        .filter_map(get)
        .collect();
    out.extend(ask.themes.iter().filter_map(|t| get(&format!("theme:{}", t.theme))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ByteBuffer.wrap(sha256).long`: the digest's first eight bytes, big-endian and signed.
    #[test]
    fn keys_are_javas() {
        assert_eq!(key("r|2026-12-18|b"), -5_890_693_061_697_355_029);
        assert_eq!(
            key("d6d47c0d|2026-12-18|80b49b0c-330b-4a65-810e-cd2c66db258c"),
            7_969_500_461_431_398_967
        );
        assert_eq!(key("2026-12-18|x"), -1_209_923_863_372_188_632);
    }
}
