//! The owner's libraries and works (Kotlin `admin/AdminRoutes.kt`): the list of libraries and changes to the ones
//! beside the first, and the same book in several libraries: likely pairs, automatic links, splitting one and the
//! owner's decisions.
//!
//! Kotlin keeps what these change in memory: the libraries it serves (S5) and its catalogue snapshot (S6). A change to
//! the libraries is followed by hook `library`, which rebuilds them as Kotlin's own change does; a split by hook
//! `catalog`. Both are awaited before the reply, as Kotlin answers after its rebuild.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;
use wordperch_accounts::Error;
use wordperch_domain::kotlin;
use wordperch_library::{members, source, works};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, trusted, untrusted};
use super::support::failure;

/// One owner route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Matches,
    Split { work: String, copy: String },
    Decide,
    Reverse { a: String, b: String },
    Libraries,
    AddLibrary,
    OrderLibraries,
    ChangeLibrary(String),
    RemoveLibrary(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "admin/works/matches") => return Some(Route::Matches),
        (&Method::POST, "admin/works/decisions") => return Some(Route::Decide),
        (&Method::GET, "admin/libraries") => return Some(Route::Libraries),
        (&Method::POST, "admin/libraries") => return Some(Route::AddLibrary),
        (&Method::PUT, "admin/libraries/order") => return Some(Route::OrderLibraries),
        _ => {}
    }
    if let Some(id) = local.strip_prefix("admin/libraries/") {
        let id = super::segment(id)?;
        return match *method {
            Method::PUT => Some(Route::ChangeLibrary(id)),
            Method::DELETE => Some(Route::RemoveLibrary(id)),
            _ => None,
        };
    }
    let parts: Vec<&str> = local.strip_prefix("admin/works/")?.split('/').collect();
    match (method, parts.as_slice()) {
        (&Method::POST, [work, "copies", copy, "split"]) => Some(Route::Split {
            work: super::segment(work)?,
            copy: super::segment(copy)?,
        }),
        (&Method::DELETE, ["decisions", a, b]) => Some(Route::Reverse {
            a: super::segment(a)?,
            b: super::segment(b)?,
        }),
        _ => None,
    }
}

/// Answers an owner route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Matches => (Private::Before, matches(api, &call.parts).await),
        Route::Split { work, copy } => (Private::After, split(api, &call.parts, work, copy).await),
        Route::Decide => (Private::After, decide(api, &mut call).await),
        Route::Reverse { a, b } => (Private::After, reverse(api, &call.parts, a, b).await),
        Route::Libraries => (Private::Before, libraries(api, &call.parts).await),
        Route::AddLibrary => (Private::Before, add_library(api, &mut call).await),
        Route::OrderLibraries => (Private::Before, order_libraries(api, &mut call).await),
        Route::ChangeLibrary(id) => (Private::Before, change_library(api, &mut call, id).await),
        Route::RemoveLibrary(id) => (Private::Before, remove_library(api, &call.parts, id).await),
    };
    finish(call, private, result)
}

/// Kotlin's `sourceOwner` for a browser: a trusted origin, then the owner's session.
async fn source_owner(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await
}

async fn matches(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    // The libraries' names are read before the reply is private; the matches after.
    let names = api
        .db(|store| store.read(|db| Ok(members::names(db)?)))
        .await
        .map_err(|e| Stop::Reply(failure(&e)))?;
    let found = api
        .db(move |store| store.read(|db| Ok(works::matches(db, &names)?)))
        .await?;
    Ok(ok(&found))
}

#[derive(Serialize)]
struct WorkSplit {
    work: String,
}

async fn split(api: &Arc<Api>, parts: &Parts, work: String, copy: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    let now = wordperch_accounts::now();
    let split = api
        .db(move |store| store.write(|tx| works::split(tx, &work, &copy, now)))
        .await?;
    api.home.catalog_changed();
    api.upstream.invalidate(&json!({ "scopes": ["catalog"] })).await;
    Ok(ok(&WorkSplit { work: split }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkPair {
    a: String,
    b: String,
}

async fn decide(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let pair: WorkPair = call.json(2_048, "invalid_decision").await?;
    let fits = |id: &str| (1..=128).contains(&kotlin::utf16_len(id));
    if pair.a == pair.b || !fits(&pair.a) || !fits(&pair.b) {
        return Err(Stop::Fail(Error::Failure("invalid_decision")));
    }
    let now = wordperch_accounts::now();
    api.db(move |store| store.write(|tx| works::decide_different(tx, &pair.a, &pair.b, now)))
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn reverse(api: &Arc<Api>, parts: &Parts, a: String, b: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    api.db(move |store| store.write(|tx| works::reverse(tx, &a, &b)))
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn libraries(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let served = api.serves_library().await;
    let list = api
        .db(move |store| store.read(|db| Ok(members::libraries(db, served)?)))
        .await?;
    Ok(ok(&list))
}

/// Kotlin's `NewLibrary`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "parsed for Kotlin's refusals; no kind can be added in production"
)]
struct NewLibrary {
    provider: String,
    name: String,
    location: String,
    #[serde(default)]
    credential: Option<String>,
    #[serde(default, rename = "readerAccounts")]
    reader_accounts: bool,
}

/// Production builds no kind of library beside the first, so every library Kotlin would add is refused: a bad name
/// or place, or else the kind (all 422 `invalid_library`).
async fn add_library(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let _: NewLibrary = call.json(8_192, "invalid_library").await?;
    Err(Stop::Fail(Error::Failure("invalid_library")))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LibraryOrder {
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LibraryChange {
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default, rename = "readerAccounts")]
    reader_accounts: Option<bool>,
}

async fn order_libraries(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let order: LibraryOrder = call.json(65_536, "invalid_library").await?;
    change_members(api, move |tx, now| members::order(tx, &order.ids, now)).await
}

async fn change_library(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let change: LibraryChange = call.json(2_048, "invalid_library").await?;
    change_members(api, move |tx, now| {
        members::change(tx, &id, change.enabled, change.reader_accounts, now)
    })
    .await
}

async fn remove_library(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    change_members(api, move |tx, now| members::remove(tx, &id, now)).await
}

/// Kotlin's `changeMembers`: the change in one transaction, then the installation key (503 after the change is kept
/// when it won't load, and nothing is rebuilt), then the libraries are opened again (`reload`), then the list.
///
/// While no library is served, `reload` opens the first one, if there is one: its address must parse and, for HTTPS,
/// the CA bundle load, or the change is kept and refused with `invalid_kavita_origin` or `invalid_kavita_ca`. The
/// library is served from then on, by the rule in `served.rs`.
async fn change_members(
    api: &Arc<Api>,
    change: impl FnOnce(&rusqlite::Transaction<'_>, i64) -> wordperch_accounts::Result<()> + Send + 'static,
) -> Result<Response, Stop> {
    let _setup = api.library_setup.lock().await;
    let served = api.serves_library().await;
    let key: Option<PathBuf> = api.config.key_file.clone();
    api.db(move |store| {
        store.write(|tx| change(tx, wordperch_accounts::now()))?;
        let readable = key.is_some_and(|path| wordperch_crypto::tink::read_key(&path).is_ok());
        if readable {
            Ok(())
        } else {
            Err(Error::Failure("installation_key_required"))
        }
    })
    .await?;
    api.home.libraries_changed();
    if !served && let Some(first) = api.db(|store| store.read(|db| Ok(source::active(db)?))).await? {
        let refused = |code| Stop::Fail(Error::Failure(code));
        let base = source::origin(&first.origin, api.config.identity.allow_http)
            .ok_or_else(|| refused("invalid_kavita_origin"))?;
        api.kavita(&base).ok_or_else(|| refused("invalid_kavita_ca"))?;
    }
    api.upstream.invalidate(&json!({ "scopes": ["library"] })).await;
    let served = api.serves_library().await;
    let list = api
        .db(move |store| store.read(|db| Ok(members::libraries(db, served)?)))
        .await?;
    Ok(ok(&list))
}
