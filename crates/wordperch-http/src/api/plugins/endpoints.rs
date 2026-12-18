//! Plugins' own HTTP endpoints, `/api/v2/plugins/{id}/api/{path...}` (Kotlin `endpoint()`).
//!
//! The caller is the owner, a reader or a TV acting as its reader (D4); writes need a trusted Origin. Only a plugin
//! that may serve the caller (`gate`) is matched, by method and declared path (`matchPath`). An owner-only endpoint
//! refuses a reader with 403 `owner_required`. The plugin runs on the caller's own instance within `CALL_TIMEOUT`;
//! its status (clamped to 200..=599) and its JSON body are sent on.

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use wordperch_plugins::bindings::exports::wordperch::plugin::endpoints::Request as PluginRequest;
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Method as PluginMethod};
use wordperch_plugins::{CALL_TIMEOUT, CallError};

use super::{Plugins, Who, caller, source_text, trusted_mutation};
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::{error, private, private_json};

/// Answers a plugin endpoint.
pub(in crate::api) async fn serve(
    api: &Arc<Api>,
    plugins: &Plugins,
    call: &mut Call,
    id: String,
    segments: Vec<String>,
) -> Result<Response, Stop> {
    let method = plugin_method(&call.parts.method);
    if method != PluginMethod::Get {
        trusted_mutation(api, &call.parts)?;
    }
    let who = caller(api, &call.parts).await?;
    let gate = who.gate(plugins).await?;
    let running = plugins.host.plugin(&id).filter(|_| gate.serves(&id));
    let matched = running.as_ref().and_then(|running| {
        running.contributions().endpoints.iter().find_map(|endpoint| {
            (endpoint.method == method)
                .then(|| match_path(&endpoint.path, &segments))
                .flatten()
                .map(|parameters| (endpoint.path.clone(), endpoint.access, parameters))
        })
    });
    let (Some(running), Some((path, access, path_parameters))) = (running, matched) else {
        return Err(not_found());
    };
    if access == Access::Owner && !matches!(who, Who::Owner) {
        return Err(Stop::Reply(error(StatusCode::FORBIDDEN, "owner_required")));
    }
    let body = match method {
        PluginMethod::Post | PluginMethod::Put => Some(json_body(call).await?),
        PluginMethod::Get | PluginMethod::Delete => None,
    };
    let request = PluginRequest {
        method,
        path,
        caller: who.plugin().wit(),
        path_parameters,
        query: query(call.parts.uri.query().unwrap_or_default()),
        body,
    };
    match running.handle(&who.plugin(), request, CALL_TIMEOUT).await {
        Ok(response) => Ok(respond(&id, response.status, response.body.as_deref())),
        Err(CallError::Unavailable) => Err(not_found()),
        Err(CallError::Failed(why)) => {
            tracing::info!(target: "wordperch_plugins", "plugin {id} endpoint failed: {why}");
            Err(Stop::Reply(error(StatusCode::BAD_GATEWAY, "plugin_failed")))
        }
        Err(CallError::Timeout) => {
            // Made private before `call.error`, which adds the headers again.
            let mut reply = error(StatusCode::GATEWAY_TIMEOUT, "plugin_timeout");
            private(reply.headers_mut());
            Ok(reply)
        }
    }
}

fn not_found() -> Stop {
    Stop::Reply(error(StatusCode::NOT_FOUND, "plugin_endpoint_not_found"))
}

fn plugin_method(method: &Method) -> PluginMethod {
    match *method {
        Method::GET => PluginMethod::Get,
        Method::POST => PluginMethod::Post,
        Method::PUT => PluginMethod::Put,
        _ => PluginMethod::Delete,
    }
}

/// A POST or PUT body: any JSON, at most 1 MiB (`sourceRequest<JsonElement>`), as compact JSON text.
async fn json_body(call: &mut Call) -> Result<String, Stop> {
    let text = source_text(call, 1_048_576).await?;
    serde_json::from_str::<Value>(&text)
        .map(|value| value.to_string())
        .map_err(|_| Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_plugin_request")))
}

/// The plugin's answer: its status, and its JSON body when it gave one. A body that isn't JSON is the plugin's
/// failure, which Kotlin's typed API couldn't produce.
fn respond(id: &str, status: u16, body: Option<&str>) -> Response {
    let status = StatusCode::from_u16(status.clamp(200, 599)).unwrap_or(StatusCode::OK);
    let Some(body) = body else {
        let mut reply = status.into_response();
        private(reply.headers_mut());
        return reply;
    };
    match serde_json::from_str::<Value>(body) {
        Ok(value) => private_json(status, &value),
        Err(why) => {
            tracing::info!(target: "wordperch_plugins", "plugin {id} endpoint answered with a body that isn't JSON: {why}");
            error(StatusCode::BAD_GATEWAY, "plugin_failed")
        }
    }
}

/// Kotlin's `matchPath`: request segments against a declared path such as `notes/{id}`, the placeholders' values
/// in order.
pub(super) fn match_path(pattern: &str, segments: &[String]) -> Option<Vec<(String, String)>> {
    let parts: Vec<&str> = pattern.split('/').collect();
    if parts.len() != segments.len() {
        return None;
    }
    let mut values: Vec<(String, String)> = Vec::new();
    for (part, segment) in parts.iter().zip(segments) {
        if let Some(name) = part.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
            match values.iter_mut().find(|(key, _)| key == name) {
                Some((_, value)) => value.clone_from(segment),
                None => values.push((name.to_owned(), segment.clone())),
            }
        } else if part != segment {
            return None;
        }
    }
    Some(values)
}

/// The query as Ktor's `queryParameters` gives it: each name once, in the order first seen, with all its values,
/// percent-decoded and `+` read as a space.
pub(super) fn query(raw: &str) -> Vec<(String, Vec<String>)> {
    let decode = |text: &str| {
        percent_encoding::percent_decode_str(&text.replace('+', " "))
            .decode_utf8_lossy()
            .into_owned()
    };
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for pair in raw.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let (name, value) = (decode(name), decode(value));
        match out.iter_mut().find(|(key, _)| *key == name) {
            Some((_, values)) => values.push(value),
            None => out.push((name, vec![value])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(path: &str) -> Vec<String> {
        path.split('/').map(str::to_owned).collect()
    }

    #[test]
    fn paths_match_as_kotlins_match_path() {
        assert_eq!(
            match_path("hello/{name}", &segments("hello/Ada")),
            Some(vec![("name".into(), "Ada".into())])
        );
        assert_eq!(match_path("hello/{name}", &segments("hello")), None);
        assert_eq!(match_path("hello/{name}", &segments("bye/Ada")), None);
        assert_eq!(match_path("slow", &segments("slow")), Some(Vec::new()));
        assert_eq!(match_path("slow", &[]), None);
        assert_eq!(
            match_path("a/{x}/b/{y}", &segments("a/1/b/2")),
            Some(vec![("x".into(), "1".into()), ("y".into(), "2".into())])
        );
    }

    #[test]
    fn the_query_keeps_every_value_in_order() {
        assert_eq!(
            query("b=2&a=1&b=3&c&d=x+y%21"),
            vec![
                ("b".into(), vec!["2".into(), "3".into()]),
                ("a".into(), vec!["1".into()]),
                ("c".into(), vec![String::new()]),
                ("d".into(), vec!["x y!".into()]),
            ]
        );
        assert_eq!(query(""), Vec::<(String, Vec<String>)>::new());
    }

    #[test]
    fn a_plugins_status_is_clamped_and_its_body_sent_as_json() {
        let reply = respond("p", 99, Some(r#"{"b":1,"a":[true]}"#));
        assert_eq!(reply.status(), StatusCode::OK);
        assert_eq!(respond("p", 700, None).status(), StatusCode::from_u16(599).unwrap());
        assert_eq!(respond("p", 201, Some("not json")).status(), StatusCode::BAD_GATEWAY);
    }
}
