//! The WebAssembly twin of `plugins/testing/boundary-lab` (#269, limits from #106). It holds only `network:127.0.0.1`,
//! tries what it may not do, and reports each outcome in `GET probe/{port}` under the JAR's names: the status an
//! allowed request got, or the class of the exception Kotlin's plugin context threw. `GET owner` is the owner's.
//!
//! What can't be tried in a component is judged instead, with the same answer:
//!
//! - A metadata source needs `library:read`. The JAR offers one and catches the refusal; the Rust host would not start
//!   a plugin listing a refused contribution, so this one checks it against its own `plugin.json` (the owner approves
//!   exactly those permissions) with the server's rules and leaves it out.
//! - Storage needs `storage`. An import the owner didn't grant traps in a component, which would fail the whole call,
//!   so this one doesn't call it without the permission.
//!
//! HTTP refusals come back as `http-error`s and are named as Kotlin's exceptions: an ungranted host is
//! `PermissionDenied`, any other refused request (not https, credentials, too large to send) is
//! `IllegalArgumentException`, and an answer over 4 MiB is `IllegalStateException`.

use serde_json::{Map, Value};
use wordperch_plugin::manifest::{self, Manifest};
use wordperch_plugin::{
    Access, Contributions, HttpError, HttpResult, Plugin, Request, Response, Router, contribution_problems, http,
    storage,
};

#[derive(Default)]
struct BoundaryLab;

fn manifest() -> Result<Manifest, String> {
    Manifest::parse(include_str!("../plugin.json"))
}

/// The metadata source the JAR tries to add without `library:read`.
fn metadata_source() -> Contributions {
    Contributions::default().metadata_source("lab", "Lab")
}

/// The JAR's name for what became of a request.
fn outcome(result: Result<HttpResult, HttpError>) -> String {
    match result {
        Ok(answer) => format!("status {}", answer.status),
        Err(HttpError::Refused(reason)) if reason.starts_with("The owner has not granted") => "PermissionDenied".into(),
        Err(HttpError::Refused(_)) => "IllegalArgumentException".into(),
        Err(HttpError::Failed(reason)) if reason == "The response is larger than 4 MiB." => {
            "IllegalStateException".into()
        }
        Err(HttpError::Failed(reason)) if reason == "The host could not be reached." => "ConnectException".into(),
        Err(HttpError::Failed(_)) => "IOException".into(),
        Err(HttpError::Timeout) => "HttpTimeoutException".into(),
    }
}

fn probe(_: &BoundaryLab, request: &Request) -> Result<Response, String> {
    let manifest = manifest()?;
    let port = request.param("port").unwrap_or_default();
    let base = format!("http://127.0.0.1:{port}");
    let metadata = if contribution_problems(&manifest, &metadata_source()).is_empty() {
        "contributed".to_owned()
    } else {
        "PermissionDenied".to_owned()
    };
    let storage = if manifest.asks(manifest::STORAGE) {
        storage::get("anything");
        "status 0".to_owned()
    } else {
        "PermissionDenied".to_owned()
    };
    let large = "x".repeat(1024 * 1024 + 1);
    let seen = [
        ("metadata", metadata),
        ("storage", storage),
        ("allowed", outcome(http::get(&format!("{base}/ok"), &[]))),
        ("plainHttpElsewhere", outcome(http::get("http://books.example/", &[]))),
        ("unlistedHost", outcome(http::get("https://books.example/", &[]))),
        (
            "localhostByName",
            outcome(http::get(&format!("http://localhost:{port}/ok"), &[])),
        ),
        (
            "credentials",
            outcome(http::get(&format!("http://user:secret@127.0.0.1:{port}/ok"), &[])),
        ),
        ("redirect", outcome(http::get(&format!("{base}/redirect"), &[]))),
        ("largeAnswer", outcome(http::get(&format!("{base}/large"), &[]))),
        (
            "largeRequest",
            outcome(http::post(&format!("{base}/ok"), &large, "application/json", &[])),
        ),
    ];
    let body: Map<String, Value> = seen
        .into_iter()
        .map(|(k, v)| (k.to_owned(), Value::String(v)))
        .collect();
    Ok(Response::ok(&body))
}

impl BoundaryLab {
    fn routes() -> Router<Self> {
        Router::new()
            .get("probe/{port}", Access::Reader, probe)
            .get("owner", Access::Owner, |_, _| Ok(Response::ok("for the owner")))
    }
}

impl Plugin for BoundaryLab {
    fn start(&self) -> Result<Contributions, String> {
        let manifest = manifest()?;
        let mut contributions = Contributions::default();
        if contribution_problems(&manifest, &metadata_source()).is_empty() {
            contributions = metadata_source();
        }
        Ok(contributions.routes(&Self::routes()))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }
}

wordperch_plugin::export!(BoundaryLab);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{CallError, TestHost};
    use wordperch_plugin::{Caller, Method};

    use super::BoundaryLab;

    /// What a production server answers: plain http is refused even to 127.0.0.1, so nothing is sent. Kotlin's server
    /// outside its tests answers the same.
    #[test]
    fn on_a_server_without_test_loopback_every_request_is_refused_before_it_is_sent() {
        let host = TestHost::<BoundaryLab>::new(include_str!("../plugin.json"));
        assert!(host.start().unwrap().metadata_sources.is_empty());
        let answer = host.call(&Caller::reader("r1"), Method::Get, "probe/9").unwrap();
        assert_eq!(
            answer.body.as_deref(),
            Some(concat!(
                r#"{"metadata":"PermissionDenied","storage":"PermissionDenied","allowed":"IllegalArgumentException","#,
                r#""plainHttpElsewhere":"IllegalArgumentException","unlistedHost":"PermissionDenied","#,
                r#""localhostByName":"IllegalArgumentException","credentials":"IllegalArgumentException","#,
                r#""redirect":"IllegalArgumentException","largeAnswer":"IllegalArgumentException","#,
                r#""largeRequest":"IllegalArgumentException"}"#
            ))
        );
        assert!(host.sent().is_empty());
        assert_eq!(
            host.call(&Caller::reader("r1"), Method::Get, "owner"),
            Err(CallError::OwnerRequired)
        );
        let owner = host.call(&Caller::owner(), Method::Get, "owner").unwrap();
        assert_eq!(owner.body.as_deref(), Some(r#""for the owner""#));
    }
}
