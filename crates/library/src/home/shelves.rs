mod service;

use std::collections::{HashMap, HashSet};

use sha2::{Digest as _, Sha256};
use wordperch_core::language::Language;
use wordperch_core::numeric::Saturate;

use crate::catalog::spot::{Spot, in_a_series};

pub use wordperch_library_api::home::shelves::{Ask, Book, DEFAULT_WPM, History, Row, Theme};

pub const MIN_BOOKS: usize = 3;
pub const MAX_BOOKS: usize = 12;
pub const MAX_ROWS: usize = 5;
const SHORT_MINUTES: i64 = 120;
const STALE_SECONDS: i64 = 183 * 24 * 3600;
pub fn key(text: &str) -> i64 {
    let digest = Sha256::digest(text.as_bytes());
    i64::from_be_bytes(digest.first_chunk::<8>().copied().unwrap_or_default())
}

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
        .map(|n| n.saturate())
        .collect();
    let highest = numbers.iter().copied().reduce(f64::max).map_or(0, Saturate::saturate);
    if highest > 1000 || highest == 0 {
        return Vec::new();
    }
    let gaps: Vec<i32> = (1..=highest).filter(|n| !wholes.contains(n)).collect();
    if gaps.len() > 100 { Vec::new() } else { gaps }
}

fn skipped_text(from: Option<f64>, to: Option<f64>, missing: &[i32], language: Language) -> Option<String> {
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
    if numbers.len() == 1 {
        return Some(language.pick(
            format!("Book {first} isn't in your library"),
            format!("El libro {first} no está en tu biblioteca"),
        ));
    }
    if numbers.len() > 2 && usize::try_from(last - first).is_ok_and(|span| span == numbers.len() - 1) {
        return Some(language.pick(
            format!("Books {first} to {last} aren't in your library"),
            format!("Los libros {first} a {last} no están en tu biblioteca"),
        ));
    }
    let (_, before) = numbers.split_last()?;
    let head: Vec<String> = before.iter().map(i32::to_string).collect();
    let head = head.join(", ");
    Some(language.pick(
        format!("Books {head} and {last} aren't in your library"),
        format!("Los libros {head} y {last} no están en tu biblioteca"),
    ))
}

fn gaps_in(series: &[&Book]) -> Vec<i32> {
    missing(&series.iter().map(|b| b.number).collect::<Vec<_>>())
}

fn count_genres(taste: &mut HashMap<String, i64>, genres: &[String]) {
    let mut seen: Vec<String> = Vec::new();
    for g in genres.iter().map(|g| g.to_lowercase()) {
        if !seen.contains(&g) {
            *taste.entry(g.clone()).or_default() += 1;
            seen.push(g);
        }
    }
}

struct Rules<'a> {
    ask: &'a Ask<'a>,
    by_id: HashMap<&'a str, &'a Book>,
    by_series: Vec<Vec<&'a Book>>,
    place: HashMap<&'a str, usize>,
    used: HashSet<String>,
    finished: HashSet<&'a str>,
    started: HashSet<&'a str>,
    taste: HashMap<String, i64>,
}

impl<'a> Rules<'a> {
    fn new(ask: &'a Ask<'a>) -> Self {
        let mut by_series: Vec<Vec<&Book>> = Vec::new();
        let mut place: HashMap<&str, usize> = HashMap::new();
        for b in ask.books.iter().filter(|b| b.series_books > 1) {
            let at = *place.entry(&b.series).or_insert_with(|| {
                by_series.push(Vec::new());
                by_series.len() - 1
            });
            if let Some(list) = by_series.get_mut(at) {
                list.push(b);
            }
        }
        for list in &mut by_series {
            in_a_series(list, |book| Spot {
                from: [if book.gathered { &book.id } else { "" }, ""],
                number: book.number,
                title: &book.title,
                position: book.position,
                book: &book.id,
            });
        }
        let finished: HashSet<&str> = ask.history.finished.iter().map(String::as_str).collect();
        let mut taste: HashMap<String, i64> = HashMap::new();
        for b in ask.books.iter().filter(|b| finished.contains(b.id.as_str())) {
            count_genres(&mut taste, &b.genres);
        }
        Self {
            ask,
            by_id: ask.books.iter().map(|b| (b.id.as_str(), b)).collect(),
            by_series,
            place,
            used: ask.history.taken.iter().cloned().collect(),
            finished,
            started: ask.history.started.iter().map(String::as_str).collect(),
            taste,
        }
    }

    fn series_of(&self, series: &str) -> Option<&[&'a Book]> {
        self.by_series.get(*self.place.get(series)?).map(Vec::as_slice)
    }

    fn untouched(&self, b: &Book) -> bool {
        !self.finished.contains(b.id.as_str()) && !self.started.contains(b.id.as_str()) && !self.used.contains(&b.id)
    }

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
            self.ask.language.pick("Back on your shelf", "De vuelta en tu estante"),
            picked,
            self.ask.language.pick(
                "Started, then left for six months or more",
                "Empezados y sin tocar desde hace seis meses o más",
            ),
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
        for s in &self.by_series {
            let Some(last) = s.iter().rposition(|b| self.finished.contains(b.id.as_str())) else {
                continue;
            };
            let after = s.get(last + 1..).unwrap_or_default();
            let Some(book) = after.iter().find(|b| !self.finished.contains(b.id.as_str())) else {
                continue;
            };
            if !self.untouched(book) {
                continue;
            }
            if self.ask.missing_notes
                && let Some(text) = skipped_text(
                    s.get(last).and_then(|b| b.number),
                    book.number,
                    &gaps_in(s),
                    self.ask.language,
                )
            {
                notes.retain(|(id, _)| *id != book.id);
                notes.push((book.id.clone(), text));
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
                self.ask
                    .language
                    .pick("Next in your series", "Lo siguiente en tus series"),
                picked,
                self.ask.language.pick(
                    "What comes next in series you're reading",
                    "Lo que sigue en las series que estás leyendo",
                ),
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
            self.ask
                .language
                .pick("Unread from authors you finish", "Sin leer de autores que terminas"),
            picked,
            self.ask.language.pick(
                "By writers whose books you've finished",
                "De autores cuyos libros has terminado",
            ),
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
            self.ask.language.pick(
                format!("Because you read {}", seed.title),
                format!("Porque leíste {}", seed.title),
            ),
            picked,
            self.ask.language.pick(
                format!("{first}, like the last book you finished"),
                format!("{first}, como el último libro que terminaste"),
            ),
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
            self.ask
                .language
                .pick("Short reads for tonight", "Lecturas cortas para esta noche"),
            picked,
            self.ask.language.pick(
                "Under two hours at your reading speed",
                "Menos de dos horas a tu ritmo de lectura",
            ),
        ))
    }
}

enum Claim<'t> {
    Theme(&'t Theme),
    Shelf,
    Series,
    Authors,
    Because,
    Short,
}

pub fn curate(ask: &Ask<'_>) -> Vec<Row> {
    let mut rules = Rules::new(ask);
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
