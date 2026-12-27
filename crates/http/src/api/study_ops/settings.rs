use std::sync::Arc;
use wordperch_intelligence_api::study::settings::SettingsCalls as _;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::routes::AccountRoute as _;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::Value;
use wordperch_intelligence_api::catalog::ModelOption;
use wordperch_intelligence_api::study::settings::Change;
use wordperch_providers_api::AccountStatus;

use wordperch_store::Error;

use super::{Api, Call, Private, Stop, act, early, json, private, reader, token, trusted, untrusted};
use crate::Ports;
use crate::Services;
use crate::api::book::with_book;
use crate::api::reading::param;

fn expected(parts: &Parts) -> Option<Vec<u8>> {
    parts.headers.get("X-WordPerch-Reader").map(|v| v.as_bytes().to_vec())
}

fn answer(state: &Value) -> Response {
    let mut reply = json(StatusCode::OK, state);
    private(reply.headers_mut());
    reply
}

async fn options<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<ModelOption>, Stop> {
    let routes = crate::api::running::routes_for(api, reader).await?;
    let states = futures_util::future::join_all(routes.iter().map(|route| async move {
        match route.connections().status(reader).await {
            Ok(AccountStatus::Connected) => "connected",
            Ok(_) => "needs_sign_in",
            Err(_) => "offline",
        }
    }))
    .await;
    Ok(routes
        .iter()
        .zip(states)
        .map(|(route, state)| {
            let option = route.option(state);
            let named = route.provider(reader, &option.label).model;
            ModelOption {
                label: named.unwrap_or(option.label),
                ..option
            }
        })
        .collect())
}

async fn intelligence_state<S: Services>(
    api: &Arc<Api<S>>,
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
            S::AiStudySettings::update(db, &g.id, change, &models, now)?;
        }
        S::AiStudySettings::state::<Ports<S>>(db, &g.id, display, book.as_deref(), &models, now)
    })
    .await?;
    Ok(answer(&state))
}

pub(super) async fn show<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> (Private, Result<Response, Stop>) {
    let shown = async {
        early(token(api, parts, false).await)?;
        let book = param(parts, "book");
        intelligence_state(api, parts, display, book, None).await
    };
    (Private::Before, shown.await)
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    let changed = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        early(token(api, &call.parts, false).await)?;
        let change: Change = call.json(4096, "invalid_preferences").await?;
        if change.settings.tasks.values().any(|v| !v.is_string()) {
            return Err(Stop::Reply(crate::api::support::error(
                StatusCode::BAD_REQUEST,
                "invalid_preferences",
            )));
        }
        let looks = change.settings.look_for_books;
        let state = intelligence_state(api, &call.parts, false, None, Some(change)).await?;
        if looks == Some(true) {
            api.adding.ai_agreed();
        }
        Ok(state)
    };
    (Private::Before, changed.await)
}
