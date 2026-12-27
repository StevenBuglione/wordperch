use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use wordperch_core::language::Language;
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::registry::wire::{InstallRequest, ReaderPluginChange, RegistryInput};
use wordperch_plugins_api::registry::{self, Failure, Registries as _};
use wordperch_store::Error;

use super::admin::host_failure;
use super::refusal::refusal;
use super::{Plugins, READER_COOKIE, blocking, cookie_reader, source_request};
use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::{Call, Stop, sent_from_here};
use crate::api::people::agreeing::{self, Word};
use crate::api::support::{cookie, error, failure, private, private_json};

pub(in crate::api) fn refused(error: registry::Error<Error>) -> Stop {
    match error {
        registry::Error::Refused(Failure { code, status, detail }) => Stop::Reply(refusal(
            StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code,
            &detail,
        )),
        registry::Error::Store(store) => Stop::Reply(failure(&store)),
    }
}

fn answer<T: Serialize>(status: StatusCode, value: &T) -> Response {
    private_json(status, value)
}

pub(super) async fn list<S: Services>(plugins: &Plugins<S>) -> Result<Response, Stop> {
    let registries = plugins.registries.clone();
    let list = blocking(move || registries.registries()).await?;
    Ok(answer(StatusCode::OK, &list))
}

pub(super) async fn add<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let input: RegistryInput = source_request(call, "invalid_registry", 65_536).await?;
    let registries = plugins.registries.clone();
    let added = blocking(move || registries.add(&input)).await?;
    Ok(answer(StatusCode::CREATED, &added))
}

pub(super) async fn access<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let input = if call.parts.method == axum::http::Method::PUT {
        Some(source_request(call, "invalid_registry_access", 49_152).await?)
    } else {
        None
    };
    let registries = plugins.registries.clone();
    blocking(move || registries.change_access(&id, input.as_ref())).await?;
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    Ok(reply)
}

pub(super) async fn remove<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let registries = plugins.registries.clone();
    let removed = blocking(move || registries.remove(&id)).await?;
    if removed {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        private(reply.headers_mut());
        return Ok(reply);
    }
    let mut reply = error(StatusCode::NOT_FOUND, "registry_not_found");
    private(reply.headers_mut());
    Ok(reply)
}

pub(super) async fn listing<S: Services>(
    plugins: &Plugins<S>,
    id: String,
    language: Language,
) -> Result<Response, Stop> {
    let listing = plugins
        .registries
        .listing(&id, &plugins.host, language)
        .await
        .map_err(refused)?;
    Ok(answer(StatusCode::OK, &listing))
}

pub(super) async fn install<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let request: InstallRequest = source_request(call, "invalid_plugin_request", 16_384).await?;
    let held = plugins.host.list().map_err(host_failure)?;
    let installed = plugins
        .registries
        .install(&id, &request, &plugins.host)
        .await
        .map_err(refused)?;
    if held.iter().all(|one| one.id != installed.id) {
        Box::pin(agreeing::choose(api, &installed.id, Word::AllItAsks)).await?;
    }
    Ok(answer(StatusCode::CREATED, &installed))
}

async fn signed_in_reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    let token = cookie(&parts.headers, READER_COOKIE).map(|t| Token::of(parts, t.to_owned()));
    let served = api.serves_books().await;
    let Some(token) = token.filter(|_| served) else {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    };
    Ok(cookie_reader(api, Some(token)).await?.grant.id)
}

pub(super) async fn mine<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
) -> Result<Response, Stop> {
    let reader = signed_in_reader(api, parts).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let listed = blocking(move || registries.for_reader(&reader, &host)).await?;
    Ok(answer(StatusCode::OK, &listed))
}

pub(super) async fn choose<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let reader = signed_in_reader(api, &call.parts).await?;
    let change: ReaderPluginChange = source_request(call, "invalid_plugin_request", 2048).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let chosen = blocking(move || registries.choose(&reader, &id, change.on, &host)).await?;
    Ok(answer(StatusCode::OK, &chosen))
}
