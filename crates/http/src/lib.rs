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
    type Accounts: wordperch_accounts_api::Common<wordperch_store::Sqlite>;
    type AccountsDisplay: wordperch_accounts_api::display::Display<wordperch_store::Sqlite>;
    type AccountsHousehold: wordperch_accounts_api::household::Household<wordperch_store::Sqlite>;
    type AccountsIdentity: wordperch_accounts_api::identity::Identity<wordperch_store::Sqlite>;
    type AccountsInvitations: wordperch_accounts_api::invitations::Invitations<wordperch_store::Sqlite>;
    type AccountsKavita: wordperch_accounts_api::kavita::Kavita<wordperch_store::Sqlite>;
    type AccountsKeys: wordperch_accounts_api::keys::Keys<wordperch_store::Sqlite>;
    type AccountsOidcSignIn: wordperch_accounts_api::oidc_sign_in::OidcSignIn<wordperch_store::Sqlite>;
    type AccountsOwner: wordperch_accounts_api::owner::Owner<wordperch_store::Sqlite>;
    type AccountsOwnerReaders: wordperch_accounts_api::owner_readers::OwnerReaders<wordperch_store::Sqlite>;
    type AccountsPermissions: wordperch_accounts_api::permissions::Permissions<wordperch_store::Sqlite>;
    type AccountsProviderSessions: wordperch_accounts_api::provider_sessions::ProviderSessions<wordperch_store::Sqlite>;
    type AccountsReader: wordperch_accounts_api::reader::Reader<wordperch_store::Sqlite>;
    type AccountsReadingApps: wordperch_accounts_api::reading_apps::ReadingApps<wordperch_store::Sqlite>;
    type AccountsUpstream: wordperch_accounts_api::upstream::Upstream<wordperch_store::Sqlite>;
    type AccountsVault: wordperch_accounts_api::vault::Vault<wordperch_store::Sqlite>;
    type AccountsOidc: wordperch_accounts_api::oidc::OidcClient;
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
    type Accounts = wordperch_accounts::Accounts;
    type AccountsDisplay = wordperch_accounts::Accounts;
    type AccountsHousehold = wordperch_accounts::Accounts;
    type AccountsIdentity = wordperch_accounts::Accounts;
    type AccountsInvitations = wordperch_accounts::Accounts;
    type AccountsKavita = wordperch_accounts::Accounts;
    type AccountsKeys = wordperch_accounts::Accounts;
    type AccountsOidcSignIn = wordperch_accounts::Accounts;
    type AccountsOwner = wordperch_accounts::Accounts;
    type AccountsOwnerReaders = wordperch_accounts::Accounts;
    type AccountsPermissions = wordperch_accounts::Accounts;
    type AccountsProviderSessions = wordperch_accounts::Accounts;
    type AccountsReader = wordperch_accounts::Accounts;
    type AccountsReadingApps = wordperch_accounts::Accounts;
    type AccountsUpstream = wordperch_accounts::Accounts;
    type AccountsVault = wordperch_accounts::Accounts;
    type AccountsOidc = wordperch_accounts::oidc::Client;
}
