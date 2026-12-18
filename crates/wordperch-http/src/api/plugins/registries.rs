//! The owner's signed plugin registries (#95) and readers' choices of registry plugins (Kotlin
//! `route("/api/v2/admin/plugin-registries")` and `route("/api/v2/me/plugins")`), over slice 3's
//! [`Registries`](wordperch_plugins::registry::Registries).
//!
//! Every refusal is Kotlin's `RegistryFailure`: its status with `{"code","detail"}`, private.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use wordperch_accounts::Error;
use wordperch_plugins::registry::wire::{InstallRequest, ReaderPluginChange, RegistryInput};
use wordperch_plugins::registry::{self, Failure};

use super::{Plugins, READER_COOKIE, blocking, owner_only, source_owner, source_request, trusted_mutation};
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{cookie, error, failure, private, private_json};

/// A registry refusal as Kotlin's `registry { }` answers it; the database as `StatusPages` does.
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

/// `GET /admin/plugin-registries`.
pub(super) async fn list(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    owner_only(api, parts).await?;
    let registries = plugins.registries.clone();
    let list = blocking(move || registries.registries()).await?;
    Ok(answer(StatusCode::OK, &list))
}

/// `POST /admin/plugin-registries`.
pub(super) async fn add(api: &Arc<Api>, plugins: &Plugins, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let input: RegistryInput = source_request(call, "invalid_registry", 16_384).await?;
    let registries = plugins.registries.clone();
    let added = blocking(move || registries.add(&input)).await?;
    Ok(answer(StatusCode::CREATED, &added))
}

/// `DELETE /admin/plugin-registries/{registry}`: plugins installed from it keep running.
pub(super) async fn remove(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    let registries = plugins.registries.clone();
    let removed = blocking(move || registries.remove(&id)).await?;
    if removed {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        private(reply.headers_mut());
        return Ok(reply);
    }
    // Made private before `call.error`, which adds the headers again.
    let mut reply = error(StatusCode::NOT_FOUND, "registry_not_found");
    private(reply.headers_mut());
    Ok(reply)
}

/// `GET /admin/plugin-registries/{registry}/listing`.
pub(super) async fn listing(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, id: String) -> Result<Response, Stop> {
    owner_only(api, parts).await?;
    let listing = plugins.registries.listing(&id, &plugins.host).await.map_err(refused)?;
    Ok(answer(StatusCode::OK, &listing))
}

/// `POST /admin/plugin-registries/{registry}/install`: installs and approves the listed version.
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

/// Kotlin's `signedInReader`: the reader's own session (not a TV's, not the owner's), else 401 `sign_in_required`.
async fn signed_in_reader(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let served = api.library_served().await.ok_or(Stop::Forward)?;
    let Some(token) = token.filter(|_| served) else {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    };
    if token.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX) {
        return Err(Stop::Forward);
    }
    Ok(crate::api::catalog::reader(api, Some(token), false).await?.grant.id)
}

/// `GET /me/plugins`: the registry plugins the owner approved, with whether this reader turned each on.
pub(super) async fn mine(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    let reader = signed_in_reader(api, parts).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let listed = blocking(move || registries.for_reader(&reader, &host)).await?;
    Ok(answer(StatusCode::OK, &listed))
}

/// `PUT /me/plugins/{id}`.
pub(super) async fn choose(api: &Arc<Api>, plugins: &Plugins, call: &mut Call, id: String) -> Result<Response, Stop> {
    trusted_mutation(api, &call.parts)?;
    let reader = signed_in_reader(api, &call.parts).await?;
    let change: ReaderPluginChange = source_request(call, "invalid_plugin_request", 2048).await?;
    let (registries, host) = (plugins.registries.clone(), plugins.host.clone());
    let chosen = blocking(move || registries.choose(&reader, &id, change.on, &host)).await?;
    Ok(answer(StatusCode::OK, &chosen))
}
