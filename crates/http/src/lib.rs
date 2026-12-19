use workspace_hack as _;

pub mod api;
mod mimes;
mod opds;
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

#[derive(Debug)]
pub struct FrontDoor {
    pub base: String,
    pub web: PathBuf,
    pub release: Release,
    pub api: api::ApiConfig,
    pub startup: api::Startup,
}

pub fn router<S: Services>(front: FrontDoor) -> Router {
    serving::<S>(front).0
}

#[derive(Debug)]
pub struct Closer<S: Services>(Arc<api::Api<S>>);

impl<S: Services> Closer<S> {
    pub async fn close(self) {
        self.0.close_plugins().await;
    }
}

pub fn serving<S: Services>(front: FrontDoor) -> (Router, Closer<S>) {
    let api = Arc::new(api::Api::new(front.api, front.base.clone(), front.startup));
    api.start();
    let state = Arc::new(Shared {
        reader: reader::Reader::new(front.web),
        api,
        base: front.base,
        release: front.release,
    });
    let closer = Closer(state.api.clone());
    (Router::new().fallback(serve::<S>).with_state(state), closer)
}

#[derive(Debug)]
struct Shared<S: Services> {
    base: String,
    release: Release,
    reader: reader::Reader,
    api: Arc<api::Api<S>>,
}

async fn serve<S: Services>(State(state): State<Arc<Shared<S>>>, request: Request) -> Response {
    let api = &state.api;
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
    Box::pin(api.fallback(request)).await
}

async fn fixed<S: Services>(state: &Shared<S>, request: Request) -> Result<Response, Box<Request>> {
    if request.method() != Method::GET || !fixed_path(&state.base, request.uri().path()) {
        return Err(Box::new(request));
    }
    let request = match state.api.refuse_key(request).await {
        Ok(request) => request,
        Err(refusal) => return Ok(refusal),
    };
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

fn fixed_path(base: &str, path: &str) -> bool {
    path == "/health/live"
        || path.strip_prefix(base).is_some_and(|local| {
            local == "/api/v2/release" || local == "/release-notes" || local.starts_with("/reader/")
        })
}

fn json(status: StatusCode, body: String) -> Response {
    let mut response = (status, Body::from(body)).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

pub trait Services: Send + Sync + 'static {
    type Jobs: wordperch_jobs_api::Queue<wordperch_store::Sqlite>
        + wordperch_jobs_api::Backup<wordperch_store::Sqlite>
        + Send
        + Sync
        + 'static;
    type Study: wordperch_study_api::Common<wordperch_store::Sqlite>;
    type StudyBundle: wordperch_study_api::bundle::Bundle<wordperch_store::Sqlite>;
    type StudyEnrichments: wordperch_study_api::enrichments::Enrichments<wordperch_store::Sqlite>;
    type StudyGrants: wordperch_study_api::grants::Grants<wordperch_store::Sqlite>;
    type StudyJobs: wordperch_study_api::jobs::Jobs<wordperch_store::Sqlite>;
    type StudyMetadata: wordperch_study_api::metadata::Metadata<wordperch_store::Sqlite>;
    type StudyNotes: wordperch_study_api::notes::Notes<wordperch_store::Sqlite>;
    type StudySearch: wordperch_study_api::search::Search<wordperch_store::Sqlite>;
}

#[cfg(test)]
#[derive(Debug)]
pub(crate) struct Tested;

#[cfg(test)]
impl Services for Tested {
    type Jobs = wordperch_jobs::Jobs;
    type Study = wordperch_study::Study;
    type StudyBundle = wordperch_study::Study;
    type StudyEnrichments = wordperch_study::Study;
    type StudyGrants = wordperch_study::Study;
    type StudyJobs = wordperch_study::Study;
    type StudyMetadata = wordperch_study::Study;
    type StudyNotes = wordperch_study::Study;
    type StudySearch = wordperch_study::Study;
}
