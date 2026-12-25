use std::collections::BTreeSet;

use wordperch_library_api::fitting::{About, Candidate, Known, NewBook, Refused, Shelf, ShelfBook, Verdict, Why};

use super::author::{self, Agreement};
use super::title::{self, Alike};
use super::{others, settle};

const SAME_IDENTIFIER: u32 = 100;
const DOUBTFUL_IDENTIFIER: u32 = 65;
const SAME_TITLE: u32 = 50;
const TITLE_WITHOUT_SUBTITLE: u32 = 40;
const SAME_AUTHOR: u32 = 40;
const PERHAPS_THE_AUTHOR: u32 = 25;
const NO_AUTHOR: u32 = 10;
const SAME_NUMBER: u32 = 10;
const OTHER_LANGUAGE: u32 = 30;

pub(super) fn find(new: &NewBook, shelf: &Shelf, refused: &Refused) -> Verdict {
    let authors = author::split(&new.authors);
    settle(
        others(new, shelf)
            .filter(|book| !refused.contains(&(About::Book, book.id.clone())))
            .filter_map(|book| candidate(new, &authors, book, shelf))
            .collect(),
    )
}

pub(super) fn same_number(a: f64, b: f64) -> bool {
    a.total_cmp(&b).is_eq()
}

fn languages_differ(a: Option<&str>, b: Option<&str>) -> bool {
    let main = |language: &str| language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    matches!((a, b), (Some(a), Some(b)) if main(a) != main(b))
}

fn shares(a: &[Known], b: &[Known]) -> bool {
    let known = a.iter().collect::<BTreeSet<_>>();
    b.iter().any(|identifier| known.contains(identifier))
}

fn same_series(new: &NewBook, book: &ShelfBook, shelf: &Shelf) -> bool {
    let named = book
        .series
        .as_ref()
        .and_then(|id| shelf.series.iter().find(|series| series.id == *id));
    matches!((&new.series, named), (Some(new), Some(known))
        if title::series_core(new) == title::series_core(&known.name))
}

fn candidate(new: &NewBook, authors: &[String], book: &ShelfBook, shelf: &Shelf) -> Option<Candidate> {
    let one_series = same_series(new, book, shelf);
    let same_place = one_series && matches!((new.number, book.number), (Some(a), Some(b)) if same_number(a, b));
    if one_series && !same_place && new.number.is_some() && book.number.is_some() {
        return None;
    }
    let their_authors = author::split(&book.authors);
    let authors = author::agreement(authors, &their_authors);
    let says_nothing = title::says_nothing(&new.title) || title::says_nothing(&book.title);
    let alike = title::alike(&new.title, &book.title).filter(|_| same_place || !says_nothing);
    let mut why = Vec::new();
    let score = if shares(&new.identifiers, &book.identifiers) {
        why.push(Why::Identifier);
        if alike.is_some() || authors == Agreement::Same {
            SAME_IDENTIFIER
        } else {
            DOUBTFUL_IDENTIFIER
        }
    } else {
        by_name(alike?, authors)?
    };
    if alike.is_some() {
        why.push(Why::Name);
    }
    if matches!(authors, Agreement::Same | Agreement::Perhaps) {
        why.push(Why::Author);
    }
    let mut score = score;
    if same_place {
        why.push(Why::Number);
        score += SAME_NUMBER;
    }
    if languages_differ(new.language.as_deref(), book.language.as_deref()) {
        score = score.saturating_sub(OTHER_LANGUAGE);
    }
    Some(Candidate {
        id: book.id.clone(),
        name: book.title.clone(),
        authors: book.authors.clone(),
        books: 1,
        number: book.number,
        score: score.min(SAME_IDENTIFIER),
        why,
        cover: Some(book.id.clone()),
        library: book.library.clone(),
    })
}

fn by_name(alike: Alike, authors: Agreement) -> Option<u32> {
    let title = match alike {
        Alike::Same => SAME_TITLE,
        Alike::WithoutSubtitle => TITLE_WITHOUT_SUBTITLE,
    };
    let author = match authors {
        Agreement::Same => SAME_AUTHOR,
        Agreement::Perhaps => PERHAPS_THE_AUTHOR,
        Agreement::Unknown => NO_AUTHOR,
        Agreement::Different => return None,
    };
    Some(title + author)
}
