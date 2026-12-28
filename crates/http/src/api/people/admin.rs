use std::sync::Arc;

use axum::body::to_bytes;
use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use rusqlite::Connection;
use serde::Serialize;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_content::picture::LARGEST_FILE;
use wordperch_contract::types::{AuthorBiographyText, AuthorChoice, AuthorChoices, AuthorFound};
use wordperch_core::utf16::utf16_len;
use wordperch_library_api::catalog::query::resolve;
use wordperch_library_api::people::{BIOGRAPHY_LENGTH, Choice, Field, People as _, Person};
use wordperch_sources_api::ENGLISH;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Call, Stop, ok, sent_from_here};
use super::super::changes::Change as Told;
use super::super::support::error;
use super::{Known, known, source};
use crate::Services;

const LARGEST_TEXT: usize = 64 * 1024;
const LARGEST_LANGUAGE: usize = 35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Look,
    Replace(Field),
    Remove(Field),
    Found(Field),
}

#[derive(Debug, Clone)]
pub(in crate::api) struct Action {
    id: String,
    change: Change,
}

pub(in crate::api) fn route(method: &Method, local: &str) -> Option<Action> {
    let (id, rest) = match local.strip_prefix("admin/authors/")?.split_once('/') {
        Some((id, rest)) => (id, Some(rest)),
        None => (local.strip_prefix("admin/authors/")?, None),
    };
    let change = match (method, rest) {
        (&Method::GET, None) => Change::Look,
        (&Method::PUT, Some("biography")) => Change::Replace(Field::Biography),
        (&Method::PUT, Some("portrait")) => Change::Replace(Field::Portrait),
        (&Method::DELETE, Some("biography")) => Change::Remove(Field::Biography),
        (&Method::DELETE, Some("portrait")) => Change::Remove(Field::Portrait),
        (&Method::POST, Some("biography/found")) => Change::Found(Field::Biography),
        (&Method::POST, Some("portrait/found")) => Change::Found(Field::Portrait),
        _ => return None,
    };
    let id = super::super::segment(id)?;
    Some(Action { id, change })
}

#[derive(Serialize)]
struct Shown {
    id: String,
    choices: AuthorChoices,
    found: AuthorFound,
    #[serde(flatten)]
    known: Known,
}

const fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

pub(in crate::api) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    action: Action,
) -> Result<Response, Stop> {
    let Action { id, change } = action;
    let author = id.clone();
    let connection = match change {
        Change::Look => {
            api.db(move |store| store.read(|db| connected::<S>(db, &author)))
                .await?
        }
        Change::Replace(_) | Change::Remove(_) | Change::Found(_) => {
            sent_from_here(api, &call.parts)?;
            api.db(move |store| store.read(|db| connected::<S>(db, &author)))
                .await?
        }
    };
    match change {
        Change::Look => {}
        Change::Replace(Field::Biography) => biography(api, call, (&connection, &id)).await?,
        Change::Replace(Field::Portrait) => portrait(api, call, (&connection, &id)).await?,
        Change::Replace(Field::Years) => return Err(refused("author_not_found")),
        Change::Remove(field) => {
            write(api, (&connection, &id), move |tx, person| {
                S::LibraryPeople::show_nothing(tx, person, field, now())
            })
            .await?;
        }
        Change::Found(field) => {
            write(api, (&connection, &id), move |tx, person| {
                S::LibraryPeople::show_found(tx, person, field)
            })
            .await?;
        }
    }
    if change != Change::Look {
        api.live.changed_for_all_but(None, Told::Shelf);
    }
    Ok(ok(&api
        .db(move |store| store.read(|db| shown::<S>(db, &connection, id)))
        .await?))
}

fn connected<S: Services>(db: &Connection, id: &str) -> wordperch_store::Result<String> {
    let active = S::AccountsReader::active_connection(db)?.unwrap_or_default();
    let missing = Error::Failure("author_not_found");
    let Some((connection, person)) = resolve(&active, id) else {
        return Err(missing);
    };
    let person = Person {
        connection: &connection,
        id: person,
    };
    if S::LibraryPeople::writes_something(db, person)? {
        Ok(connection)
    } else {
        Err(missing)
    }
}

const fn choice(choice: Choice) -> AuthorChoice {
    match choice {
        Choice::Found => AuthorChoice::Found,
        Choice::Own => AuthorChoice::Own,
        Choice::Nothing => AuthorChoice::Nothing,
    }
}

fn shown<S: Services>(db: &Connection, connection: &str, id: String) -> wordperch_store::Result<Shown> {
    let (_, raw) = resolve(connection, &id).ok_or(Error::Failure("author_not_found"))?;
    let person = Person { connection, id: raw };
    let choices = AuthorChoices {
        biography: choice(S::LibraryPeople::choice(db, person, Field::Biography)?),
        portrait: choice(S::LibraryPeople::choice(db, person, Field::Portrait)?),
    };
    let known = known::<S>(db, connection, &id, ENGLISH)?;
    let found = S::LibraryPeople::found(db, person, ENGLISH)?;
    let found = AuthorFound {
        biography: found.biography.map(|biography| source(biography.origin)),
        portrait: found.portrait.map(|portrait| source(portrait.origin)),
    };
    Ok(Shown {
        id,
        choices,
        found,
        known,
    })
}

async fn write<S: Services>(
    api: &Arc<Api<S>>,
    (connection, id): (&str, &str),
    change: impl FnOnce(&Connection, Person<'_>) -> rusqlite::Result<()> + Send + 'static,
) -> Result<(), Stop> {
    let (connection, id) = (connection.to_owned(), id.to_owned());
    api.db(move |store| {
        store.write(|tx| {
            let (_, raw) = resolve(&connection, &id).ok_or(Error::Failure("author_not_found"))?;
            let person = Person {
                connection: &connection,
                id: raw,
            };
            Ok(change(tx, person)?)
        })
    })
    .await?;
    Ok(())
}

async fn biography<S: Services>(api: &Arc<Api<S>>, call: &mut Call, author: (&str, &str)) -> Result<(), Stop> {
    const INVALID: &str = "invalid_biography";
    let asked: AuthorBiographyText = call.json(LARGEST_TEXT, INVALID).await?;
    let language = asked.language.map(|language| language.trim().to_owned());
    let known_language = language.as_ref().is_none_or(|language| {
        (2..=LARGEST_LANGUAGE).contains(&language.len())
            && language.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    if utf16_len(&asked.text) > BIOGRAPHY_LENGTH || !known_language {
        return Err(refused(INVALID));
    }
    let text = S::LibraryPeople::biography_text(&asked.text).ok_or(refused(INVALID))?;
    write(api, author, move |tx, person| {
        S::LibraryPeople::choose_biography(tx, person, &text, language.as_deref(), now())
    })
    .await
}

async fn portrait<S: Services>(api: &Arc<Api<S>>, call: &mut Call, author: (&str, &str)) -> Result<(), Stop> {
    let kind = call.parts.headers.get(header::CONTENT_TYPE);
    if kind.is_none_or(|kind| kind != "application/octet-stream") {
        return Err(Stop::Reply(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "expected_binary",
        )));
    }
    let bytes = to_bytes(std::mem::take(&mut call.body), LARGEST_FILE)
        .await
        .map_err(|_| Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")))?;
    let helper = api
        .prepare
        .helper
        .clone()
        .ok_or(Stop::Fail(Error::Internal("no content helper")))?;
    let picture = tokio::task::spawn_blocking(move || super::filling::draw(&helper, &bytes))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or(Stop::Fail(Error::Internal("a portrait could not be drawn")))?
        .ok_or(refused("invalid_portrait"))?;
    write(api, author, move |tx, person| {
        S::LibraryPeople::choose_portrait(tx, person, &picture, now())
    })
    .await
}
