//! WordPerch's HTTP front door.
//!
//! Until the switchover, the Rust server answers the requests it implements and passes every other request,
//! streams and WebSockets included, unchanged to the Kotlin server it runs as a child (see
//! `docs/v2.0/platform/rust-server.md`). The rule for each request is simple and conservative: Rust answers only
//! what it can answer exactly as Kotlin would, and anything else goes to Kotlin, which then answers as it always
//! has. So a request with an `Authorization` header goes to Kotlin, whose API-key check runs on every path, unless
//! it is OPDS under `{base}/opds` with a single `Basic` header, or `{base}/mcp` with a single agent or chat-turn
//! token (`Bearer wpa_…`, `Bearer wpt_…`): that check reads `wpk_` keys only, and an agent token or a
//! reading-app password is checked by Rust as Kotlin checks it ([`api`]). A plugin route Rust answers with any
//! `Authorization`, checking a `wpk_` key there as Kotlin does, since Kotlin serves no plugin route while Rust runs
//! plugins. A reader file whose type Rust hasn't been
//! checked against goes to Kotlin too.
//!
//! `/internal/` paths are Kotlin's hooks for this process alone and are never passed on.
//!
//! What Rust answers in milestone M3:
//! - `GET /health/live`;
//! - `GET {base}/api/v2/release` and `GET {base}/release-notes`;
//! - `GET {base}/reader/...` for files that exist, with Kotlin's types, caching, ETags and precompressed files.
//!
//! From milestone M4, the account routes in [`api`] when [`FrontDoor::api`] is set: setup and the owner's claim,
//! `/me`, signing out and capabilities, display pairing, API keys, and OpenID Connect sign-in with the owner's sign-in
//! settings and the one-minute provider round. They read and write the shared database once Kotlin has opened it.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod api;
mod proxy;
mod reader;
mod release;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

pub use proxy::Upstream;
pub use release::Release;
pub use wordperch_intelligence::settings::AiOptions;
pub use wordperch_notify::automations::Options as AutomationOptions;
pub use wordperch_notify::sender::{Options as PushOptions, round_every as push_round_every};

/// What the front door needs to answer.
#[derive(Debug)]
pub struct FrontDoor {
    /// `WORDPERCH_BASE_PATH`: empty, or a path such as `/wordperch` that every route but health sits under.
    pub base: String,
    /// `WORDPERCH_WEB_DIR`: the built web reader.
    pub web: PathBuf,
    pub release: Release,
    pub upstream: Upstream,
    /// The account routes Rust answers, or `None` to pass them all to Kotlin.
    pub api: Option<api::ApiConfig>,
    /// A loopback listener for Kotlin's calls to Rust (`/internal/prepare`), served while Rust answers its routes.
    pub internal: Option<std::net::TcpListener>,
    /// What the front door did for Intelligence before its Kotlin child started ([`api::Startup::before_kotlin`]).
    pub startup: api::Startup,
}

/// The front door as an axum router: one handler that answers or passes on every request.
pub fn router(front: FrontDoor) -> Router {
    serving(front).0
}

/// What the front door runs beside its routes, to stop when the server stops.
#[derive(Debug)]
pub struct Closer(Option<Arc<api::Api>>);

impl Closer {
    /// Stops the plugin host, if the front door runs one (Kotlin's `host.close()` on shutdown), within ten seconds.
    pub async fn close(self) {
        if let Some(api) = self.0 {
            api.close_plugins().await;
        }
    }
}

/// [`router`], with the [`Closer`] the server calls once it has stopped taking requests.
pub fn serving(front: FrontDoor) -> (Router, Closer) {
    let state = Arc::new(Shared {
        reader: reader::Reader::new(front.web),
        api: front.api.map(|config| {
            let api = Arc::new(api::Api::new(
                config,
                front.base.clone(),
                front.upstream.clone(),
                front.startup,
            ));
            api.start();
            if let (Some(listener), Some(internal)) = (front.internal, api.internal()) {
                serve_internal(listener, internal);
            }
            api
        }),
        base: front.base,
        release: front.release,
        upstream: front.upstream,
    });
    let closer = Closer(state.api.clone());
    (Router::new().fallback(serve).with_state(state), closer)
}

#[derive(Debug)]
struct Shared {
    base: String,
    release: Release,
    reader: reader::Reader,
    upstream: Upstream,
    api: Option<Arc<api::Api>>,
}

/// Serves Kotlin's calls to Rust on their own loopback listener, never the public one.
fn serve_internal(listener: std::net::TcpListener, router: Router) {
    tokio::spawn(async move {
        let listener = listener
            .set_nonblocking(true)
            .and_then(|()| tokio::net::TcpListener::from_std(listener));
        match listener {
            Ok(listener) => {
                if let Err(error) = axum::serve(listener, router).await {
                    tracing::error!(%error, "The internal listener stopped");
                }
            }
            Err(error) => tracing::error!(%error, "The internal listener could not start"),
        }
    });
}

async fn serve(State(state): State<Arc<Shared>>, request: Request) -> Response {
    // Kotlin's loopback-only hooks, which only this process may call; refused as an unknown path is.
    if request.uri().path().starts_with("/internal/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    if request.method() == Method::GET && !request.headers().contains_key(header::AUTHORIZATION) {
        let path = request.uri().path();
        if path == "/health/live" {
            return json(StatusCode::OK, r#"{"status":"ok"}"#.to_owned());
        }
        if let Some(local) = path.strip_prefix(state.base.as_str()) {
            if local == "/api/v2/release" {
                let mut response = json(StatusCode::OK, state.release.json());
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
                return response;
            }
            if local == "/release-notes" {
                return state.release.notes_response();
            }
            if let Some(file) = local.strip_prefix("/reader/")
                && let Some(response) = state.reader.serve(file, request.headers()).await
            {
                return response;
            }
        }
    }
    let request = match &state.api {
        Some(api) if api.owns(&request) => {
            if !state.upstream.wait_ready().await {
                return proxy::unavailable();
            }
            match api.serve(request).await {
                Ok(response) => return response,
                Err(request) => request,
            }
        }
        _ => request,
    };
    // A cover Kotlin serves goes on the sign-in wall here: Kotlin leaves the wall to this process (N5-1).
    let wall = state
        .api
        .as_ref()
        .and_then(|api| Some((api, api.forwarded_cover(&request)?)));
    let counted = request.extensions().get::<api::Counted>().cloned();
    let mut reply = state.upstream.forward(request).await;
    if let Some(counted) = &counted {
        reply = api::recount(reply, counted);
    }
    match wall {
        Some((api, book)) => api.keep_forwarded_cover(&book, reply).await,
        None => reply,
    }
}

/// A JSON reply, written as Kotlin's Ktor writes one.
fn json(status: StatusCode, body: String) -> Response {
    let mut response = (status, Body::from(body)).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn never_passes_internal_hooks_on() {
        // Nothing listens on the upstream port and it is never ready, so a request passed on would wait, not 404.
        let (_ready, waiting) = tokio::sync::watch::channel(false);
        let app = router(FrontDoor {
            base: String::new(),
            web: PathBuf::from("/nonexistent"),
            release: Release {
                version: "0.1.0".into(),
                build: 0,
                changelog: None,
            },
            upstream: Upstream::new(9, waiting),
            api: None,
            internal: None,
            startup: api::Startup::default(),
        });
        let request = Request::post("/internal/invalidate")
            .header("x-wordperch-internal", "x")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
