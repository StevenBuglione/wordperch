use std::sync::Arc;

use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{Added, Adding as _, At, Audience, Places, Reason, State, There};
use wordperch_library_api::catalog::query::{Book, QueryCalls as _, View};
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::members::Members as _;
use wordperch_library_api::own_covers::{OwnCovers as _, Seen};
use wordperch_permissions_api::Permission;

use super::super::access::{self, Admitted};
use super::super::account::{Stop, personal};
use super::super::{Api, catalog};
use super::placed::{self, Asked, Landed};
use super::{count, fitting, looking, may_share, place, wire_audience};
use crate::Services;

pub(super) struct Shown {
    pub(super) may_share: bool,
    pub(super) items: Vec<t::AddedBook>,
}

struct Found {
    shown: Shown,
    reader: String,
    unlisted: bool,
    placed: bool,
    waiting: Vec<Added>,
    open: Vec<(usize, String)>,
}

pub(super) async fn all<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Shown, Stop> {
    settled(api, parts, None).await
}

pub(super) async fn one<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<t::AddedBook, Stop> {
    settled(api, parts, Some(id))
        .await?
        .items
        .pop()
        .ok_or(Stop::Fail(wordperch_store::Error::Failure("added_book_not_found")))
}

async fn settled<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: Option<String>) -> Result<Shown, Stop> {
    let mut found = look(api, parts, id.clone(), None).await?;
    if found.unlisted || !found.waiting.is_empty() {
        catalog::native::list(api, &found.reader).await?;
        found = look(api, parts, id.clone(), None).await?;
    }
    if found.waiting.is_empty() && !found.placed {
        return Ok(offered(api, found).await);
    }
    let Some(view) = fitting::view(api, parts, &found.reader).await else {
        return Ok(offered(api, found).await);
    };
    if !found.waiting.is_empty() {
        fitting::fit_in(api, &found.reader, view.clone(), found.waiting).await?;
    }
    found = look(api, parts, id, Some(view)).await?;
    Ok(offered(api, found).await)
}

async fn offered<S: Services>(api: &Arc<Api<S>>, found: Found) -> Shown {
    let Found {
        mut shown,
        reader,
        open,
        ..
    } = found;
    let entries = open.iter().map(|(_, entry)| entry.clone()).collect();
    let offers = looking::advice::offers(api, &reader, entries)
        .await
        .unwrap_or_else(|error| {
            tracing::info!(%error, "Whether the reader's AI could help with an added book is not known");
            Vec::new()
        });
    for (at, entry) in open {
        if let Some(item) = shown.items.get_mut(at).filter(|_| offers.contains(&entry)) {
            item.offer_ai = Some(true);
        }
    }
    shown
}

async fn look<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: Option<String>,
    view: Option<View>,
) -> Result<Found, Stop> {
    let who = access::of(parts)?.clone();
    let (places, looks_up) = (api.places(), api.adding.looking.on());
    personal(api, parts, false, false, move |db, grant, now| {
        let at = At {
            places: &places,
            reader: &grant.id,
            now,
        };
        found::<S>(db, (at, looks_up), &who, id.as_deref(), view.as_ref())
    })
    .await
}

fn found<S: Services>(
    db: &Connection,
    (at, looks_up): (At<'_>, bool),
    who: &Admitted,
    id: Option<&str>,
    view: Option<&View>,
) -> wordperch_store::Result<Found> {
    let may_share = may_share::<S>(db, who)?;
    let added = match id {
        Some(id) => vec![S::Adding::item(db, at, id)?],
        None => S::Adding::items(db, at)?,
    };
    let names = S::LibraryMembers::names(db)?;
    let edits = who.may::<S>(Permission::EditDetails);
    let (mut unlisted, mut placed, mut waiting) = (false, false, Vec::new());
    let mut items = Vec::with_capacity(added.len());
    let mut open = Vec::new();
    for item in added {
        let mut book = book::<S>(db, at.reader, &item)?;
        if book.is_none() && item.book.is_some() {
            continue;
        }
        if book.is_none() && matches!(item.state, State::Added | State::AlreadyThere) {
            unlisted = true;
        }
        if waiting.len() < fitting::AT_ONCE && fitting::waits::<S>(db, &item)? {
            waiting.push(item.clone());
        }
        let landed = match (&item.entry, &mut book) {
            (Some(entry), Some(book)) if item.state == State::Added => {
                let asked = Asked {
                    entry,
                    audience: item.audience,
                    editable: item.audience == Audience::Private || edits,
                };
                let mut landed = placed::landed::<S>(db, &asked, view, &names)?;
                (landed.lookup, landed.record) = looking::shown::<S>(db, &asked, &book.title, looks_up)?;
                if looks_up {
                    landed.closed = looking::closed::<S>(db, at.reader, entry, &book.id)?;
                }
                placed |= landed.fitted.is_some();
                book.series = landed.series.take().or(book.series.take());
                if asked.editable && unclear(&landed) {
                    open.push((items.len(), entry.clone()));
                }
                landed
            }
            _ => Landed::default(),
        };
        items.push(wire(item, book, landed, may_share));
    }
    Ok(Found {
        shown: Shown { may_share, items },
        reader: at.reader.to_owned(),
        unlisted,
        placed,
        waiting,
        open,
    })
}

fn unclear(landed: &Landed) -> bool {
    let unknown = |lookup: &t::AddedBookLookup| lookup.identity == t::AddedBookIdentity::Unknown;
    landed.question.is_some() || landed.lookup.as_ref().is_some_and(unknown)
}

fn book<S: Services>(
    db: &Connection,
    reader: &str,
    item: &Added,
) -> wordperch_store::Result<Option<t::AddedBookFound>> {
    let format = item
        .name
        .rsplit_once('.')
        .map_or_else(String::new, |(_, ending)| ending.to_ascii_lowercase());
    match place(item) {
        Some(There::Entry(entry)) => {
            let Some((copy, id)) = S::LibraryCopies::listed(db, NATIVE, &entry)? else {
                return Ok(None);
            };
            let Some(book) = S::LibraryCatalogQuery::book_by_copy(db, &id, &copy)? else {
                return Ok(None);
            };
            let Some(said) = S::Adding::metadata(db, &entry)? else {
                return Ok(None);
            };
            let seen = Seen {
                principal: reader,
                book: &id,
                copy: &copy,
            };
            let chosen = S::LibraryOwnCovers::shown(db, seen)?;
            Ok(Some(t::AddedBookFound {
                series: said.series.map(|name| t::AddedBookSeries {
                    id: book.series_name.is_some().then(|| book.upstream_series.clone()),
                    name,
                    number: said.number,
                }),
                id: book.id,
                title: book.title,
                authors: said.authors,
                format,
                language: said.language,
                cover: chosen.map_or(said.cover.is_some(), |own| own.version.is_some()),
            }))
        }
        Some(There::Book(id)) => {
            let Some(copy) = S::LibraryCopies::open_to_all(db, &id)? else {
                return Ok(None);
            };
            Ok(S::LibraryCatalogQuery::book_by_copy(db, &id, &copy)?.map(|book| elsewhere(book, format)))
        }
        None => Ok(None),
    }
}

fn elsewhere(book: Book, format: String) -> t::AddedBookFound {
    t::AddedBookFound {
        series: book.series_name.map(|name| t::AddedBookSeries {
            id: Some(book.upstream_series),
            name,
            number: book.number,
        }),
        authors: book.writers.into_iter().map(|(_, name)| name).collect(),
        id: book.id,
        title: book.title,
        format,
        language: book.language,
        cover: true,
    }
}

const fn reason(reason: Reason) -> t::AddedBookReason {
    match reason {
        Reason::Unsupported => t::AddedBookReason::Unsupported,
        Reason::Protected => t::AddedBookReason::Protected,
        Reason::Damaged => t::AddedBookReason::Damaged,
        Reason::ChapterTooLong => t::AddedBookReason::ChapterTooLong,
        Reason::Empty => t::AddedBookReason::Empty,
        Reason::Changed => t::AddedBookReason::Changed,
        Reason::NoSpace => t::AddedBookReason::NoSpace,
        Reason::Server => t::AddedBookReason::Server,
    }
}

fn wire(item: Added, book: Option<t::AddedBookFound>, landed: Landed, may_share: bool) -> t::AddedBook {
    let state = match item.state {
        State::Uploading => t::AddedBookState::Uploading,
        State::Added if book.is_some() => t::AddedBookState::Added,
        State::AlreadyThere if book.is_some() => t::AddedBookState::AlreadyThere,
        State::Checking | State::Added | State::AlreadyThere => t::AddedBookState::Checking,
        State::Failed => t::AddedBookState::Failed,
    };
    t::AddedBook {
        id: item.id,
        key: item.key,
        name: item.name,
        bytes: count(item.bytes),
        received: count(item.received),
        state,
        reason: item.reason.map(reason),
        retry: item.reason.map(Reason::worth_a_retry),
        audience: wire_audience(item.audience),
        may_share: may_share && item.state != State::AlreadyThere && item.state != State::Failed,
        added_at: item.created_at,
        book,
        fitted: landed.fitted,
        question: landed.question.or(landed.record),
        lookup: landed.lookup,
        not_looked_up: landed.closed,
        offer_ai: None,
    }
}

pub(super) fn at<'a>(places: &'a Places, reader: &'a str, now: i64) -> At<'a> {
    At { places, reader, now }
}
