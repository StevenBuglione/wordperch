use wordperch_library_api::fitting::{About, Candidate, NewBook, Refused, Shelf, ShelfBook, ShelfSeries, Verdict, Why};

use super::author::{self, Agreement};
use super::book::same_number;
use super::title;
use super::{others, settle};
use crate::matching::title_key;

const SAME_NAME: u32 = 60;
const NAME_AND_MORE: u32 = 30;
const NAMED_IN_THE_TITLE: u32 = 55;
const SAME_AUTHOR: u32 = 40;
const PERHAPS_THE_AUTHOR: u32 = 25;
const NO_AUTHOR: u32 = 10;
const NUMBER_TAKEN: u32 = 15;

pub(super) struct Placed {
    pub(super) verdict: Verdict,
    pub(super) name: String,
    pub(super) number: Option<f64>,
}

pub(super) fn find(new: &NewBook, shelf: &Shelf, refused: &Refused) -> Placed {
    let authors = author::split(&new.authors);
    let candidates = shelf
        .series
        .iter()
        .filter(|series| !refused.contains(&(About::Series, series.id.clone())))
        .filter_map(|series| candidate(new, &authors, series, shelf))
        .collect();
    let verdict = settle(candidates);
    let number = new.number.or_else(|| match &verdict {
        Verdict::Sure(series) => title::number_after(&new.title, &series.name),
        Verdict::Unsure(_) | Verdict::New => None,
    });
    Placed {
        name: new.series.clone().unwrap_or_else(|| new.title.clone()),
        verdict,
        number,
    }
}

fn by_name(new: &NewBook, series: &ShelfSeries) -> Option<(u32, Option<f64>)> {
    let Some(name) = &new.series else {
        let number = title::number_after(&new.title, &series.name)?;
        return Some((NAMED_IN_THE_TITLE, Some(number)));
    };
    let (ours, theirs) = (title::series_core(name), title::series_core(&series.name));
    if ours.is_empty() || theirs.is_empty() {
        return (title_key(name) == title_key(&series.name)).then_some((SAME_NAME, new.number));
    }
    if ours == theirs {
        return Some((SAME_NAME, new.number));
    }
    let begins = |long: &str, short: &str| {
        short.contains(' ') && long.strip_prefix(short).is_some_and(|rest| rest.starts_with(' '))
    };
    (begins(&ours, &theirs) || begins(&theirs, &ours)).then_some((NAME_AND_MORE, new.number))
}

fn candidate(new: &NewBook, authors: &[String], series: &ShelfSeries, shelf: &Shelf) -> Option<Candidate> {
    let (name, number) = by_name(new, series)?;
    let books = others(new, shelf)
        .filter(|book| book.series.as_ref() == Some(&series.id))
        .collect::<Vec<_>>();
    let first = books.iter().min_by(|a, b| in_order(a).total_cmp(&in_order(b)))?;
    let theirs = writers(&books);
    let agreement = author::agreement(authors, &theirs);
    let author = match agreement {
        Agreement::Same => SAME_AUTHOR,
        Agreement::Perhaps => PERHAPS_THE_AUTHOR,
        Agreement::Unknown => NO_AUTHOR,
        Agreement::Different => 0,
    };
    let taken = number.is_some_and(|number| {
        books.iter().any(|book| {
            book.number.is_some_and(|known| same_number(known, number))
                && title::alike(&new.title, &book.title).is_none()
        })
    });
    let mut why = vec![Why::Name];
    if matches!(agreement, Agreement::Same | Agreement::Perhaps) {
        why.push(Why::Author);
    }
    if number.is_some() && !taken {
        why.push(Why::Number);
    }
    let penalty = if taken { NUMBER_TAKEN } else { 0 };
    Some(Candidate {
        id: series.id.clone(),
        name: series.name.clone(),
        authors: theirs,
        books: books.len(),
        number,
        score: (name + author).saturating_sub(penalty),
        why,
        cover: Some(first.id.clone()),
        library: series.library.clone(),
    })
}

fn in_order(book: &ShelfBook) -> f64 {
    book.number.unwrap_or(f64::MAX)
}

fn writers(books: &[&ShelfBook]) -> Vec<String> {
    let names = books
        .iter()
        .flat_map(|book| book.authors.iter().cloned())
        .collect::<Vec<_>>();
    author::split(&names)
}
