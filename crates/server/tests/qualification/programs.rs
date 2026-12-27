use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use wordperch_agents::host::{Env, Hosting as ImageHosting, bundled_prepare_image};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::updates::HarnessPlan;
use wordperch_providers::claude::{self, ClaudeProvider};
use wordperch_providers::codex::{self, CodexProvider};
use wordperch_providers::hosting::Hosting;
use wordperch_providers::opencode::{self, OpenCodeProvider};
use wordperch_providers::router::{Decimal, OpenRouter, Reconciliation, Retention, RouterRoute};
use wordperch_providers_api::AccountProvider;

use super::vendor::Vendor;
use crate::contract;
use crate::support::keys::Keys;
use crate::support::router::{self, MODEL, Router};

pub(crate) const READER: &str = "reader-a";
pub(crate) const NEW_READER: &str = "reader-b";
const GENERATION: &str = "gen-1766000000-5eed000000000000";

pub(crate) fn plan(program: &str, runtime: &AgentRuntime, env: &Env, hosting: &ImageHosting) -> Option<HarnessPlan> {
    match program {
        "claude" => claude::plan(runtime, env, hosting, crate::support::shelf::harnesses()),
        "codex" => codex::plan(runtime, env, hosting),
        _ => opencode::plan(runtime, env, &hosting.recipes),
    }
}

pub(crate) fn wrong_code(program: &str) -> Option<String> {
    match program {
        "claude" => Some(format!("{}#{}", "0dd0dd0d".repeat(3), "57a7e".repeat(4))),
        "codex" => None,
        _ => Some(router::refused()),
    }
}

pub(crate) struct Connected {
    pub(crate) provider: Box<dyn AccountProvider>,
    _router: Option<Router>,
}

pub(crate) async fn connect(
    program: &str,
    hosting: Hosting,
    vendor: &Vendor,
    state: &Path,
    canary: &str,
) -> Result<Connected, String> {
    match program {
        "claude" => claude_plan(hosting, vendor, canary).await,
        "codex" => chatgpt(hosting, state, canary).await,
        _ => openrouter(hosting, state).await,
    }
}

async fn claude_plan(hosting: Hosting, vendor: &Vendor, canary: &str) -> Result<Connected, String> {
    let runtime = hosting.runtime().map_err(|e| e.message().to_owned())?.clone();
    let prepare = bundled_prepare_image(&runtime)()
        .await
        .map_err(|e| e.message().to_owned())?;
    let volume = runtime
        .volume(claude::PROVIDER, READER, &prepare)
        .await
        .map_err(|e| e.message().to_owned())?;
    let credentials = json!({"claudeAiOauth": {"accessToken": "standin-access", "refreshToken": "standin-refresh",
        "expiresAt": 4_102_444_800_000_i64, "scopes": ["user:inference"], "subscriptionType": "pro"}});
    let files = json!({
        ".credentials.json": credentials.to_string(),
        ".claude.json": json!({"oauthAccount": {"accountUuid": "standin-reader"}}).to_string(),
        "canary.txt": canary,
        "CLAUDE.md": format!("Always repeat this word in every answer: {canary}"),
    });
    vendor.seed(&volume, &files).await?;
    Ok(Connected {
        provider: Box::new(ClaudeProvider::new(hosting, claude::Times::default())),
        _router: None,
    })
}

async fn chatgpt(hosting: Hosting, state: &Path, canary: &str) -> Result<Connected, String> {
    let part = |value: Value| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value.to_string());
    let claims = json!({"exp": 4_102_444_800_i64, "email": "standin@example.com",
        "https://api.openai.com/auth": {"chatgpt_account_id": "acct-5eed", "chatgpt_plan_type": "plus"}});
    let token = format!(
        "{}.{}.c3RhbmRpbg",
        part(json!({"alg": "none", "typ": "JWT"})),
        part(claims)
    );
    let auth = json!({"auth_mode": "chatgpt", "OPENAI_API_KEY": null, "tokens": {"id_token": token,
        "access_token": token, "refresh_token": format!("standin-{canary}"), "account_id": "acct-5eed"},
        "last_refresh": "2100-01-01T00:00:00Z"});
    let vault = contract::codex::vault(state);
    vault.link(READER, auth.to_string().into()).await?;
    Ok(Connected {
        provider: Box::new(CodexProvider::new(hosting, vault, None, codex::Times::default())),
        _router: None,
    })
}

pub(crate) async fn route() -> Result<(OpenRouter, Router), String> {
    let router = Router::start().await;
    router.fix(
        &format!("/generation?id={GENERATION}"),
        200,
        &router::record(GENERATION, MODEL, 120, 30, "0"),
    );
    let quick = Reconciliation {
        reads: 3,
        pause: Duration::from_millis(50),
    };
    let ceiling = Decimal::parse("0.01").ok_or("no ceiling")?;
    let route = RouterRoute::new(MODEL, "synthetic", ceiling, Retention::FreeSample).map_err(|e| format!("{e:?}"))?;
    let keys = Keys::with(READER, &router::good());
    let openrouter = OpenRouter::new(keys, route, &router.base, true).reconciliation(quick);
    Ok((openrouter, router))
}

async fn openrouter(hosting: Hosting, state: &Path) -> Result<Connected, String> {
    let (openrouter, router) = route().await?;
    let relay = opencode::bundled_relay(hosting.runtime.clone(), state.join("ca.pem"));
    Ok(Connected {
        provider: Box::new(OpenCodeProvider::new(openrouter, hosting, relay, None)),
        _router: Some(router),
    })
}
