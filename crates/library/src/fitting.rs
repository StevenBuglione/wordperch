mod author;
mod backing;
mod book;
mod crediting;
mod numbers;
mod placing;
mod series;
#[cfg(test)]
mod tests;
mod title;

use std::cmp::Reverse;
use std::collections::BTreeSet;

pub use wordperch_library_api::fitting::{
    About, Candidate, Fit, Fitting, Joined, Known, NewBook, Numbers, Question, Refused, Renamed, Shelf, ShelfBook,
    ShelfSeries, Verdict, Why,
};

use crate::Library;
pub(crate) use author::{Agreement, INITIAL, MIDDLE_LEFT_OUT, Spelled, TURNED_AROUND, agreement, split};
pub(crate) use numbers::{numbers, numbers_among, whole};
pub(crate) use placing::{NATIVE, shared, shelf};
pub(crate) use title::series_core;

const SURE: u32 = 90;
const ASK: u32 = 60;
const AHEAD: u32 = 10;
const OFFERED: usize = 4;

impl Fitting for Library {
    #[inline]
    fn fit(new: &NewBook, shelf: &Shelf, refused: &Refused) -> Fit {
        fit(new, shelf, refused)
    }
    #[inline]
    fn numbers(shelf: &Shelf, series: &str) -> Numbers {
        numbers(shelf, series)
    }
    #[inline]
    fn credits(authors: &[String], renamed: &[Renamed]) -> Vec<String> {
        author::credits(authors, renamed)
    }
    #[inline]
    fn backs(record: &NewBook, about: About, candidate: &Candidate) -> bool {
        backing::backs(record, about, candidate)
    }
}

pub fn fit(new: &NewBook, shelf: &Shelf, refused: &Refused) -> Fit {
    let mut fit = Fit::default();
    match book::find(new, shelf, refused) {
        Verdict::Sure(found) => fit.edition = Some(found),
        Verdict::Unsure(candidates) => ask(&mut fit, About::Book, &new.title, candidates),
        Verdict::New => {}
    }
    let placed = series::find(new, shelf, refused);
    match placed.verdict {
        Verdict::Sure(series) => {
            fit.series = Some(Joined {
                series,
                number: placed.number,
            });
        }
        Verdict::Unsure(candidates) if fit.edition.is_none() => {
            ask(&mut fit, About::Series, &placed.name, candidates);
        }
        Verdict::Unsure(_) | Verdict::New => {}
    }
    credit(new, shelf, refused, &mut fit);
    fit
}

fn ask(fit: &mut Fit, about: About, subject: &str, candidates: Vec<Candidate>) {
    if fit.question.is_none() {
        fit.question = Some(Question {
            about,
            subject: subject.to_owned(),
            candidates,
        });
    }
}

fn credit(new: &NewBook, shelf: &Shelf, refused: &Refused, fit: &mut Fit) {
    for (name, verdict) in author::find(new, shelf, fit.edition.as_ref(), fit.series.as_ref(), refused) {
        match verdict {
            Verdict::Sure(found) if found.name != name => {
                fit.authors.push(Renamed {
                    from: name,
                    to: found.name,
                });
            }
            Verdict::Unsure(candidates) if fit.edition.is_none() => ask(fit, About::Author, &name, candidates),
            Verdict::Sure(_) | Verdict::Unsure(_) | Verdict::New => {}
        }
    }
}

fn others<'a>(new: &'a NewBook, shelf: &'a Shelf) -> impl Iterator<Item = &'a ShelfBook> {
    shelf.books.iter().filter(|book| book.id != new.id)
}

fn settle(mut found: Vec<Candidate>) -> Verdict {
    found.retain(|candidate| candidate.score >= ASK);
    found.sort_by(|a, b| {
        (Reverse(a.score), Reverse(a.books), &a.name, &a.id).cmp(&(Reverse(b.score), Reverse(b.books), &b.name, &b.id))
    });
    let mut seen = BTreeSet::new();
    found.retain(|candidate| seen.insert(candidate.id.clone()));
    let next = found.get(1).map_or(0, |second| second.score);
    match found.first() {
        None => Verdict::New,
        Some(best) if best.score >= SURE && best.score.saturating_sub(next) >= AHEAD => Verdict::Sure(best.clone()),
        Some(_) => {
            found.truncate(OFFERED);
            Verdict::Unsure(found)
        }
    }
}
