mod folders;
use std::path::PathBuf;
use std::sync::Arc;
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_core::language::Language;
use wordperch_library_api::members::Members as _;
use wordperch_library_api::source::SourceCalls as _;
use wordperch_library_api::works::Works as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use wordperch_core::utf16;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, sent_from_here};
use super::changes::Change;
use super::support::{failure, language};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Matches,
    Author(super::people::admin::Action),
    Sources(super::people::order::Action),
    Tidy(super::tidy::Action),
    Split { work: String, copy: String },
    Decide,
    Reverse { a: String, b: String },
    Libraries,
    AddLibrary,
    Folder(folders::Action),
    Chapters(super::audiobooks::chapters::Action),
    OrderLibraries,
    ChangeLibrary(String),
    RemoveLibrary(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(action) = super::people::admin::route(method, local) {
        return Some(Route::Author(action));
    }
    if let Some(action) = super::people::order::route(method, local) {
        return Some(Route::Sources(action));
    }
    if let Some(action) = super::tidy::route(method, local) {
        return Some(Route::Tidy(action));
    }
    if let Some(action) = folders::route(method, local) {
        return Some(Route::Folder(action));
    }
    if let Some(action) = super::audiobooks::chapters::route(method, local) {
        return Some(Route::Chapters(action));
    }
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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Author(action) => (
            Private::Before,
            super::people::admin::serve(api, &mut call, action).await,
        ),
        Route::Sources(action) => (
            Private::Before,
            super::people::order::serve(api, &mut call, action).await,
        ),
        Route::Tidy(action) => (Private::Before, super::tidy::serve(api, &mut call, action).await),
        Route::Matches => (Private::Before, matches(api, language(&call.parts)).await),
        Route::Split { work, copy } => (Private::After, split(api, &call.parts, work, copy).await),
        Route::Decide => (Private::After, decide(api, &mut call).await),
        Route::Reverse { a, b } => (Private::After, reverse(api, &call.parts, a, b).await),
        Route::Libraries => (Private::Before, libraries(api, language(&call.parts)).await),
        Route::Folder(action) => (Private::Before, folders::serve(api, &mut call, action).await),
        Route::Chapters(action) => (
            Private::Before,
            super::audiobooks::chapters::serve(api, &mut call, action).await,
        ),
        Route::AddLibrary => (Private::Before, add_library(api, &mut call).await),
        Route::OrderLibraries => (Private::Before, order_libraries(api, &mut call).await),
        Route::ChangeLibrary(id) => (Private::Before, change_library(api, &mut call, id).await),
        Route::RemoveLibrary(id) => (Private::Before, remove_library(api, &call.parts, id).await),
    };
    Ok(finish(private, result))
}

async fn matches<S: Services>(api: &Arc<Api<S>>, language: Language) -> Result<Response, Stop> {
    let names = api
        .db(|store| store.read(|db| Ok(S::LibraryMembers::names(db)?)))
        .await
        .map_err(|e| Stop::Reply(failure(&e)))?;
    let gone = language.pick("An earlier library", "Una biblioteca anterior");
    let found = api
        .db(move |store| store.read(|db| Ok(S::LibraryWorks::matches(db, &names, gone)?)))
        .await?;
    Ok(ok(&found))
}

#[derive(Serialize)]
struct WorkSplit {
    work: String,
}

async fn split<S: Services>(api: &Arc<Api<S>>, parts: &Parts, work: String, copy: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let now = wordperch_store::now();
    let split = api
        .db(move |store| store.write(|tx| S::LibraryWorks::split(tx, &work, &copy, now)))
        .await?;
    api.home.catalog_changed();
    Ok(ok(&WorkSplit { work: split }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkPair {
    #[serde(default)]
    same: bool,
    a: String,
    b: String,
}

async fn decide<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let pair: WorkPair = call.json(2_048, "invalid_decision").await?;
    let fits = |id: &str| (1..=128).contains(&utf16::utf16_len(id));
    if pair.a == pair.b || !fits(&pair.a) || !fits(&pair.b) {
        return Err(Stop::Fail(Error::Failure("invalid_decision")));
    }
    let now = wordperch_store::now();
    api.db(move |store| {
        store.write(|tx| {
            if pair.same {
                S::LibraryWorks::confirm(tx, &pair.a, &pair.b, now)
            } else {
                S::LibraryWorks::decide_different(tx, &pair.a, &pair.b, now)
            }
        })
    })
    .await?;
    api.home.catalog_changed();
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn reverse<S: Services>(api: &Arc<Api<S>>, parts: &Parts, a: String, b: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    api.db(move |store| store.write(|tx| S::LibraryWorks::reverse(tx, &a, &b)))
        .await?;
    api.home.catalog_changed();
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn libraries<S: Services>(api: &Arc<Api<S>>, language: Language) -> Result<Response, Stop> {
    let served = api.serves_library().await;
    let list = api
        .db(move |store| store.read(|db| Ok(S::LibraryMembers::libraries(db, served)?)))
        .await?;
    Ok(ok(&super::catalog::present(api, list, language).await))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewLibrary {
    #[serde(rename = "provider")]
    provider: String,
    #[serde(rename = "name")]
    name: String,
    #[serde(rename = "location")]
    location: String,
    #[serde(default, rename = "credential")]
    credential: Option<String>,
    #[serde(default, rename = "readerAccounts")]
    reader_accounts: bool,
}

async fn add_library<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    use wordperch_kavita_api::client::Client as _;
    sent_from_here(api, &call.parts)?;
    let input: NewLibrary = call.json(8_192, "invalid_library").await?;
    if input.provider != "kavita" && !input.provider.starts_with("wasm:") {
        return folders::add(api, &call.parts, input).await;
    }
    let invalid = || Stop::Fail(Error::Failure("invalid_library"));
    let base = S::LibrarySource::origin(&input.location, api.config.identity.allow_http).ok_or_else(invalid)?;
    let key = zeroize::Zeroizing::new(input.credential.ok_or_else(invalid)?);
    if !input.reader_accounts || key.trim().is_empty() {
        return Err(invalid());
    }
    let client = super::catalog::endpoint(api, &input.provider, &base)
        .await
        .map_err(|why| Stop::Fail(Error::Failure(why.or("invalid_library"))))?;
    let verified = client.installation(key.trim()).await.map_err(|f| Stop::Library(f.0))?;
    if !verified.administrator {
        return Err(invalid());
    }
    let mut result = change_members(api, language(&call.parts), move |tx, now| {
        S::LibraryMembers::connect(
            tx,
            &input.name,
            &base,
            &input.provider,
            verified.install_id.as_deref(),
            now,
        )?;
        Ok(())
    })
    .await?;
    *result.status_mut() = StatusCode::CREATED;
    Ok(result)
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

async fn order_libraries<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let order: LibraryOrder = call.json(65_536, "invalid_library").await?;
    change_members(api, language(&call.parts), move |tx, now| {
        S::LibraryMembers::order(tx, &order.ids, now)
    })
    .await
}

async fn change_library<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: LibraryChange = call.json(2_048, "invalid_library").await?;
    change_members(api, language(&call.parts), move |tx, now| {
        S::LibraryMembers::change(tx, &id, change.enabled, change.reader_accounts, now)
    })
    .await
}

async fn remove_library<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    change_members(api, language(parts), move |tx, now| {
        S::LibraryMembers::remove(tx, &id, now)?;
        Ok(S::Audiobooks::forget_library(tx, &id)?)
    })
    .await
}

async fn change_members<S: Services>(
    api: &Arc<Api<S>>,
    language: Language,
    change: impl FnOnce(&rusqlite::Transaction<'_>, i64) -> wordperch_store::Result<()> + Send + 'static,
) -> Result<Response, Stop> {
    let _setup = api.library_setup.lock().await;
    let served = api.serves_library().await;
    let key: Option<PathBuf> = api.config.key_file.clone();
    api.db(move |store| {
        let readable = key.is_some_and(|path| wordperch_crypto::tink::read_key(&path).is_ok());
        if readable {
            store.write(|tx| change(tx, wordperch_store::now()))
        } else {
            Err(Error::Failure("installation_key_required"))
        }
    })
    .await?;
    api.home.libraries_changed();
    api.live.changed_for_all_but(None, Change::Shelf);
    if !served
        && let Some(first) = api
            .db(|store| store.read(|db| Ok(S::LibrarySource::active(db)?)))
            .await?
    {
        let refused = |code| Stop::Fail(Error::Failure(code));
        let base = S::LibrarySource::origin(&first.origin, api.config.identity.allow_http)
            .ok_or_else(|| refused("invalid_kavita_origin"))?;
        api.kavita(&base).ok_or_else(|| refused("invalid_kavita_ca"))?;
    }
    let served = api.serves_library().await;
    let list = api
        .db(move |store| store.read(|db| Ok(S::LibraryMembers::libraries(db, served)?)))
        .await?;
    Ok(ok(&super::catalog::present(api, list, language).await))
}
