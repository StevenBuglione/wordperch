use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::Connection;
use wordperch_content::order::natural_order;
use wordperch_core::names::fold;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::fitting::{Shelf, ShelfBook, ShelfSeries};
use wordperch_library_api::tidy::{About, Certainty, MOST_COVERS, Place, Reason, Side, Suggestion};
use wordperch_store::Result;

use super::{Apart, are_apart, suggestion};
use crate::catalog::query::view_parsed;
use crate::fitting::{Agreement, agreement, numbers_among, series_core, shelf, split, whole};
use crate::matching::title_key;

pub(super) struct Row {
    pub(super) side: Side,
    writers: Vec<String>,
    numbered: BTreeMap<i64, BTreeSet<String>>,
    missing: Vec<i64>,
}

fn in_order(books: &mut [&ShelfBook]) {
    books.sort_by(|a, b| {
        let at = |book: &ShelfBook| book.number.unwrap_or(f64::MAX);
        at(a)
            .total_cmp(&at(b))
            .then_with(|| natural_order(&a.title, &b.title))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn row(name: &str, place: Place, mut books: Vec<&ShelfBook>, missing: Vec<i64>) -> Option<Row> {
    in_order(&mut books);
    let mut seen = BTreeSet::new();
    books.retain(|book| seen.insert(book.id.as_str()));
    if let [only] = books.as_slice()
        && title_key(&only.title) == title_key(name)
    {
        return None;
    }
    let mut numbered: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
    for book in &books {
        if let Some(number) = book.number.and_then(whole) {
            numbered.entry(number).or_default().insert(book.id.clone());
        }
    }
    let writers: BTreeSet<String> = books.iter().flat_map(|book| split(&book.authors)).collect();
    Some(Row {
        side: Side {
            place,
            name: name.to_owned(),
            books: books.len(),
            covers: books.iter().take(MOST_COVERS).map(|book| book.id.clone()).collect(),
            titles: books.iter().take(MOST_COVERS).map(|book| book.title.clone()).collect(),
        },
        writers: writers.into_iter().collect(),
        numbered,
        missing,
    })
}

pub(super) fn shown(db: &Connection, view: &View) -> Result<Vec<Row>> {
    let shelf: Shelf = shelf(db, view, false)?;
    let mut held: HashMap<&str, Vec<&ShelfBook>> = HashMap::new();
    for book in &shelf.books {
        if let Some(series) = &book.series {
            held.entry(series).or_default().push(book);
        }
    }
    let row = |series: &ShelfSeries| {
        let (connection, id) = view_parsed(view, &series.id);
        let place = Place { connection, id };
        let books = held.get(series.id.as_str())?;
        let missing = numbers_among(books.iter().copied()).missing;
        row(&series.name, place, books.clone(), missing)
    };
    Ok(shelf.series.iter().filter_map(row).collect())
}

fn without_the_author(row: &Row) -> Option<&str> {
    let (name, rest) = row.side.name.trim_end().rsplit_once('(')?;
    let told = fold(rest.strip_suffix(')')?);
    let theirs = row.writers.iter().map(|writer| fold(writer));
    let known = theirs.into_iter().any(|writer| {
        !told.is_empty()
            && told
                .split(' ')
                .all(|word| writer.split(' ').any(|theirs| theirs == word))
    });
    known.then_some(name).filter(|name| !name.trim().is_empty())
}

fn core(row: &Row) -> String {
    series_core(without_the_author(row).unwrap_or(&row.side.name))
}

fn begins(long: &str, short: &str) -> bool {
    short.contains(' ') && long.strip_prefix(short).is_some_and(|rest| rest.starts_with(' '))
}

fn fills(a: &Row, b: &Row) -> Option<i64> {
    let from = |gaps: &Row, books: &Row| {
        gaps.missing
            .iter()
            .find(|gap| books.numbered.contains_key(gap))
            .copied()
    };
    from(a, b).or_else(|| from(b, a))
}

fn collide(a: &Row, b: &Row) -> bool {
    a.numbered
        .iter()
        .any(|(number, books)| b.numbered.get(number).is_some_and(|theirs| theirs.is_disjoint(books)))
}

fn pair(a: &Row, b: &Row, same_core: bool) -> Option<Suggestion> {
    let authors = agreement(&a.writers, &b.writers);
    let collide = collide(a, b);
    let certainty = match (same_core, authors) {
        (true, Agreement::Same) if !collide => Certainty::Likely,
        (true, Agreement::Same | Agreement::Perhaps | Agreement::Unknown) => Certainty::Guess,
        (false, Agreement::Same) if !collide => Certainty::Guess,
        (false, Agreement::Same | Agreement::Perhaps | Agreement::Unknown) | (_, Agreement::Different) => return None,
    };
    let mut why = vec![Reason::Name];
    if matches!(authors, Agreement::Same | Agreement::Perhaps) {
        why.push(Reason::Author);
    }
    why.extend(fills(a, b).map(Reason::Fills));
    let sides = vec![a.side.clone(), b.side.clone()];
    let plain = |side: &Side| (!side.name.contains('('), side.books);
    Some(suggestion(About::Series, certainty, sides, plain, why))
}

pub(super) fn suggest(rows: &[Row], apart: &Apart) -> Vec<Suggestion> {
    let mut cores: Vec<(String, &Row)> = rows
        .iter()
        .map(|row| (core(row), row))
        .filter(|(core, _)| !core.is_empty())
        .collect();
    cores.sort_by(|a, b| (&a.0, &a.1.side.place).cmp(&(&b.0, &b.1.side.place)));
    let mut found = Vec::new();
    for (at, (one, a)) in cores.iter().enumerate() {
        let near = cores
            .iter()
            .skip(at + 1)
            .take_while(|(other, _)| other.starts_with(one.as_str()));
        for (other, b) in near {
            let same = one == other;
            if (same || begins(other, one)) && !are_apart(apart, &a.side.place, &b.side.place) {
                found.extend(pair(a, b, same));
            }
        }
    }
    found
}
