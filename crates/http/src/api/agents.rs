use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde_json::json;
use wordperch_agents::host::{AgentHost, Env};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::service::Engines;
use wordperch_agents::words::said;
use wordperch_contract::types as t;
use wordperch_core::language::Language;
use wordperch_plugins_api::host::Host as _;

use super::Api;
use super::account::{Call, Private, finish, ok, sent_from_here};
use super::support::{error, private, private_json};
use crate::Services;

mod words;

fn program_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes.len() <= 32
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

const START_PATIENCE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone)]
pub(super) enum Route {
    Status,
    Update(String),
    Rollback(String),
    Downloads(String),
    UseRegistry,
    ForgetRegistry,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if *method == Method::GET && local == "admin/agent-runtime" {
        return Some(Route::Status);
    }
    if local == "admin/agent-runtime/recipe-registry" {
        return match *method {
            Method::PUT => Some(Route::UseRegistry),
            Method::DELETE => Some(Route::ForgetRegistry),
            _ => None,
        };
    }
    let (program, action) = local.strip_prefix("admin/agent-runtime/")?.split_once('/')?;
    let program = super::segment(program)?;
    match (method, action) {
        (&Method::POST, "update") => Some(Route::Update(program)),
        (&Method::POST, "rollback") => Some(Route::Rollback(program)),
        (&Method::PUT, "downloads") => Some(Route::Downloads(program)),
        _ => None,
    }
}

#[derive(Debug)]
pub(super) enum HostStart {
    Settled(Option<Arc<AgentHost>>),
    Waiting,
}

#[derive(Debug, Default)]
pub(super) struct Agents(tokio::sync::OnceCell<Arc<AgentHost>>);

impl Agents {
    #[cfg(test)]
    pub(super) fn holding(host: Arc<AgentHost>) -> Self {
        Self(tokio::sync::OnceCell::new_with(Some(host)))
    }

    #[cfg(test)]
    pub(super) fn hold(&self, host: Arc<AgentHost>) {
        assert!(self.0.set(host).is_ok(), "the server already has its agent host");
    }

    pub(super) async fn close(&self) {
        if let Some(host) = self.0.get()
            && tokio::time::timeout(Duration::from_secs(20), host.close())
                .await
                .is_err()
        {
            tracing::warn!("the AI sandbox took more than twenty seconds to stop");
        }
    }

    pub(super) async fn soon<S: Services>(&self, api: &Arc<Api<S>>) -> HostStart {
        match tokio::time::timeout(START_PATIENCE, self.host(api)).await {
            Ok(host) => HostStart::Settled(host),
            Err(_) => HostStart::Waiting,
        }
    }

    async fn host<S: Services>(&self, api: &Arc<Api<S>>) -> Option<Arc<AgentHost>> {
        let host = self.0.get_or_try_init(|| build(api)).await;
        match host {
            Ok(host) => Some(Arc::clone(host)),
            Err(problem) => {
                tracing::warn!(%problem, "the agent runtime's settings are refused");
                None
            }
        }
    }
}

async fn build<S: Services>(api: &Arc<Api<S>>) -> Result<Arc<AgentHost>, String> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let plugins = api.plugin_host().await;
    let harnesses = S::harnesses(plugins.clone());
    let developer = move || {
        let setting = plugins.as_ref().and_then(|host| host.developer().ok());
        setting.is_some_and(|setting| setting.on)
    };
    let trust = Trust::allowing(Arc::new(developer)).supplying(S::supplied_programs(Arc::clone(&harnesses)));
    let host = AgentHost::system(env, &api.config.state, S::agent_plans(harnesses), trust).await?;
    host.clear_earlier(&super::marketplace::readers(api).await).await;
    super::marketplace::adopt_signed_in(api, &host).await;
    Ok(Arc::new(host))
}

impl<S: Services> Api<S> {
    pub(crate) async fn close_agents(&self) {
        self.agent_host.close().await;
    }
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        drop(api.agent_host.host(&api).await);
    });
}

pub(super) async fn started<S: Services>(api: &Arc<Api<S>>) -> Option<Arc<AgentHost>> {
    api.agent_host.host(api).await
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let language = super::support::language(&call.parts);
    let result = async {
        let host = current(api).await;
        Ok(match route {
            Route::Status => ok(&words::status(host.view().await, language)),
            Route::Update(program) => update(&host, &program),
            Route::Rollback(program) => rollback(&host, &program, language).await,
            Route::Downloads(program) => {
                sent_from_here(api, &call.parts)?;
                if host.recipes.program(&program).is_none() {
                    return Ok(not_found());
                }
                let approval: t::AgentDownloadApproval = call.json(4096, "invalid_approval").await?;
                let approved = host.approve_download(&program, &approval).await;
                if approval.approved && approved.is_ok() {
                    let reader = super::ai_accounts::reader(api, &call.parts, false).await.ok();
                    super::marketplace::connect(api, &program, reader).await?;
                }
                recipes(approved, language)
            }
            Route::UseRegistry => {
                sent_from_here(api, &call.parts)?;
                let input: t::AgentRecipeRegistryInput = call.json(16_384, "invalid_registry").await?;
                recipes(
                    host.use_recipe_registry(&input.address, &input.public_keys).await,
                    language,
                )
            }
            Route::ForgetRegistry => {
                sent_from_here(api, &call.parts)?;
                recipes(host.forget_recipe_registry().await, language)
            }
        })
    }
    .await;
    Ok(finish(Private::After, result))
}

fn recipes(changed: Result<t::AgentRecipes, wordperch_agents::Refused>, language: Language) -> Response {
    match changed {
        Ok(recipes) => ok(&words::recipes(recipes, language)),
        Err(refused) => private_json(
            StatusCode::UNPROCESSABLE_ENTITY,
            &t::AgentRecipeProblem {
                code: "recipe_setting_refused".to_owned(),
                message: said(&refused.0, language),
            },
        ),
    }
}

pub(super) async fn current<S: Services>(api: &Arc<Api<S>>) -> Arc<AgentHost> {
    match api.agent_host.soon(api).await {
        HostStart::Settled(Some(host)) => host,
        HostStart::Settled(None) | HostStart::Waiting => unavailable(),
    }
}

fn unavailable() -> Arc<AgentHost> {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let schedule = wordperch_agents::host::schedule(env("WORDPERCH_AGENT_UPDATES").as_deref()).unwrap_or("daily");
    let engines = Engines::unavailable(wordperch_agents::host::NO_ENGINE);
    Arc::new(AgentHost::unavailable(
        engines,
        schedule,
        Arc::new(Recipes::only_bundled()),
    ))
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

async fn rollback(host: &AgentHost, program: &str, language: Language) -> Response {
    if !program_name(program) {
        return not_found();
    }
    match host.images.rollback(program).await {
        Ok(Some(image)) => ok(&json!({"status": "rolled_back", "image": image})),
        Ok(None) => not_found(),
        Err(wordperch_agents::Error::Refused(message)) => private_json(
            StatusCode::CONFLICT,
            &json!({"code": "rollback_unavailable", "message": said(&message, language)}),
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
