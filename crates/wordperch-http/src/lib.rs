//! WordPerch's HTTP server (M10: Rust alone; the Kotlin server it once ran as a child is archived).
//!
//! One handler answers every request: live health, the release and its notes, the web reader's files, then the
//! routes in [`api`], then what Kotlin's routing answered without a route of its own (`api::fallback`: a 404, a 405,
//! a redirect, readiness). Kotlin's API-key check, which ran on every path, runs here first: a script's key
//! (`Bearer wpk_…`) is refused or logged as Kotlin did, and any other `Authorization` is left to the route: OPDS
//! under `{base}/opds` reads a reading-app password from a `Basic` one, `{base}/mcp` an agent or chat-turn token
//! (`Bearer wpa_…`, `Bearer wpt_…`) ([`api`]).
//!
//! The routes were moved from Kotlin one group at a time and checked against it, reply for reply
//! (`docs/v2.0/platform/rust-server.md`). Every route Kotlin had has a handler here; one that didn't would get Ktor's
//! bare 500, as an exception no handler of Kotlin's takes did, and a warning naming it.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod api;
mod mimes;
mod query;
mod reader;
mod release;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

pub use reader::require_client as require_reader_client;
pub use release::Release;
pub use wordperch_intelligence::settings::AiOptions;
pub use wordperch_notify::automations::Options as AutomationOptions;
pub use wordperch_notify::sender::{Options as PushOptions, round_every as push_round_every};

/// What the server needs to answer.
#[derive(Debug)]
pub struct FrontDoor {
    /// `WORDPERCH_BASE_PATH`: empty, or a path such as `/wordperch` that every route but health sits under.
    pub base: String,
    /// `WORDPERCH_WEB_DIR`: the built web reader.
    pub web: PathBuf,
    pub release: Release,
    /// The installation's settings.
    pub api: api::ApiConfig,
    /// What the server did for Intelligence before it started listening ([`api::Startup::before_serving`]).
    pub startup: api::Startup,
}

/// The server as an axum router: one handler that answers every request.
pub fn router(front: FrontDoor) -> Router {
    serving(front).0
}

/// What the server runs beside its routes, to stop when the server stops.
#[derive(Debug)]
pub struct Closer(Arc<api::Api>);

impl Closer {
    /// Stops the plugin host (Kotlin's `host.close()` on shutdown), within ten seconds.
    pub async fn close(self) {
        self.0.close_plugins().await;
    }
}

/// [`router`], with the [`Closer`] the server calls once it has stopped taking requests.
pub fn serving(front: FrontDoor) -> (Router, Closer) {
    let api = Arc::new(api::Api::new(front.api, front.base.clone(), front.startup));
    api.start();
    let state = Arc::new(Shared {
        reader: reader::Reader::new(front.web),
        api,
        base: front.base,
        release: front.release,
    });
    let closer = Closer(state.api.clone());
    (Router::new().fallback(serve).with_state(state), closer)
}

#[derive(Debug)]
struct Shared {
    base: String,
    release: Release,
    reader: reader::Reader,
    api: Arc<api::Api>,
}

async fn serve(State(state): State<Arc<Shared>>, request: Request) -> Response {
    let api = &state.api;
    // A path Ktor's routing reads another way (`/api/v2//me`) is answered as the path it reads (`api::fallback`).
    let request = api.respell(request);
    let request = match fixed(&state, request).await {
        Ok(response) => return response,
        Err(request) => *request,
    };
    let request = if api.owns(&request) {
        match api.serve(request).await {
            Ok(response) => return response,
            Err(request) => request,
        }
    } else {
        request
    };
    // What no route takes gets Kotlin's answer: a 404, 405, redirect, readiness or bad path (S3b).
    Box::pin(api.fallback(request)).await
}

/// Live health, the release, its notes and the web reader's files, a script's key refused first, as Kotlin's API-key
/// check does on every path (any other `Authorization` changes nothing). Any other request, a reader file that isn't
/// there included, comes back.
async fn fixed(state: &Shared, request: Request) -> Result<Response, Box<Request>> {
    if request.method() != Method::GET || !fixed_path(&state.base, request.uri().path()) {
        return Err(Box::new(request));
    }
    let request = match state.api.refuse_key(request).await {
        Ok(request) => request,
        Err(refusal) => return Ok(refusal),
    };
    // Ktor refuses a query it can't decode on every route it finds, before the route runs.
    if query::Query::of(request.uri()).is_err() {
        return Ok(query::refused());
    }
    let path = request.uri().path();
    if path == "/health/live" {
        return Ok(json(StatusCode::OK, r#"{"status":"ok"}"#.to_owned()));
    }
    let Some(local) = path.strip_prefix(state.base.as_str()) else {
        return Err(Box::new(request));
    };
    if local == "/api/v2/release" {
        let mut response = json(StatusCode::OK, state.release.json());
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        return Ok(response);
    }
    if local == "/release-notes" {
        return Ok(state.release.notes_response());
    }
    let file = local.strip_prefix("/reader/").map(str::to_owned);
    if let Some(file) = file
        && let Some(response) = state.reader.serve(&file, request.headers()).await
    {
        return Ok(response);
    }
    Err(Box::new(request))
}

/// The paths Rust answers outside the API: live health, and below the base path the release, its notes and the
/// web reader's files.
fn fixed_path(base: &str, path: &str) -> bool {
    path == "/health/live"
        || path.strip_prefix(base).is_some_and(|local| {
            local == "/api/v2/release" || local == "/release-notes" || local.starts_with("/reader/")
        })
}

/// A JSON reply, written as Kotlin's Ktor writes one.
fn json(status: StatusCode, body: String) -> Response {
    let mut response = (status, Body::from(body)).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}
