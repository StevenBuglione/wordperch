use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::adding::Audience;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::fitting::{About, Candidate, Numbers, Placed, Placement, Placing as _, Question, Why};
use wordperch_store::Result;

use super::count;
use super::fitting::{Listed, listed};
use crate::Services;

pub(super) type Names = [(String, String)];

#[derive(Default)]
pub(super) struct Landed {
    pub(super) fitted: Option<t::AddedBookFitted>,
    pub(super) question: Option<t::AddedBookQuestion>,
    pub(super) series: Option<t::AddedBookSeries>,
    pub(super) lookup: Option<t::AddedBookLookup>,
    pub(super) record: Option<t::AddedBookQuestion>,
    pub(super) closed: Option<t::AddedBookNotLookedUp>,
}

pub(super) struct Asked<'a> {
    pub(super) entry: &'a str,
    pub(super) audience: Audience,
    pub(super) editable: bool,
}

pub(super) fn landed<S: Services>(
    db: &Connection,
    asked: &Asked<'_>,
    view: Option<&View>,
    names: &Names,
) -> Result<Landed> {
    let Some(listed) = listed::<S>(db, asked.entry, asked.audience, 0)? else {
        return Ok(Landed::default());
    };
    let Placed {
        placement, question, ..
    } = S::LibraryPlacing::placed(db, &listed.copy)?.unwrap_or_default();
    let numbers = match (&placement, view) {
        (Some(placement), Some(view)) => numbers::<S>(db, view, &listed, placement)?,
        _ => Numbers::default(),
    };
    Ok(Landed {
        series: placement.as_ref().and_then(series),
        fitted: placement.map(|placement| fitted(placement, numbers, asked.editable, names)),
        question: question
            .filter(|_| asked.editable)
            .map(|(id, question)| wire_question(id, question, names)),
        ..Landed::default()
    })
}

fn numbers<S: Services>(db: &Connection, view: &View, listed: &Listed, placement: &Placement) -> Result<Numbers> {
    match &placement.series {
        Some(joined) => S::LibraryPlacing::held(db, view, listed.copy().main_library, &joined.series.id),
        None => Ok(Numbers::default()),
    }
}

fn series(placement: &Placement) -> Option<t::AddedBookSeries> {
    placement.series.as_ref().map(|joined| t::AddedBookSeries {
        id: Some(joined.series.id.clone()),
        name: joined.series.name.clone(),
        number: joined.number,
    })
}

fn library(id: Option<String>, names: &Names) -> Option<String> {
    let id = id?;
    names
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, name)| name.clone())
}

const fn change(kind: t::AddedBookChangeKind) -> t::AddedBookChange {
    t::AddedBookChange {
        kind,
        from: None,
        to: None,
        series: None,
        number: None,
        of: None,
        library: None,
    }
}

fn fitted(placement: Placement, numbers: Numbers, undo: bool, names: &Names) -> t::AddedBookFitted {
    let authors = placement.authors.into_iter().map(|renamed| t::AddedBookChange {
        from: Some(renamed.from),
        to: Some(renamed.to),
        ..change(t::AddedBookChangeKind::Author)
    });
    let series = placement.series.map(|joined| t::AddedBookChange {
        series: Some(t::AddedBookPlace {
            id: joined.series.id,
            name: joined.series.name,
        }),
        number: joined.number,
        library: library(joined.series.library, names),
        ..change(t::AddedBookChangeKind::Series)
    });
    let edition = placement.edition.map(|edition| t::AddedBookChange {
        of: Some(t::AddedBookOf {
            id: edition.id,
            title: edition.name,
        }),
        library: library(edition.library, names),
        ..change(t::AddedBookChangeKind::Edition)
    });
    t::AddedBookFitted {
        changes: authors.chain(series).chain(edition).collect(),
        missing: numbers.missing,
        double: numbers.double,
        undo,
    }
}

fn wire_question(id: String, question: Question, names: &Names) -> t::AddedBookQuestion {
    let about = question.about;
    t::AddedBookQuestion {
        id,
        about: match about {
            About::Book => t::AddedBookAbout::Book,
            About::Series => t::AddedBookAbout::Series,
            About::Author => t::AddedBookAbout::Author,
        },
        subject: question.subject,
        candidates: question
            .candidates
            .into_iter()
            .map(|candidate| wire_candidate(candidate, about, names))
            .collect(),
    }
}

fn wire_candidate(candidate: Candidate, about: About, names: &Names) -> t::AddedBookCandidate {
    t::AddedBookCandidate {
        id: candidate.id,
        name: candidate.name,
        authors: candidate.authors,
        books: (about != About::Book).then(|| count(candidate.books)),
        number: candidate.number,
        cover: candidate.cover,
        library: library(candidate.library, names),
        source: None,
        published: None,
        why: candidate
            .why
            .into_iter()
            .map(|why| match why {
                Why::Identifier => t::AddedBookWhy::Identifier,
                Why::Name => t::AddedBookWhy::Name,
                Why::Author => t::AddedBookWhy::Author,
                Why::Number => t::AddedBookWhy::Number,
            })
            .collect(),
    }
}
