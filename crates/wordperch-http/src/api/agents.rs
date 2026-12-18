//! The owner's agent runtime (M8 slice 5, Kotlin `admin/AgentRuntimeRoutes.kt`): the container engine and each agent
//! program's readiness, images, runs and egress proxy, the manual update and the rollback to the image kept from the
//! last update.
//!
//! Rust's whenever the front door runs Intelligence (`WORDPERCH_RUST_INTELLIGENCE`, on by default since S9); with it
//! `off` or a local model configured, Kotlin answers. Rust builds its agent host when the server starts, before the
//! Kotlin child, from the rootless engine found then, as Kotlin did.

use std::sync::{Arc, LazyLock};

use axum::http::{Method, StatusCode};
use axum::response::Response;
use regex::Regex;
use serde_json::json;
use wordperch_agents::host::{AgentHost, Env};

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
    /// With the host the front door built before its Kotlin child started ([`before_kotlin`]), if it did.
    pub(super) fn preset(host: Option<Arc<AgentHost>>) -> Self {
        Self(tokio::sync::OnceCell::new_with(host))
    }

    pub(super) async fn host(&self, api: &Api) -> Option<Arc<AgentHost>> {
        if !runs_here(api) {
            return None;
        }
        let host = self.0.get_or_try_init(|| build(&api.config.state, false)).await;
        match host {
            Ok(host) => Some(Arc::clone(host)),
            Err(problem) => {
                tracing::warn!(%problem, "the agent runtime's settings are refused");
                None
            }
        }
    }
}

/// The server's agent host; `sweep` first removes the containers an earlier start left.
async fn build(state: &std::path::Path, sweep: bool) -> Result<Arc<AgentHost>, String> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    // Each program's layout and qualification come from its provider (S6).
    let plans = wordperch_intelligence::providers::plans::source();
    let host = if sweep {
        AgentHost::system_swept(env, state, plans).await
    } else {
        AgentHost::system(env, state, plans).await
    };
    host.map(Arc::new)
}

/// The agent host, built before the Kotlin child starts with `intelligence-runs` (S9): no other process runs agents
/// then, so the containers the last start left are removed first (S5's order). `None` if its settings are refused;
/// the routes then try again when asked, without a sweep.
pub(super) async fn before_kotlin(state: &std::path::Path) -> Option<Arc<AgentHost>> {
    match build(state, true).await {
        Ok(host) => Some(host),
        Err(problem) => {
            tracing::warn!(%problem, "the agent runtime's settings are refused");
            None
        }
    }
}

/// Whether Rust answers Intelligence: switched on, and no local model keeping it in Kotlin.
fn runs_here(api: &Api) -> bool {
    api.config.runs_intelligence()
}

/// Builds the agent host when the server starts, so the engine is found then, as Kotlin finds it, unless the front
/// door already built it before its Kotlin child ([`before_kotlin`]).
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
        let host = match api.agent_host.host(api).await {
            Some(host) => host,
            None if !runs_here(api) => return Err(Stop::Forward),
            None => unavailable(),
        };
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

/// The host Kotlin reports while it runs no agents, for a server whose own host's settings are refused. A mistyped
/// update schedule stops Kotlin from starting at all; it is reported as the default here.
fn unavailable() -> Arc<AgentHost> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let schedule = wordperch_agents::host::schedule(env("WORDPERCH_AGENT_UPDATES").as_deref()).unwrap_or("daily");
    Arc::new(AgentHost::unavailable(env, schedule))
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
