use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde_json::json;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_contract::types as t;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{Added, Adding as _, Audience, Places, Source, State};
use wordperch_library_api::catalog::query::{Scope, View};
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::fitting::{
    About, Candidate, Copy, Fit, Fitting as _, Known, Lifted, NewBook, Placement, Placing as _, Shelf,
};
use wordperch_store::{Error, Result, now};

use super::super::access;
use super::super::account::{Call, Stop, ok, personal};
use super::super::served::unavailable;
use super::super::{Api, catalog};
use super::details::own;
use super::shown::{self, at};
use super::{asking, checking, looking};
use crate::Services;

const LOOK_AGAIN: Duration = Duration::from_secs(30);
pub(super) const AT_ONCE: usize = 100;

#[derive(Debug, Default)]
pub(super) struct Unreachable(Mutex<HashMap<String, Instant>>);

impl Unreachable {
    fn lately(&self, person: &str) -> bool {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(person).is_some_and(|at| at.elapsed() < LOOK_AGAIN)
    }

    fn note(&self, person: &str, unreachable: bool) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.retain(|_, at| at.elapsed() < LOOK_AGAIN);
        if unreachable {
            known.insert(person.to_owned(), Instant::now());
        }
    }
}

pub(super) async fn view<S: Services>(api: &Arc<Api<S>>, parts: &Parts, person: &str) -> Option<View> {
    if api.adding.unreachable.lately(person) {
        return None;
    }
    let view = checking::view(api, asking(api, parts).await).await;
    api.adding.unreachable.note(person, view.is_none());
    view
}

pub(super) struct Listed {
    pub(super) copy: String,
    pub(super) book: String,
    main_library: String,
    private: bool,
    now: i64,
}

impl Listed {
    pub(super) fn copy(&self) -> Copy<'_> {
        Copy {
            id: &self.copy,
            main_library: &self.main_library,
            private: self.private,
            now: self.now,
        }
    }
}

pub(super) fn listed<S: Services>(
    db: &Connection,
    entry: &str,
    audience: Audience,
    now: i64,
) -> Result<Option<Listed>> {
    let Some((copy, book)) = S::LibraryCopies::listed(db, NATIVE, entry)? else {
        return Ok(None);
    };
    Ok(Some(Listed {
        copy,
        book,
        main_library: S::AccountsReader::active_connection(db)?.unwrap_or_default(),
        private: audience == Audience::Private,
        now,
    }))
}

pub(super) fn waits<S: Services>(db: &Connection, item: &Added) -> Result<bool> {
    let (State::Added, Some(entry)) = (item.state, &item.entry) else {
        return Ok(false);
    };
    let Some((copy, _)) = S::LibraryCopies::listed(db, NATIVE, entry)? else {
        return Ok(true);
    };
    Ok(S::LibraryPlacing::placed(db, &copy)?.is_none_or(|placed| placed.waiting && !placed.undone))
}

pub(super) struct Said {
    pub(super) book: NewBook,
    authors_by_hand: bool,
}

pub(super) fn said<S: Services>(db: &Connection, entry: &str, id: &str) -> Result<Option<Said>> {
    let Some(read) = S::Adding::unfitted(db, entry)? else {
        return Ok(None);
    };
    let authors_by_hand = S::Adding::details(db, entry)?
        .fields
        .iter()
        .any(|found| found.field == "authors" && matches!(found.source, Source::Person(_)));
    let identifiers = read
        .identifiers
        .into_iter()
        .map(|id| Known {
            kind: id.kind,
            value: id.value,
        })
        .collect();
    Ok(Some(Said {
        book: NewBook {
            id: id.to_owned(),
            title: read.title,
            authors: read.authors,
            identifiers,
            series: read.series,
            number: read.number,
            language: read.language,
        },
        authors_by_hand,
    }))
}

fn write_authors<S: Services>(
    db: &Connection,
    entry: &str,
    authors: &[String],
    placement: &Placement,
    now: i64,
) -> Result<bool> {
    let written = S::LibraryFitting::credits(authors, &placement.authors);
    let fields = if placement.authors.is_empty() || written == authors {
        Vec::new()
    } else {
        vec![("authors", json!(written))]
    };
    S::Adding::fitted(db, entry, &fields, now)
}

struct Around<'a> {
    view: &'a View,
    shelf: &'a Shelf,
    looks_up: bool,
}

fn fit_one<S: Services>(db: &Connection, item: &Added, around: &Around<'_>, now: i64) -> Result<bool> {
    let &Around { view, shelf, looks_up } = around;
    let Some(entry) = &item.entry else { return Ok(false) };
    let Some(listed) = listed::<S>(db, entry, item.audience, now)? else {
        return Ok(false);
    };
    let known = S::LibraryPlacing::placed(db, &listed.copy)?;
    let ask = known.as_ref().is_none_or(|known| known.waiting) && !looking::holds::<S>(db, entry, looks_up)?;
    if known.is_some_and(|known| known.undone) {
        return Ok(false);
    }
    let Some(said) = said::<S>(db, entry, &listed.book)? else {
        return Ok(false);
    };
    let refused = S::LibraryPlacing::refused(db, &listed.copy)?;
    let mut fit = S::LibraryFitting::fit(&said.book, shelf, &refused);
    if said.authors_by_hand {
        leave_authors(&mut fit);
    }
    let placement = S::LibraryPlacing::place(db, listed.copy(), &fit, ask)?;
    let authors = &said.book.authors;
    credit::<S>(db, view, &listed, authors, &placement)?;
    write_authors::<S>(db, entry, authors, &placement, now)
}

fn credit<S: Services>(
    db: &Connection,
    view: &View,
    listed: &Listed,
    authors: &[String],
    placement: &Placement,
) -> Result<()> {
    let writers: Vec<(String, String)> = S::LibraryFitting::credits(authors, &placement.authors)
        .into_iter()
        .map(|name| (S::Adding::writer(&name), name))
        .collect();
    S::LibraryPlacing::credit(db, view, listed.copy(), &writers)
}

fn leave_authors(fit: &mut Fit) {
    fit.authors.clear();
    if fit
        .question
        .as_ref()
        .is_some_and(|question| question.about == About::Author)
    {
        fit.question = None;
    }
}

fn fit<S: Services>(db: &Connection, view: &View, items: &[Added], looks_up: bool, now: i64) -> Result<bool> {
    let mut renamed = false;
    for audience in [Audience::Everyone, Audience::Private] {
        let mut wanted = items.iter().filter(|item| item.audience == audience).peekable();
        if wanted.peek().is_none() {
            continue;
        }
        let shelf = S::LibraryPlacing::shelf(db, view, audience == Audience::Private)?;
        let around = Around {
            view,
            shelf: &shelf,
            looks_up,
        };
        for item in wanted {
            renamed |= fit_one::<S>(db, item, &around, now)?;
        }
    }
    Ok(renamed)
}

pub(super) async fn fit_in<S: Services>(
    api: &Arc<Api<S>>,
    person: &str,
    view: View,
    items: Vec<Added>,
) -> std::result::Result<(), Stop> {
    let looks_up = api.adding.looking.on();
    let renamed = api
        .db(move |store| store.write(|tx| fit::<S>(tx, &view, &items, looks_up, now())))
        .await?;
    api.home.catalog_changed();
    api.adding.looking.advice.nudge();
    if renamed {
        api.added_changed();
        catalog::native::list(api, person).await?;
    }
    Ok(())
}

fn unplaced<S: Services>(db: &Connection, item: &Added) -> Result<bool> {
    let (State::Added, Some(entry)) = (item.state, &item.entry) else {
        return Ok(false);
    };
    let Some((copy, _)) = S::LibraryCopies::listed(db, NATIVE, entry)? else {
        return Ok(false);
    };
    let Some(placed) = S::LibraryPlacing::placed(db, &copy)? else {
        return Ok(true);
    };
    Ok(!placed.undone && placed.placement.is_none_or(|placement| placement.edition.is_none()))
}

fn to_fit_again<S: Services>(db: &Connection, places: &Places, person: &str) -> Result<(Vec<Added>, Vec<String>)> {
    let mut items = Vec::new();
    for item in S::Adding::items(db, at(places, person, now()))? {
        if items.len() < AT_ONCE && unplaced::<S>(db, &item)? {
            items.push(item);
        }
    }
    let sections = catalog::native::sections::<S>(db, person)?;
    Ok((items, sections.into_iter().map(|section| section.id).collect()))
}

pub(in crate::api) async fn again<S: Services>(api: &Arc<Api<S>>, person: &str, mut view: View) {
    let (places, reader) = (api.places(), person.to_owned());
    let found = api
        .db(move |store| store.read(|db| to_fit_again::<S>(db, &places, &reader)))
        .await;
    let Ok((items, sections)) = found else { return };
    if items.is_empty() {
        return;
    }
    view.sources.push(Scope {
        connection: NATIVE.to_owned(),
        sections,
        age: view.sources.first().and_then(|scope| scope.age),
        listed: None,
    });
    if fit_in(api, person, view, items).await.is_err() {
        tracing::warn!("Added books could not be fitted in again");
    }
}

pub(super) fn lift<S: Services>(db: &Connection, entry: &str, audience: Audience, why: Lifted, now: i64) -> Result<()> {
    let Some(listed) = listed::<S>(db, entry, audience, now)? else {
        return Ok(());
    };
    S::LibraryPlacing::lift(db, listed.copy(), why)?;
    let placement = S::LibraryPlacing::placed(db, &listed.copy)?
        .and_then(|placed| placed.placement)
        .unwrap_or_default();
    let Some(said) = said::<S>(db, entry, &listed.book)? else {
        return Ok(());
    };
    write_authors::<S>(db, entry, &said.book.authors, &placement, now)?;
    Ok(())
}

pub(super) fn leave<S: Services>(db: &Connection, entry: &str, now: i64) -> Result<()> {
    if let Some((copy, _)) = S::LibraryCopies::listed(db, NATIVE, entry)? {
        S::LibraryPlacing::leave(db, &copy)?;
        S::Adding::fitted(db, entry, &[], now)?;
    }
    Ok(())
}

pub(super) fn settled<S: Services>(
    db: &Connection,
    entry: &str,
    listed: &Listed,
    question: &str,
    chosen: &Candidate,
    now: i64,
) -> Result<bool> {
    let placement = S::LibraryPlacing::answer(db, listed.copy(), question, Some(chosen))?;
    let said = said::<S>(db, entry, &listed.book)?.ok_or(Error::Failure("added_book_not_found"))?;
    S::LibraryPlacing::wait(db, &listed.copy)?;
    write_authors::<S>(db, entry, &said.book.authors, &placement, now)
}

pub(super) fn decides(field: &str) -> bool {
    matches!(field, "title" | "authors" | "series" | "number")
}

pub(super) fn edited(field: &str) -> Lifted {
    Lifted::Edited(match field {
        "authors" => Some(About::Author),
        "series" | "number" => Some(About::Series),
        _ => None,
    })
}

pub(super) async fn answer<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> std::result::Result<Response, Stop> {
    let input: t::AddedBookAnswer = call.json(4096, "invalid_answer").await?;
    if input.candidate.is_some() && input.chosen.is_some() {
        return Err(Stop::Fail(Error::Failure("invalid_answer")));
    }
    if input.chosen.is_none() && looking::answered(api, &call.parts, &id, &input).await? {
        return Ok(ok(&shown::one(api, &call.parts, id).await?));
    }
    let view = checking::view(api, asking(api, &call.parts).await).await;
    if view.is_none() && input.chosen.is_some() {
        return Err(unavailable());
    }
    let who = access::of(&call.parts)?.clone();
    let (places, item) = (api.places(), id.clone());
    let (reader, audience) = personal(api, &call.parts, false, true, move |db, grant, now| {
        let own = own::<S>(db, at(&places, &grant.id, now), &who, &item)?;
        if !own.editable {
            return Err(Error::Failure("permission_denied"));
        }
        let listed = listed::<S>(db, &own.entry, own.audience, now)?.ok_or(Error::Failure("question_changed"))?;
        let known = S::LibraryPlacing::placed(db, &listed.copy)?.unwrap_or_default();
        let (_, question) = known
            .question
            .filter(|(asked, _)| *asked == input.question)
            .ok_or(Error::Failure("question_changed"))?;
        let chosen = match (&input.candidate, &input.chosen, &view) {
            (Some(candidate), _, _) => question.candidates.into_iter().find(|known| known.id == *candidate),
            (None, Some(chosen), Some(view)) => {
                S::LibraryPlacing::chosen(db, view, listed.copy(), question.about, chosen)?
            }
            (None, _, _) => None,
        };
        if chosen.is_none() && (input.candidate.is_some() || input.chosen.is_some()) {
            return Err(Error::Failure("invalid_answer"));
        }
        let placement = S::LibraryPlacing::answer(db, listed.copy(), &input.question, chosen.as_ref())?;
        let said = said::<S>(db, &own.entry, &listed.book)?.ok_or(Error::Failure("added_book_not_found"))?;
        if let Some(view) = &view {
            credit::<S>(db, view, &listed, &said.book.authors, &placement)?;
        }
        write_authors::<S>(db, &own.entry, &said.book.authors, &placement, now)?;
        Ok((grant.id.clone(), own.audience))
    })
    .await?;
    api.added_changed();
    api.tell_the_others(&reader, audience);
    Ok(ok(&shown::one(api, &call.parts, id).await?))
}

pub(super) async fn undo<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
) -> std::result::Result<Response, Stop> {
    let who = access::of(parts)?.clone();
    let (places, item) = (api.places(), id.clone());
    let (reader, audience) = personal(api, parts, false, true, move |db, grant, now| {
        let own = own::<S>(db, at(&places, &grant.id, now), &who, &item)?;
        if !own.editable {
            return Err(Error::Failure("permission_denied"));
        }
        let listed = listed::<S>(db, &own.entry, own.audience, now)?.ok_or(Error::Failure("nothing_to_undo"))?;
        S::LibraryPlacing::undo(db, listed.copy())?;
        S::Adding::fitted(db, &own.entry, &[], now)?;
        Ok((grant.id.clone(), own.audience))
    })
    .await?;
    api.added_changed();
    api.tell_the_others(&reader, audience);
    Ok(ok(&shown::one(api, parts, id).await?))
}
