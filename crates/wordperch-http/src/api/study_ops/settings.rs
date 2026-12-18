//! `GET`/`PATCH /me/intelligence` and `GET /display/intelligence` (Kotlin `Library.intelligence`): the reader's model
//! settings and totals, their accounts as each provider says it is connected, and a change to them for the revision the
//! reader saw.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::Value;
use wordperch_accounts::Error;
use wordperch_intelligence::catalog::ModelOption;
use wordperch_intelligence::providers::AccountStatus;
use wordperch_intelligence::study::settings::{self as intelligence, Change};

use super::{Api, Call, Private, Stop, act, early, json, private, reader, token, trusted, untrusted};
use crate::api::book::with_book;
use crate::api::edition::permitted;
use crate::api::reading::param;

/// The reader the device expects (`X-WordPerch-Reader`), when it names one.
fn expected(parts: &Parts) -> Option<Vec<u8>> {
    parts.headers.get("X-WordPerch-Reader").map(|v| v.as_bytes().to_vec())
}

fn answer(state: &Value) -> Response {
    let mut reply = json(StatusCode::OK, state);
    private(reply.headers_mut());
    reply
}

/// The reader's accounts as options, each as connected as its provider says (asking never sends book text).
async fn options(api: &Arc<Api>, reader: &str) -> Result<Vec<ModelOption>, Stop> {
    let routes = crate::api::running::routes_for(api, reader).await?;
    let states = futures_util::future::join_all(routes.iter().map(|route| async move {
        match route.connections().status(reader).await {
            Ok(AccountStatus::Connected) => "connected",
            Ok(_) => "needs_sign_in",
            Err(_) => "offline",
        }
    }))
    .await;
    Ok(routes.iter().zip(states).map(|(r, state)| r.option(state)).collect())
}

/// `library.intelligence(…)` once the route has the reader's cookie: the reader, the device's expectation, the
/// book, then the settings read (or changed and read) in one go.
async fn intelligence_state(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    book: Option<String>,
    change: Option<Change>,
) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let who = reader(api, token.clone(), display).await?;
    if !display && expected(parts).is_some_and(|e| e != who.grant.id.as_bytes()) {
        return Err(Stop::Fail(Error::Failure("checkpoint_reader_changed")));
    }
    if let Some(book) = &book {
        with_book(api, &who, book).await?;
    }
    let models = options(api, &who.grant.id).await?;
    let id = who.grant.id.clone();
    let state = act(api, token, display, change.is_some(), move |db, g, now| {
        if g.id != id {
            return Err(Error::Failure("sign_in_required"));
        }
        if let Some(change) = &change {
            intelligence::update(db, &g.id, change, &models, now)?;
        }
        intelligence::state(db, &g.id, display, book.as_deref(), &models, now)
    })
    .await?;
    Ok(answer(&state))
}

/// `GET /me/intelligence` and `GET /display/intelligence`: the library is checked before the reply is private.
pub(super) async fn show(api: &Arc<Api>, parts: &Parts, display: bool) -> (Private, Result<Response, Stop>) {
    let shown = async {
        early(token(api, parts, false).await)?;
        let book = param(parts, "book");
        intelligence_state(api, parts, display, book, None).await
    };
    (Private::Before, shown.await)
}

/// `PATCH /me/intelligence`: trusted, the library, then the change, all before the reply is private.
pub(super) async fn change(api: &Arc<Api>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    let changed = async {
        permitted(api, &call.parts, |p| p.intelligence).await?;
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        early(token(api, &call.parts, false).await)?;
        let change: Change = call.json(4096, "invalid_preferences").await?;
        if change.settings.tasks.values().any(|v| !v.is_string()) {
            // Kotlin reads a task's model as a string: anything else fails its reader.
            return Err(Stop::Reply(crate::api::support::error(
                axum::http::StatusCode::BAD_REQUEST,
                "invalid_preferences",
            )));
        }
        intelligence_state(api, &call.parts, false, None, Some(change)).await
    };
    (Private::Before, changed.await)
}
