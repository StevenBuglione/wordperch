use std::sync::Arc;

use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde_json::Value;
use wordperch_contract::types as t;
use wordperch_folders_api::adding::{self as added, Adding as _, Audience};
use wordperch_library_api::own_covers::Seen;
use wordperch_library_api::own_details::{Details, EDITABLE, Edit, OwnDetails as _, Place, Source};
use wordperch_permissions_api::Permission;
use wordperch_sources_api::books::Books as _;
use wordperch_store::Error;

use super::super::access::{self, Admitted};
use super::super::account::{Call, Stop, ok, personal};
use super::super::own_cover::{self, Place as Shown};
use super::super::{Api, catalog, segment};
use super::{details, fitting, looking};
use crate::Services;

const HIDDEN: Error = Error::Failure("book_not_found");

fn may<S: Services>(who: Option<&Admitted>, place: &Place, shown: &Shown) -> bool {
    !shown.lent && who.is_some_and(|who| place.private || who.may::<S>(Permission::EditDetails))
}

fn source(source: &Source, asking: &str) -> t::AddedBookDetailSource {
    let (kind, you) = match source {
        Source::Connection => (t::AddedBookDetailSourceKind::Connection, None),
        Source::Person(by) => {
            let you = by.as_deref() == Some(asking);
            (t::AddedBookDetailSourceKind::Person, you.then_some(true))
        }
    };
    t::AddedBookDetailSource {
        kind,
        you,
        id: None,
        name: None,
        link: None,
    }
}

fn wire(found: Details, editable: bool, asking: &str) -> t::AddedBookDetails {
    t::AddedBookDetails {
        library: Some(t::AddedBookDetailsLibrary { name: found.library }),
        identifiers: found
            .isbn
            .into_iter()
            .map(|value| t::AddedBookIdentifier {
                kind: "isbn".to_owned(),
                value,
                source: source(&Source::Connection, asking),
            })
            .collect(),
        fields: found
            .fields
            .into_iter()
            .map(|field| t::AddedBookDetail {
                editable: editable && field.editable,
                source: source(&field.source, asking),
                field: field.field,
                value: field.value,
            })
            .collect(),
    }
}

async fn read<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let (principal, shown) = own_cover::place(api, parts, &book).await?;
    let who = access::of(parts).ok().cloned();
    let told = api
        .db(move |store| {
            store.read(|db| {
                let seen = Seen {
                    principal: &principal,
                    book: &book,
                    copy: &shown.copy,
                };
                let places = S::LibraryOwnDetails::copies(db, seen)?;
                let place = places.first().ok_or(HIDDEN)?;
                let editable = may::<S>(who.as_ref(), place, &shown);
                if let Some(entry) = &place.entry {
                    let names = S::SourceBooks::names(db)?;
                    return Ok(details::wire(
                        S::Adding::details(db, entry)?,
                        editable,
                        &principal,
                        &names,
                    ));
                }
                let found = S::LibraryOwnDetails::details(db, &place.copy)?;
                Ok(wire(found, editable, &principal))
            })
        })
        .await?;
    Ok(ok(&told))
}

struct Change<'a> {
    field: &'a str,
    value: Option<&'a Value>,
    by: &'a str,
    now: i64,
}

fn change_added<S: Services>(
    db: &Connection,
    entry: &str,
    place: &Place,
    change: &Change<'_>,
) -> wordperch_store::Result<()> {
    let &Change { field, value, by, now } = change;
    match value {
        Some(value) => S::Adding::edit(
            db,
            added::Edit {
                entry,
                field,
                value,
                by,
                now,
            },
        )?,
        None => S::Adding::take_back(db, entry, field, now)?,
    }
    if fitting::decides(field) {
        let audience = if place.private {
            Audience::Private
        } else {
            Audience::Everyone
        };
        fitting::lift::<S>(db, entry, audience, fitting::edited(field), now)?;
        looking::edited::<S>(db, entry, field)?;
    }
    Ok(())
}

fn change_all<S: Services>(db: &Connection, places: &[Place], change: &Change<'_>) -> wordperch_store::Result<bool> {
    let common = EDITABLE.contains(&change.field);
    let here = places.first().ok_or(HIDDEN)?;
    if !common && (here.entry.is_none() || !details::EDITABLE.contains(&change.field)) {
        return Err(Error::Failure("invalid_metadata"));
    }
    for place in places {
        match (&place.entry, change.value) {
            (Some(entry), _) => change_added::<S>(db, entry, place, change)?,
            (None, _) if !common => {}
            (None, Some(value)) => S::LibraryOwnDetails::edit(
                db,
                Edit {
                    copy: &place.copy,
                    field: change.field,
                    value,
                    by: change.by,
                    now: change.now,
                },
            )?,
            (None, None) => S::LibraryOwnDetails::take_back(db, &place.copy, change.field)?,
        }
    }
    Ok(places.iter().any(|place| place.entry.is_some()))
}

async fn change<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    field: String,
    value: Option<Value>,
) -> Result<Response, Stop> {
    let (principal, shown) = own_cover::place(api, parts, &book).await?;
    let who = access::of(parts)?.clone();
    let id = book.clone();
    let added = personal(api, parts, false, true, move |db, grant, now| {
        let seen = Seen {
            principal: &grant.id,
            book: &id,
            copy: &shown.copy,
        };
        let places = S::LibraryOwnDetails::copies(db, seen)?;
        if !places.first().is_some_and(|place| may::<S>(Some(&who), place, &shown)) {
            return Err(Error::Failure("permission_denied"));
        }
        let change = Change {
            field: &field,
            value: value.as_ref(),
            by: &grant.id,
            now,
        };
        change_all::<S>(db, &places, &change)
    })
    .await?;
    if added {
        api.added_changed();
        api.adding.looking.nudge();
        catalog::native::list(api, &principal).await?;
    }
    api.home.catalog_changed();
    read(api, parts, book).await
}

#[derive(Debug, Clone)]
pub(in crate::api) enum Asked {
    Read,
    Edit(String),
    Restore(String),
}

pub(in crate::api) fn asked(method: &Method, action: &str) -> Option<Asked> {
    if action == "details" {
        return (method == Method::GET).then_some(Asked::Read);
    }
    let field = segment(action.strip_prefix("details/")?)?;
    match *method {
        Method::PUT => Some(Asked::Edit(field)),
        Method::DELETE => Some(Asked::Restore(field)),
        _ => None,
    }
}

pub(in crate::api) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    asked: Asked,
) -> Result<Response, Stop> {
    match asked {
        Asked::Read => read(api, &call.parts, book).await,
        Asked::Edit(field) => {
            let input: t::AddedBookDetailInput = call.json(65_536, "invalid_metadata").await?;
            change(api, &call.parts, book, field, Some(input.value)).await
        }
        Asked::Restore(field) => change(api, &call.parts, book, field, None).await,
    }
}
