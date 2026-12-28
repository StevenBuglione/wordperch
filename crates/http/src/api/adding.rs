pub(super) mod book;
mod checking;
mod details;
mod fitting;
mod looking;
mod placed;
pub(super) mod shared;
mod shown;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_contract::types as t;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{
    Added, Adding as _, Announcement, At, Audience, FILE_LIMIT, FORMATS, OPEN_LIMIT, PART_LIMIT, PRIVATE_PROVIDER,
    Part, Places, SHARED_PROVIDER, State, There,
};
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::fitting::Lifted;
use wordperch_library_api::members::Members as _;
use wordperch_library_api::own_covers::OwnCovers as _;
use wordperch_library_api::own_details::OwnDetails as _;
use wordperch_library_api::showcase::Covers as _;
use wordperch_permissions_api::Permission;
use wordperch_store::{Error, now};

use super::access::{self, Admitted};
use super::account::{Call, Private, Stop, finish, no_content, ok, personal, token, trusted, untrusted};
use super::changes::{self, Change};
use super::support::{error, language, query};
use super::{Api, catalog};
use crate::Services;
use wordperch_core::language::Language;

pub(super) use checking::{Checking, start, tidy};
pub(super) use fitting::again as fit_again;

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Announce,
    One(String),
    Remove(String),
    Send(String),
    Share(String),
    Details(String),
    Edit(String, String),
    Restore(String, String),
    Answer(String),
    Undo(String),
    Search(String),
    LookUp(String),
    LeaveAsItIs(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let rest = local.strip_prefix("me/added-books")?;
    if rest.is_empty() {
        return match *method {
            Method::GET => Some(Route::List),
            Method::POST => Some(Route::Announce),
            _ => None,
        };
    }
    let parts = rest
        .strip_prefix('/')?
        .split('/')
        .map(super::segment)
        .collect::<Option<Vec<_>>>()?;
    let parts = parts.iter().map(String::as_str).collect::<Vec<_>>();
    Some(match (method, parts.as_slice()) {
        (&Method::GET, [id]) => Route::One((*id).to_owned()),
        (&Method::DELETE, [id]) => Route::Remove((*id).to_owned()),
        (&Method::PUT, [id, "file"]) => Route::Send((*id).to_owned()),
        (&Method::PUT, [id, "audience"]) => Route::Share((*id).to_owned()),
        (&Method::PUT, [id, "answer"]) => Route::Answer((*id).to_owned()),
        (&Method::POST, [id, "undo"]) => Route::Undo((*id).to_owned()),
        (&Method::POST, [id, "search"]) => Route::Search((*id).to_owned()),
        (&Method::POST, [id, "lookup"]) => Route::LookUp((*id).to_owned()),
        (&Method::DELETE, [id, "lookup"]) => Route::LeaveAsItIs((*id).to_owned()),
        (&Method::GET, [id, "details"]) => Route::Details((*id).to_owned()),
        (&Method::PUT, [id, "details", field]) => Route::Edit((*id).to_owned(), (*field).to_owned()),
        (&Method::DELETE, [id, "details", field]) => Route::Restore((*id).to_owned(), (*field).to_owned()),
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = answer(api, &mut call, route).await;
    finish(Private::Before, result)
}

async fn answer<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    if call.parts.method != Method::GET && !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    match route {
        Route::List => list(api, &call.parts).await,
        Route::Announce => announce(api, call).await,
        Route::One(id) => Ok(ok(&shown::one(api, &call.parts, id).await?)),
        Route::Remove(id) => remove(api, &call.parts, id).await,
        Route::Send(id) => send(api, call, id).await,
        Route::Share(id) => share(api, call, id).await,
        Route::Details(id) => details::read(api, &call.parts, id).await,
        Route::Edit(id, field) => details::edit(api, call, id, field).await,
        Route::Restore(id, field) => details::restore(api, &call.parts, id, field).await,
        Route::Answer(id) => fitting::answer(api, call, id).await,
        Route::Undo(id) => fitting::undo(api, &call.parts, id).await,
        Route::Search(id) => looking::search(api, call, id).await,
        Route::LookUp(id) => looking::again(api, &call.parts, id).await,
        Route::LeaveAsItIs(id) => looking::leave(api, &call.parts, id).await,
    }
}

impl<S: Services> Api<S> {
    pub(super) fn places(&self) -> Places {
        let dirs = &self.prepare.dirs;
        Places {
            originals: dirs.originals(),
            adding: dirs.staging().join("adding"),
        }
    }

    fn added_changed(&self) {
        self.folders.clear();
        self.home.libraries_changed();
    }

    pub(super) fn corrected(&self) {
        self.home.catalog_changed();
        self.live.changed_for_all_but(None, Change::Shelf);
    }

    pub(super) fn tell_the_others(&self, reader: &str, audience: Audience) {
        changes::by(reader);
        if audience == Audience::Everyone {
            self.live.changed_for_all_but(Some(reader), Change::Shelf);
        }
    }

    fn it_changed_by_itself(&self, owner: Option<&str>, audience: Audience) {
        match (audience, owner) {
            (Audience::Everyone, _) => self.live.shelves_change_by_themselves(),
            (Audience::Private, Some(owner)) => self.live.shelf_changes_by_itself(owner),
            (Audience::Private, None) => {}
        }
    }
}

fn may_share<S: Services>(db: &Connection, who: &Admitted) -> wordperch_store::Result<bool> {
    let shared = S::Adding::library(db, None)?;
    Ok(who.may_share::<S>(shared.as_deref()))
}

fn library<S: Services>(
    db: &Connection,
    reader: &str,
    audience: Audience,
    now: i64,
    language: Language,
) -> wordperch_store::Result<String> {
    let owner = match audience {
        Audience::Everyone => None,
        Audience::Private => Some(reader),
    };
    if let Some(known) = S::Adding::library(db, owner)? {
        return Ok(known);
    }
    let (name, provider) = match audience {
        Audience::Everyone => (language.pick("Added books", "Libros añadidos"), SHARED_PROVIDER),
        Audience::Private => (language.pick("My books", "Mis libros"), PRIVATE_PROVIDER),
    };
    let id = S::LibraryMembers::register(db, name, "added:", provider, now)?;
    S::Adding::open_library(db, &id, owner)?;
    Ok(id)
}

const fn wire_audience(audience: Audience) -> t::AddedBookAudience {
    match audience {
        Audience::Everyone => t::AddedBookAudience::Everyone,
        Audience::Private => t::AddedBookAudience::Private,
    }
}

const fn audience(wire: t::AddedBookAudience) -> Audience {
    match wire {
        t::AddedBookAudience::Everyone => Audience::Everyone,
        t::AddedBookAudience::Private => Audience::Private,
    }
}

fn count(size: impl TryInto<i64>) -> i64 {
    size.try_into().unwrap_or(i64::MAX)
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let who = access::of(parts)?.clone();
    let items = shown::all(api, parts).await?;
    let may_share = items.may_share;
    Ok(ok(&t::AddedBooks {
        limits: t::AddedBookLimits {
            bytes: count(FILE_LIMIT),
            part: count(PART_LIMIT),
            open: count(OPEN_LIMIT),
            formats: FORMATS.map(str::to_owned).to_vec(),
        },
        may_add: who.may::<S>(Permission::Upload),
        may_look_up: api.adding.looking.on().then_some(true),
        starts_as: wire_audience(starts_as::<S>(&who, may_share)),
        items: items.items,
    }))
}

fn starts_as<S: Services>(who: &Admitted, may_share: bool) -> Audience {
    if may_share && who.may::<S>(Permission::OpenAdministration) {
        Audience::Everyone
    } else {
        Audience::Private
    }
}

async fn announce<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let input: t::AddedBookInput = call.json(4096, "invalid_book_file").await?;
    let bytes = u64::try_from(input.bytes).map_err(|_| Error::Failure("invalid_book_file"))?;
    let who = access::of(&call.parts)?.clone();
    let there = match input.sha256.as_deref() {
        Some(digest) => checking::already_there(api, &call.parts, digest).await?,
        None => None,
    };
    let places = api.places();
    let item = personal(api, &call.parts, false, true, move |db, grant, now| {
        let may_share = may_share::<S>(db, &who)?;
        let wanted = input.audience.map_or_else(|| starts_as::<S>(&who, may_share), audience);
        if wanted == Audience::Everyone && !may_share {
            return Err(Error::Failure("sharing_denied"));
        }
        let at = At {
            places: &places,
            reader: &grant.id,
            now,
        };
        let file = Announcement {
            key: &input.key,
            name: &input.name,
            bytes,
            sha256: input.sha256.as_deref(),
            audience: wanted,
        };
        let free = S::Adding::free(&places.adding)?;
        S::Adding::announce(db, at, file, there.as_ref(), free)
    })
    .await?;
    Ok(ok(&shown::one(api, &call.parts, item.id).await?))
}

async fn send<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    let from = query(&call.parts.uri, "from")
        .and_then(|from| from.parse::<u64>().ok())
        .ok_or(Error::Failure("invalid_book_file"))?;
    if call.parts.headers.get("content-type").and_then(|v| v.to_str().ok()) != Some("application/octet-stream") {
        return Err(Stop::Reply(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "expected_binary",
        )));
    }
    let reader = personal(api, &call.parts, false, false, |_, grant, _| Ok(grant.id.clone())).await?;
    let bytes = to_bytes(std::mem::take(&mut call.body), PART_LIMIT)
        .await
        .map_err(|_| Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")))?;
    let (places, person, file) = (api.places(), reader.clone(), id.clone());
    let item = api
        .db(move |store| {
            let at = At {
                places: &places,
                reader: &person,
                now: now(),
            };
            let free = S::Adding::free(&places.adding)?;
            S::Adding::receive(store, at, &file, Part { from, bytes: &bytes }, free)
        })
        .await?;
    if item.state == State::Checking {
        checking::begin(api, &call.parts, reader, id.clone()).await;
    }
    Ok(ok(&shown::one(api, &call.parts, id).await?))
}

async fn share<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    let input: t::AddedBookAudienceInput = call.json(1024, "invalid_library").await?;
    let who = access::of(&call.parts)?.clone();
    let wanted = audience(input.audience);
    let (places, item, language) = (api.places(), id.clone(), language(&call.parts));
    let (reader, moved) = personal(api, &call.parts, false, true, move |db, grant, now| {
        if !may_share::<S>(db, &who)? {
            return Err(Error::Failure("sharing_denied"));
        }
        let at = At {
            places: &places,
            reader: &grant.id,
            now,
        };
        let known = S::Adding::item(db, at, &item)?;
        let moved = known.entry.filter(|_| known.audience != wanted);
        let changes = moved.is_some();
        if let Some(entry) = &moved {
            fitting::lift::<S>(db, entry, wanted, Lifted::Shown, now)?;
        }
        if let (Audience::Private, Some(entry)) = (wanted, moved)
            && !S::LibraryCopies::alone(db, NATIVE, &entry)?
        {
            return Err(Error::Failure("book_joined"));
        }
        S::Adding::show_to(db, at, &item, wanted, &|db, audience| {
            library::<S>(db, &grant.id, audience, now, language)
        })?;
        Ok((grant.id.clone(), changes))
    })
    .await?;
    api.added_changed();
    if moved {
        api.live.changed_for_all_but(Some(&reader), Change::Shelf);
    }
    let shown = shown::one(api, &call.parts, id).await?;
    if let (Audience::Private, Some(book)) = (wanted, &shown.book) {
        let (assets, book) = (api.config.assets.clone(), book.id.clone());
        api.db(move |_| {
            S::LibraryShowcase::forget(&assets, &book)
                .map_err(|_| Error::Internal("a private book's cover could not be taken off the sign-in page"))
        })
        .await?;
    }
    Ok(ok(&shown))
}

async fn remove<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let places = api.places();
    let (reader, shared) = personal(api, parts, false, true, move |db, grant, now| {
        let at = At {
            places: &places,
            reader: &grant.id,
            now,
        };
        let mut shared = false;
        if let Added {
            state: State::Added,
            entry: Some(entry),
            audience,
            ..
        } = S::Adding::item(db, at, &id)?
        {
            shared = audience == Audience::Everyone;
            fitting::leave::<S>(db, &entry, now)?;
            S::LibraryOwnCovers::removed(db, &entry)?;
        }
        S::Adding::remove(db, at, &id)?;
        Ok((grant.id.clone(), shared))
    })
    .await?;
    gone(api, &reader).await;
    if shared {
        api.live.changed_for_all_but(Some(&reader), Change::Shelf);
    }
    Ok(no_content())
}

async fn gone<S: Services>(api: &Arc<Api<S>>, reader: &str) {
    api.added_changed();
    if catalog::native::list(api, reader).await.is_err() {
        tracing::warn!("A removed book is still listed");
    }
    tidy(api).await;
}

pub(super) fn forget<S: Services>(db: &Connection, reader: &str, now: i64) -> wordperch_store::Result<Vec<String>> {
    S::LibraryOwnCovers::forget(db, reader)?;
    S::LibraryOwnDetails::forget(db, reader)?;
    let Some(gone) = S::Adding::forget(db, reader, now)? else {
        return Ok(Vec::new());
    };
    S::LibraryMembers::drop_private(db, &gone.library)?;
    S::Audiobooks::forget_library(db, &gone.library)?;
    looking::keep_listed::<S>(db)?;
    Ok(gone.books)
}

async fn asking<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Option<catalog::Reader> {
    let token = token(api, parts, false).await.ok()?;
    catalog::reader(api, token, false).await.ok()
}

fn place(added: &Added) -> Option<There> {
    added
        .entry
        .clone()
        .map(There::Entry)
        .or_else(|| added.book.clone().map(There::Book))
}
