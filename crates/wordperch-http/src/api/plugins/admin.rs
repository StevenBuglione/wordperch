//! Admin's installed plugins (Kotlin `route("/api/v2/admin/plugins")`): the list, an upload, approval, turning a
//! plugin on or off, its settings and its removal.
//!
//! The upload is the one planned wire change (decision 7): a WebAssembly component, sent as `application/wasm` or
//! `application/octet-stream`. A JAR, as an older client sends it (`application/java-archive`, or any accepted type
//! with a body that starts `PK\x03\x04`), is refused with 422 `invalid_plugin` and a reason (R9); any other type with
//! 415 `expected_plugin_package` (Kotlin: `expected_plugin_jar`).

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value};
use wordperch_accounts::Error;
use wordperch_api::types::{PluginInfo, PluginList, PluginProblem};
use wordperch_plugins::HostError;
use wordperch_plugins::package::InvalidPlugin;

use super::{Plugins, owner_only, source_owner, source_request};
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{error, failure, internal, private, private_json, query};

/// `MAX_UPLOAD`: 64 MiB.
const MAX_UPLOAD: usize = 64 * 1024 * 1024;
/// What a JAR is answered with (R9).
pub(super) const JAVA: &str = "Java plugins no longer run here. Install this plugin's WebAssembly version.";

/// `GET /admin/plugins`. `retainedAfterUnload` was Kotlin's class-loader leak list; a component leaves none.
pub(super) async fn list(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    owner_only(api, parts).await?;
    let host = plugins.host.clone();
    let listed = tokio::task::spawn_blocking(move || host.list())
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the plugin list failed")))?
        .map_err(host_failure)?;
    Ok(private_json(
        StatusCode::OK,
        &PluginList {
            plugins: listed,
            retained_after_unload: Vec::new(),
        },
    ))
}

/// The media types an upload may carry. `application/java-archive` is read only to refuse it with a reason.
fn package_type(parts: &Parts) -> Option<bool> {
    let media = parts.headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    let media = media.split(';').next()?.trim().to_ascii_lowercase();
    match media.as_str() {
        "application/wasm" | "application/octet-stream" => Some(false),
        "application/java-archive" => Some(true),
        _ => None,
    }
}

/// `POST /admin/plugins`.
pub(super) async fn install(api: &Arc<Api>, plugins: &Plugins, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let Some(java) = package_type(&call.parts) else {
        return Err(Stop::Reply(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "expected_plugin_package",
        )));
    };
    let bytes = match to_bytes(std::mem::replace(&mut call.body, Body::empty()), MAX_UPLOAD + 1).await {
        Ok(bytes) if bytes.len() <= MAX_UPLOAD => bytes,
        _ => return Err(Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large"))),
    };
    if java || bytes.starts_with(b"PK\x03\x04") {
        return Ok(invalid(JAVA));
    }
    match plugins.host.install(Arc::from(bytes.to_vec())).await {
        Ok(installed) => Ok(private_json(StatusCode::CREATED, &installed)),
        Err(HostError::Package(InvalidPlugin(reason)) | HostError::Invalid(reason)) => Ok(invalid(&reason)),
        Err(other) => Err(host_failure(other)),
    }
}

/// 422 `invalid_plugin` with the host's reason, private.
fn invalid(reason: &str) -> Response {
    private_json(
        StatusCode::UNPROCESSABLE_ENTITY,
        &PluginProblem {
            code: "invalid_plugin".into(),
            detail: reason.to_owned(),
        },
    )
}

/// `Approval`, read as strictly as Kotlin's `Json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    permissions: Vec<String>,
}

/// `POST /admin/plugins/{id}/approve`: exactly the permissions the installed version asks for.
pub(super) async fn approve(api: &Arc<Api>, plugins: &Plugins, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let approval: Approval = source_request(call, "invalid_plugin_request", 2048).await?;
    admin(plugins.host.approve(&id, &approval.permissions).await)
}

/// `POST /admin/plugins/{id}/enable` and `…/disable`.
pub(super) async fn enable(
    api: &Arc<Api>,
    plugins: &Plugins,
    parts: &Parts,
    id: String,
    on: bool,
) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    admin(plugins.host.set_enabled(&id, on).await)
}

/// `SettingsChange`, read as strictly as Kotlin's `Json`: every value a string, in the order sent.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsChange {
    values: Map<String, Value>,
}

/// `PUT /admin/plugins/{id}/settings`.
pub(super) async fn settings(api: &Arc<Api>, plugins: &Plugins, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    let change: SettingsChange = source_request(call, "invalid_plugin_request", 32_768).await?;
    let values = change
        .values
        .into_iter()
        .map(|(key, value)| match value {
            Value::String(value) => Ok((key, value)),
            _ => Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_plugin_request"))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    admin(plugins.host.configure(&id, &values).await)
}

/// `DELETE /admin/plugins/{id}?deleteData=true`: what the plugin kept, and readers' choices, stay unless the owner
/// asks to delete them.
pub(super) async fn uninstall(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    let delete = query(&parts.uri, "deleteData").is_some_and(|value| value == "true");
    let removed = plugins.host.uninstall(&id, !delete).await.map_err(host_failure)?;
    let mut reply = if removed {
        let registries = plugins.registries.clone();
        super::blocking(move || registries.uninstalled(&id, delete)).await?;
        StatusCode::NO_CONTENT.into_response()
    } else {
        // Made private before `call.error`, which adds the headers again.
        error(StatusCode::NOT_FOUND, "plugin_not_found")
    };
    private(reply.headers_mut());
    Ok(reply)
}

/// Kotlin's `admin { }`: the plugin as it is now, 404 `plugin_not_found`, or 422 `invalid_plugin_request` with the
/// reason.
fn admin(result: Result<PluginInfo, HostError>) -> Result<Response, Stop> {
    match result {
        Ok(info) => Ok(private_json(StatusCode::OK, &info)),
        Err(HostError::NotFound) => Err(Stop::Reply(error(StatusCode::NOT_FOUND, "plugin_not_found"))),
        Err(HostError::Invalid(reason) | HostError::Package(InvalidPlugin(reason))) => Ok(private_json(
            StatusCode::UNPROCESSABLE_ENTITY,
            &PluginProblem {
                code: "invalid_plugin_request".into(),
                detail: reason,
            },
        )),
        Err(other) => Err(host_failure(other)),
    }
}

/// A host failure Kotlin's `StatusPages` would answer: the database (503 `storage_unavailable`) or the folder (500).
fn host_failure(error: HostError) -> Stop {
    match error {
        HostError::Store(store) => Stop::Reply(failure(&Error::Store(store))),
        other => {
            tracing::warn!(error = %other, "a plugin operation failed");
            Stop::Reply(internal(&other.to_string()))
        }
    }
}
