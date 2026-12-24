pub(super) mod admin;
mod filling;
mod portrait;

use rusqlite::Connection;
use serde::Serialize;
use wordperch_contract::types::{AuthorBiography, AuthorPortrait, AuthorSource, AuthorSourceKind, AuthorYears};
use wordperch_library_api::catalog::query::resolve;
use wordperch_library_api::people::{Details, Kind, Origin, People as _, Person};

pub(super) use filling::{Asking, State, refresh};
pub(super) use portrait::author_portrait;

use crate::Services;

#[derive(Debug, Default, Serialize)]
pub(super) struct Known {
    #[serde(skip_serializing_if = "Option::is_none")]
    biography: Option<AuthorBiography>,
    #[serde(skip_serializing_if = "Option::is_none")]
    portrait: Option<AuthorPortrait>,
    #[serde(skip_serializing_if = "Option::is_none")]
    years: Option<AuthorYears>,
    #[serde(rename = "sortName", skip_serializing_if = "Option::is_none")]
    sort_name: Option<String>,
}

fn source(origin: Origin) -> AuthorSource {
    AuthorSource {
        kind: match origin.kind {
            Kind::Admin => AuthorSourceKind::Admin,
            Kind::Library => AuthorSourceKind::Library,
            Kind::Source => AuthorSourceKind::Source,
        },
        name: origin.name,
        link: origin.link,
        licence: origin.licence,
        licence_link: origin.licence_link,
        creator: origin.creator,
    }
}

fn details<S: Services>(db: &Connection, connection: &str, id: &str) -> wordperch_store::Result<Details> {
    let Some((connection, person)) = resolve(connection, id) else {
        return Ok(Details::default());
    };
    let person = Person {
        connection: &connection,
        id: person,
    };
    Ok(S::LibraryPeople::details(db, person)?)
}

pub(super) fn known<S: Services>(db: &Connection, connection: &str, id: &str) -> wordperch_store::Result<Known> {
    let found = details::<S>(db, connection, id)?;
    Ok(Known {
        biography: found.biography.map(|b| AuthorBiography {
            text: b.text,
            language: b.language,
            source: source(b.origin),
        }),
        portrait: found.portrait.map(|p| AuthorPortrait {
            version: p.version,
            width: p.width,
            height: p.height,
            source: source(p.origin),
        }),
        years: found.years.map(|y| AuthorYears {
            born: y.born,
            died: y.died,
            source: source(y.origin),
        }),
        sort_name: found.sort_name,
    })
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
