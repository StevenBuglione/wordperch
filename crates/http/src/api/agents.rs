use std::sync::Arc;

use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde_json::json;
use wordperch_agents::host::{AgentHost, Env};

use super::Api;
use super::account::{Call, Private, finish, ok, owner};
use super::support::{error, private, private_json};
use crate::Services;

fn program_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes.len() <= 32
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Debug, Clone)]
pub(super) enum Route {
    Status,
    Update(String),
    Rollback(String),
}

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

#[derive(Debug, Default)]
pub(super) struct Agents(tokio::sync::OnceCell<Arc<AgentHost>>);

impl Agents {
    pub(super) fn preset(host: Option<Arc<AgentHost>>) -> Self {
        Self(tokio::sync::OnceCell::new_with(host))
    }

    pub(super) async fn host<S: Services>(&self, api: &Api<S>) -> Option<Arc<AgentHost>> {
        let host = self.0.get_or_try_init(|| build::<S>(&api.config.state, false)).await;
        match host {
            Ok(host) => Some(Arc::clone(host)),
            Err(problem) => {
                tracing::warn!(%problem, "the agent runtime's settings are refused");
                None
            }
        }
    }
}

async fn build<S: Services>(state: &std::path::Path, sweep: bool) -> Result<Arc<AgentHost>, String> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let plans = S::agent_plans();
    let host = if sweep {
        AgentHost::system_swept(env, state, plans).await
    } else {
        AgentHost::system(env, state, plans).await
    };
    host.map(Arc::new)
}

pub(super) async fn before_serving<S: Services>(state: &std::path::Path) -> Option<Arc<AgentHost>> {
    match build::<S>(state, true).await {
        Ok(host) => Some(host),
        Err(problem) => {
            tracing::warn!(%problem, "the agent runtime's settings are refused");
            None
        }
    }
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        drop(api.agent_host.host(&api).await);
    });
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = async {
        let host = match api.agent_host.host(api).await {
            Some(host) => host,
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
    Ok(finish(Private::After, result))
}

fn unavailable() -> Arc<AgentHost> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let schedule = wordperch_agents::host::schedule(env("WORDPERCH_AGENT_UPDATES").as_deref()).unwrap_or("daily");
    Arc::new(AgentHost::unavailable(env, schedule))
}

fn not_found() -> Response {
    let mut reply = error(StatusCode::NOT_FOUND, "harness_not_found");
    private(reply.headers_mut());
    reply
}

fn update(host: &AgentHost, program: &str) -> Response {
    if !program_name(program) || !host.images.request(program) {
        return not_found();
    }
    private_json(StatusCode::ACCEPTED, &json!({"status": "checking"}))
}

async fn rollback(host: &AgentHost, program: &str) -> Response {
    if !program_name(program) {
        return not_found();
    }
    match host.images.rollback(program).await {
        Ok(Some(image)) => ok(&json!({"status": "rolled_back", "image": image})),
        Ok(None) => not_found(),
        Err(wordperch_agents::Error::Refused(message)) => private_json(
            StatusCode::CONFLICT,
            &json!({"code": "rollback_unavailable", "message": message}),
        ),
        Err(wordperch_agents::Error::Engine(message)) => super::support::internal(&message),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_name_matches_the_pattern_it_replaced() {
        let pattern = regex::Regex::new("^[a-z][a-z0-9-]{0,31}$").unwrap();
        let long = "a".repeat(32);
        let longer = "a".repeat(33);
        for text in [
            "",
            "a",
            "claude",
            "codex-2",
            "open-code",
            "Claude",
            "1abc",
            "-a",
            "a_b",
            "a\n",
            "é",
            "aé",
            "ab c",
            &long,
            &longer,
        ] {
            assert_eq!(super::program_name(text), pattern.is_match(text), "{text:?}");
        }
    }
}
