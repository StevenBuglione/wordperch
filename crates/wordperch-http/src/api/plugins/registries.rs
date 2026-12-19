use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use wordperch_accounts::Error;
use wordperch_plugins::registry::wire::{InstallRequest, ReaderPluginChange, RegistryInput};
use wordperch_plugins::registry::{self, Failure};

use super::{
    Plugins, READER_COOKIE, blocking, cookie_reader, owner_only, source_owner, source_request, trusted_mutation,
};
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{cookie, error, failure, private, private_json};

pub(super) fn refused(error: registry::Error) -> Stop {
    match error {
        registry::Error::Refused(Failure { code, status, detail }) => Stop::Reply(private_json(
            StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            &serde_json::json!({ "code": code, "detail": detail }),
        )),
        registry::Error::Store(store) => Stop::Reply(failure(&Error::Store(store))),
    }
}

fn answer<T: Serialize>(status: StatusCode, value: &T) -> Response {
    private_json(status, value)
}

pub(super) async fn list(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    owner_only(api, parts).await?;
    let registries = plugins.registries.clone();
    let list = blocking(move || registries.registries()).await?;
    Ok(answer(StatusCode::OK, &list))
}

pub(super) async fn add(api: &Arc<Api>, plugins: &Plugins, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let input: RegistryInput = source_request(call, "invalid_registry", 16_384).await?;
    let registries = plugins.registries.clone();
    let added = blocking(move || registries.add(&input)).await?;
    Ok(answer(StatusCode::CREATED, &added))
}

pub(super) async fn remove(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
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

pub(super) async fn listing(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, id: String) -> Result<Response, Stop> {
    owner_only(api, parts).await?;
    let listing = plugins.registries.listing(&id, &plugins.host).await.map_err(refused)?;
    Ok(answer(StatusCode::OK, &listing))
}

pub(super) async fn install(api: &Arc<Api>, plugins: &Plugins, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let request: InstallRequest = source_request(call, "invalid_plugin_request", 16_384).await?;
    let installed = plugins
        .registries
        .install(&id, &request, &plugins.host)
        .await
        .map_err(refused)?;
    Ok(answer(StatusCode::CREATED, &installed))
}

async fn signed_in_reader(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let served = api.serves_library().await;
    let Some(token) = token.filter(|_| served) else {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    };
    Ok(cookie_reader(api, Some(token)).await?.grant.id)
}

pub(super) async fn mine(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    let reader = signed_in_reader(api, parts).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let listed = blocking(move || registries.for_reader(&reader, &host)).await?;
    Ok(answer(StatusCode::OK, &listed))
}

pub(super) async fn choose(api: &Arc<Api>, plugins: &Plugins, call: &mut Call, id: String) -> Result<Response, Stop> {
    trusted_mutation(api, &call.parts)?;
    let reader = signed_in_reader(api, &call.parts).await?;
    let change: ReaderPluginChange = source_request(call, "invalid_plugin_request", 2048).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let chosen = blocking(move || registries.choose(&reader, &id, change.on, &host)).await?;
    Ok(answer(StatusCode::OK, &chosen))
}
