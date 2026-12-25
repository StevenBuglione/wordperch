use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::adding::{Adding as _, Audience, Details, Edit, Source, State};
use wordperch_permissions_api::Permission;
use wordperch_store::Error;

use super::super::Api;
use super::super::access::{self, Admitted};
use super::super::account::{Call, Stop, ok, personal};
use super::fitting;
use super::shown::{self, at};
use crate::Services;

pub(super) struct Own {
    pub(super) entry: String,
    pub(super) editable: bool,
    pub(super) audience: Audience,
}

pub(super) fn own<S: Services>(
    db: &Connection,
    place: wordperch_folders_api::adding::At<'_>,
    who: &Admitted,
    id: &str,
) -> wordperch_store::Result<Own> {
    let item = S::Adding::item(db, place, id)?;
    match (item.state, item.entry) {
        (State::Added, Some(entry)) => Ok(Own {
            entry,
            audience: item.audience,
            editable: item.audience == Audience::Private || who.may::<S>(Permission::EditDetails),
        }),
        _ => Err(Error::Failure("added_book_not_found")),
    }
}

fn source(source: &Source, asking: &str) -> t::AddedBookDetailSource {
    let (kind, you, id) = match source {
        Source::File => (t::AddedBookDetailSourceKind::File, None, None),
        Source::Library => (t::AddedBookDetailSourceKind::Library, None, None),
        Source::Person(by) => {
            let you = by.as_deref() == Some(asking);
            (t::AddedBookDetailSourceKind::Person, you.then_some(true), None)
        }
        Source::Plugin(id) => (t::AddedBookDetailSourceKind::Source, None, Some(id.clone())),
    };
    t::AddedBookDetailSource { kind, you, id }
}

pub(super) const EDITABLE: [&str; 8] = [
    "title",
    "authors",
    "series",
    "number",
    "description",
    "date",
    "language",
    "publisher",
];

pub(super) fn wire(details: Details, editable: bool, asking: &str) -> t::AddedBookDetails {
    t::AddedBookDetails {
        library: None,
        identifiers: details
            .identifiers
            .into_iter()
            .map(|id| t::AddedBookIdentifier {
                source: source(&id.source, asking),
                kind: id.kind,
                value: id.value,
            })
            .collect(),
        fields: details
            .fields
            .into_iter()
            .map(|found| t::AddedBookDetail {
                editable: editable && EDITABLE.contains(&found.field.as_str()),
                source: source(&found.source, asking),
                field: found.field,
                value: found.value,
            })
            .collect(),
    }
}

pub(super) async fn read<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let who = access::of(parts)?.clone();
    let places = api.places();
    let details = personal(api, parts, false, false, move |db, grant, now| {
        let own = own::<S>(db, at(&places, &grant.id, now), &who, &id)?;
        Ok(wire(S::Adding::details(db, &own.entry)?, own.editable, &grant.id))
    })
    .await?;
    Ok(ok(&details))
}

async fn change<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    field: String,
    value: Option<serde_json::Value>,
) -> Result<Response, Stop> {
    if !EDITABLE.contains(&field.as_str()) {
        return Err(Stop::Fail(Error::Failure("invalid_metadata")));
    }
    let who = access::of(parts)?.clone();
    let places = api.places();
    let item = id.clone();
    personal(api, parts, false, true, move |db, grant, now| {
        let own = own::<S>(db, at(&places, &grant.id, now), &who, &item)?;
        if !own.editable {
            return Err(Error::Failure("permission_denied"));
        }
        match &value {
            Some(value) => S::Adding::edit(
                db,
                Edit {
                    entry: &own.entry,
                    field: &field,
                    value,
                    by: &grant.id,
                    now,
                },
            )?,
            None => S::Adding::take_back(db, &own.entry, &field, now)?,
        }
        if fitting::decides(&field) {
            fitting::lift::<S>(db, &own.entry, own.audience, fitting::edited(&field), now)?;
        }
        Ok(())
    })
    .await?;
    api.added_changed();
    shown::one(api, parts, id.clone()).await?;
    read(api, parts, id).await
}

pub(super) async fn edit<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
    field: String,
) -> Result<Response, Stop> {
    let input: t::AddedBookDetailInput = call.json(65_536, "invalid_metadata").await?;
    change(api, &call.parts, id, field, Some(input.value)).await
}

pub(super) async fn restore<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    field: String,
) -> Result<Response, Stop> {
    change(api, parts, id, field, None).await
}
