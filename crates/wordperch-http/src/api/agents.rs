//! The owner's agent runtime (M8 slice 5, Kotlin `admin/AgentRuntimeRoutes.kt`): the container engine and each agent
//! program's readiness, images, runs and egress proxy, the manual update and the rollback to the image kept from the
//! last update.
//!
//! Dark until the front door runs Intelligence: unless `WORDPERCH_RUST_INTELLIGENCE=on`, and always while a local
//! model is configured, Kotlin answers. With it on, Rust builds its own agent host when the server starts, from the
//! rootless engine found then, as Kotlin does.

use std::sync::{Arc, LazyLock};

use axum::http::{Method, StatusCode};
use axum::response::Response;
use regex::Regex;
use serde_json::json;
use wordperch_agents::host::{AgentHost, Env, PlanSource, waiting_plans};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner};
use super::support::{error, private, private_json};

#[allow(clippy::expect_used, reason = "fixed pattern")]
static PROGRAM: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9-]{0,31}$").expect("pattern"));

#[derive(Debug, Clone)]
pub(super) enum Route {
    Status,
    Update(String),
    Rollback(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if *method == Method::GET && local == "admin/agent-runtime" {
        return Some(Route::Status);
    }
    let (program, action) = local.strip_prefix("admin/agent-runtime/")?.split_once('/')?;
    let program = super::segment(program)?;
    match (method, action) {
        (&Method::POST, "update") => Some(Route::Update(program)),
        (&Method::POST, "rollback") => Some(Route::Rollback(program)),
        _ => None,
    }
}

/// The agent host this server builds once, at start. Until Intelligence is Rust's, nothing is built.
#[derive(Debug, Default)]
pub(super) struct Agents(tokio::sync::OnceCell<Arc<AgentHost>>);

impl Agents {
    async fn host(&self, api: &Api) -> Option<Arc<AgentHost>> {
        if !runs_here(api) {
            return None;
        }
        let host = self
            .0
            .get_or_try_init(|| async {
                let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
                // The providers (S6) supply each program's layout and qualification; until then every plan waits.
                let plans: PlanSource = Arc::new(|_, env, hosting| waiting_plans(env, hosting));
                AgentHost::system(env, &api.config.state, plans).await.map(Arc::new)
            })
            .await;
        match host {
            Ok(host) => Some(Arc::clone(host)),
            Err(problem) => {
                tracing::warn!(%problem, "the agent runtime's settings are refused");
                None
            }
        }
    }
}

/// Whether Rust answers Intelligence: switched on, and no local model keeping it in Kotlin.
fn runs_here(api: &Api) -> bool {
    api.config.intelligence.rust && !api.config.local_model
}

/// Builds the agent host when the server starts, so the engine is found then, as Kotlin finds it.
pub(super) fn start(api: &Arc<Api>) {
    if !runs_here(api) {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let _ = api.agent_host.host(&api).await;
    });
}

/// Answers an agent runtime route, or gives the request back for Kotlin.
pub(super) async fn serve(
    api: &Arc<Api>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = async {
        let host = api.agent_host.host(api).await.ok_or(Stop::Forward)?;
        owner(api, &call.parts).await?;
        Ok(match route {
            Route::Status => ok(&host.view().await),
            Route::Update(program) => update(&host, &program),
            Route::Rollback(program) => rollback(&host, &program).await,
        })
    }
    .await;
    finish(call, Private::After, result)
}

/// `harness_not_found` after the reply was made private: Kotlin's headers appear twice.
fn not_found() -> Response {
    let mut reply = error(StatusCode::NOT_FOUND, "harness_not_found");
    private(reply.headers_mut());
    reply
}

/// The owner's manual update: queued, so the reply comes at once.
fn update(host: &AgentHost, program: &str) -> Response {
    if !PROGRAM.is_match(program) || !host.images.request(program) {
        return not_found();
    }
    private_json(StatusCode::ACCEPTED, &json!({"status": "checking"}))
}

/// The owner's rollback to the image kept from the last update, checked against its build record first.
async fn rollback(host: &AgentHost, program: &str) -> Response {
    if !PROGRAM.is_match(program) {
        return not_found();
    }
    match host.images.rollback(program).await {
        Ok(Some(image)) => ok(&json!({"status": "rolled_back", "image": image})),
        Ok(None) => not_found(),
        Err(wordperch_agents::Error::Refused(message)) => private_json(
            StatusCode::CONFLICT,
            &json!({"code": "rollback_unavailable", "message": message}),
        ),
        // Kotlin's rollback lets an engine failure through to its `StatusPages`: a plain 500.
        Err(wordperch_agents::Error::Engine(message)) => super::support::internal(&message),
    }
}
