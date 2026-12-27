use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value};
use wordperch_contract::types::{PluginDeveloperChange, PluginInfo, PluginList, PluginProblem};
use wordperch_core::language::Language;
use wordperch_plugins_api::host::{Host as _, HostError, InvalidPlugin};
use wordperch_plugins_api::registry::Registries as _;
use wordperch_store::Error;

use super::{Plugins, source_request};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, sent_from_here};
use crate::api::people::agreeing::{self, Word};
use crate::api::support::{error, failure, internal, language, private, private_json, query};

const MAX_UPLOAD: usize = 64 * 1024 * 1024;
pub(super) const JAVA: &str = "Java plugins no longer run here. Install this plugin's WebAssembly version.";

pub(super) async fn list<S: Services>(plugins: &Plugins<S>, language: Language) -> Result<Response, Stop> {
    listed(plugins, language).await
}

async fn listed<S: Services>(plugins: &Plugins<S>, language: Language) -> Result<Response, Stop> {
    let host = plugins.host.clone();
    let (listed, developer) = tokio::task::spawn_blocking(move || Ok((host.list_in(language)?, host.developer()?)))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the plugin list failed")))?
        .map_err(host_failure)?;
    Ok(private_json(
        StatusCode::OK,
        &PluginList {
            plugins: listed,
            retained_after_unload: Vec::new(),
            developer: Some(developer),
        },
    ))
}

pub(super) async fn developer<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: PluginDeveloperChange = source_request(call, "invalid_plugin_request", 256).await?;
    plugins.host.set_developer(change.on).await.map_err(host_failure)?;
    listed(plugins, language(&call.parts)).await
}

fn package_type(parts: &Parts) -> Option<bool> {
    let media = parts.headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    let media = media.split(';').next()?.trim().to_ascii_lowercase();
    match media.as_str() {
        "application/wasm" | "application/octet-stream" => Some(false),
        "application/java-archive" => Some(true),
        _ => None,
    }
}

pub(super) async fn install<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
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

fn invalid(reason: &str) -> Response {
    private_json(
        StatusCode::UNPROCESSABLE_ENTITY,
        &PluginProblem {
            code: "invalid_plugin".into(),
            detail: reason.to_owned(),
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    permissions: Vec<String>,
}

pub(super) async fn approve<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let approval: Approval = source_request(call, "invalid_plugin_request", 2048).await?;
    let approved = plugins.host.approve(&id, &approval.permissions).await;
    if approved.is_ok() {
        Box::pin(agreeing::choose(api, &id, Word::AllItAsks)).await?;
    }
    admin(approved)
}

pub(super) async fn enable<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
    id: String,
    on: bool,
) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let changed = plugins.host.set_enabled(&id, on).await;
    if on && changed.is_ok() {
        Box::pin(agreeing::choose(api, &id, Word::PluginOn)).await?;
    }
    admin(changed)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsChange {
    values: Map<String, Value>,
}

pub(super) async fn settings<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: SettingsChange = source_request(call, "invalid_plugin_request", 32_768).await?;
    let values = change
        .values
        .into_iter()
        .map(|(key, value)| match value {
            Value::String(value) => Ok((key, value)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_plugin_request")))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    admin(plugins.host.configure(&id, &values).await)
}

pub(super) async fn uninstall<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
    id: String,
) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let delete = query(&parts.uri, "deleteData").is_some_and(|value| value == "true");
    let removed = plugins.host.uninstall(&id, !delete).await.map_err(host_failure)?;
    let mut reply = if removed {
        let registries = plugins.registries.clone();
        super::blocking(move || registries.uninstalled(&id, delete)).await?;
        StatusCode::NO_CONTENT.into_response()
    } else {
        error(StatusCode::NOT_FOUND, "plugin_not_found")
    };
    private(reply.headers_mut());
    Ok(reply)
}

fn admin(result: Result<PluginInfo, HostError<Error>>) -> Result<Response, Stop> {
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

pub(in crate::api) fn host_failure(error: HostError<Error>) -> Stop {
    match error {
        HostError::Store(store) => Stop::Reply(failure(&store)),
        other @ (HostError::NotFound | HostError::Invalid(_) | HostError::Package(_) | HostError::Io(_)) => {
            tracing::warn!(error = %other, "a plugin operation failed");
            Stop::Reply(internal(&other.to_string()))
        }
    }
}
