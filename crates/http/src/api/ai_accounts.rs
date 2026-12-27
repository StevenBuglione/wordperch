mod history;
#[cfg(test)]
mod tests;

use crate::hosts::{Accounts, Entry};
use std::sync::{Arc, Weak};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::vault::{Status, Vault as _};
use wordperch_agents::host::AgentHost;
use wordperch_contract::types::{
    AiAccess, AiAnswer, AiDisconnected, AiQuestion, AiQuestionLink, AiQuestionState, AiSignInEvent, AiUnresolved,
};
use wordperch_providers_api::accounts::{Accounts as _, Answer, Asked, MayUseAi, Setup, Unresolved};
use wordperch_providers_api::readers::{Access, Agreement, Disclosure, ReaderProviders as _};

use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_providers_api::AccountStatus;
use wordperch_providers_api::Surface;
use wordperch_providers_api::code;

use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Error, now};

use super::Api;
use super::access::person_may;
use super::account::{Call, Private, Stop, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::agents::HostStart;
use super::support::{cookie, error};
use crate::Services;

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";

const OPENROUTER_API: &str = "https://openrouter.ai/api/v1";

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Agree(String),
    Answer(String),
    Begin(String),
    Complete(String, String),
    Progress(String, String),
    Cancel(String, String),
    Handoff(String),
    Redeem(String),
    Handed(String),
    Disconnect(String),
    Settle(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "me/ai" {
        return (*method == Method::GET).then_some(Route::List);
    }
    let rest = local.strip_prefix("me/ai/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let (first, after) = parts.split_first()?;
    let provider = super::segment(first)?;
    Some(match (method, after) {
        (&Method::DELETE, []) => Route::Disconnect(provider),
        (&Method::DELETE, ["unresolved"]) => Route::Settle(provider),
        (&Method::POST, ["agreement"]) => Route::Agree(provider),
        (&Method::POST, ["answer"]) => Route::Answer(provider),
        (&Method::POST, ["sign-in"]) => Route::Begin(provider),
        (&Method::POST, ["handoff"]) => Route::Handoff(provider),
        (&Method::POST, ["handoff", "redeem"]) => Route::Redeem(provider),
        (&Method::POST, ["handoff", "progress"]) => Route::Handed(provider),
        (method, ["sign-in", flow]) => {
            let flow = super::segment(flow)?;
            match *method {
                Method::POST => Route::Complete(provider, flow),
                Method::GET => Route::Progress(provider, flow),
                Method::DELETE => Route::Cancel(provider, flow),
                _ => return None,
            }
        }
        _ => return None,
    })
}

pub(super) struct Held<S: Services> {
    settled: tokio::sync::OnceCell<Arc<Accounts<S>>>,
    before: tokio::sync::Mutex<Option<Arc<Accounts<S>>>>,
}

impl<S: Services> Default for Held<S> {
    fn default() -> Self {
        Self {
            settled: tokio::sync::OnceCell::new(),
            before: tokio::sync::Mutex::default(),
        }
    }
}

#[cfg(test)]
impl<S: Services> Held<S> {
    pub(super) fn holding(accounts: Accounts<S>) -> Self {
        Self {
            settled: tokio::sync::OnceCell::new_with(Some(Arc::new(accounts))),
            before: tokio::sync::Mutex::default(),
        }
    }
}

impl<S: Services> std::fmt::Debug for Held<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held")
            .field("settled", &self.settled)
            .finish_non_exhaustive()
    }
}

pub(super) async fn accounts<S: Services>(api: &Arc<Api<S>>) -> Result<Arc<Accounts<S>>, Stop> {
    if let Some(held) = api.ai_accounts.settled.get() {
        return Ok(Arc::clone(held));
    }
    let start = api.agent_host.soon(api).await;
    Ok(Box::pin(after(api, start)).await?)
}

async fn after<S: Services>(api: &Arc<Api<S>>, start: HostStart) -> Result<Arc<Accounts<S>>, Error> {
    let mut before = api.ai_accounts.before.lock().await;
    if let Some(held) = api.ai_accounts.settled.get() {
        return Ok(Arc::clone(held));
    }
    match start {
        HostStart::Settled(host) => {
            let accounts = assemble(api, host.as_ref(), before.as_deref()).await?;
            let settled = api.ai_accounts.settled.get_or_init(async || accounts).await;
            *before = None;
            Ok(Arc::clone(settled))
        }
        HostStart::Waiting => {
            if let Some(held) = before.as_ref() {
                return Ok(Arc::clone(held));
            }
            let accounts = assemble(api, None, None).await?;
            *before = Some(Arc::clone(&accounts));
            Ok(accounts)
        }
    }
}

pub(in crate::api) fn may_use_ai<S: Services>(api: &Weak<Api<S>>) -> MayUseAi {
    let api = Weak::clone(api);
    Arc::new(move |reader: &str| {
        let Some(store) = api.upgrade().and_then(|api| api.store().ok()) else {
            return false;
        };
        store
            .read(|db| person_may::<S>(db, reader, Through::App, Permission::UseAi))
            .unwrap_or(false)
    })
}

async fn assemble<S: Services>(
    api: &Arc<Api<S>>,
    host: Option<&Arc<AgentHost>>,
    earlier: Option<&Accounts<S>>,
) -> Result<Arc<Accounts<S>>, Error> {
    let store = api.store()?;
    let harnesses = S::harnesses(api.plugin_host().await);
    let weak: Weak<Api<S>> = Arc::downgrade(api);
    let aead = Weak::clone(&weak);
    let openrouter_api = api
        .config
        .ai
        .openrouter_api
        .clone()
        .unwrap_or_else(|| OPENROUTER_API.to_owned());
    Ok(Arc::new(S::ai_accounts(
        store,
        Arc::new(move || aead.upgrade().and_then(|api| api.aead())),
        host,
        harnesses,
        Setup {
            openrouter_api,
            turns: Arc::new(super::ai_turns::Desk(Arc::downgrade(api))),
            earlier,
            may_use_ai: may_use_ai(&weak),
        },
    )))
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => list(api, &call.parts).await,
        Route::Agree(provider) => agree(api, &mut call, &provider).await,
        Route::Answer(provider) => answer(api, &mut call, &provider).await,
        Route::Begin(provider) => begin(api, &call.parts, &provider).await,
        Route::Complete(provider, flow) => complete(api, &mut call, &provider, &flow).await,
        Route::Progress(provider, flow) => progress(api, &call.parts, &provider, &flow).await,
        Route::Cancel(provider, flow) => cancel(api, &call.parts, &provider, &flow).await,
        Route::Handoff(provider) => handoff(api, &call.parts, &provider).await,
        Route::Redeem(provider) => redeem(api, &mut call, &provider).await,
        Route::Handed(provider) => handed(api, &mut call, &provider).await,
        Route::Disconnect(provider) => disconnect(api, &call.parts, &provider).await,
        Route::Settle(provider) => settle(api, &call.parts, provider).await,
    };
    Ok(finish(Private::After, result))
}

fn surface(parts: &Parts) -> Surface {
    Surface::of(parts.headers.get("X-WordPerch-Surface").and_then(|v| v.to_str().ok()))
}

pub(super) async fn reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<String, Stop> {
    let token = token(api, parts, display).await?;
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), display, now()))
        .await?;
    Ok(grant.id)
}

async fn signer<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(String, Surface), Stop> {
    Ok((reader(api, parts, false).await?, surface(parts)))
}

async fn entry<S: Services>(api: &Arc<Api<S>>, provider: &str) -> Result<Entry<S>, Stop> {
    let accounts = accounts(api).await?;
    let provider = provider.to_owned();
    Ok(api.db(move |_| accounts.get(&provider)).await?)
}

fn guarded(trusted_origin: bool) -> Result<(), Stop> {
    if trusted_origin { Ok(()) } else { Err(untrusted()) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Disclosed {
    version: String,
    adults_only: bool,
    points: Vec<String>,
    manage: Option<String>,
    agreed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    provider: String,
    label: String,
    domain: String,
    state: String,
    method: &'static str,
    last_used_at: Option<i64>,
    credential: Option<String>,
    tasks: Vec<String>,
    cost: Option<String>,
    data_handling: Option<String>,
    reason: Option<String>,
    harness: Option<String>,
    monogram: Option<String>,
    disclosure: Option<Disclosed>,
    question: Option<AiQuestion>,
    manage: Option<String>,
    history: Vec<AiSignInEvent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    connections: Vec<Connection>,
    sign_in_here: bool,
    unresolved: Vec<AiUnresolved>,
}

async fn held_in_vault<S: Services>(api: &Arc<Api<S>>, reader: &str, entries: &[Entry<S>]) -> Vec<Status> {
    if entries.iter().all(|e| e.slot.is_none()) {
        return Vec::new();
    }
    let who = reader.to_owned();
    api.db(move |store| store.read(|db| S::AccountsVault::statuses(db, &who, now())))
        .await
        .unwrap_or_default()
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let mine = cookie(&parts.headers, READER_COOKIE).is_some();
    if !mine && cookie(&parts.headers, DISPLAY_COOKIE).is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    let reader = reader(api, parts, !mine).await?;
    let owns = mine && super::access::of(parts)?.may::<S>(Permission::ManageServer);
    if owns {
        super::marketplace::claim(api, &reader).await?;
    }
    let language = super::support::language(parts);
    let accounts = accounts(api).await?;
    let asking = Arc::clone(&accounts);
    let entries = api.db(move |_| accounts.entries()).await?;
    let held = held_in_vault(api, &reader, &entries).await;
    let events = if mine {
        history::of(api, &reader).await?
    } else {
        Vec::new()
    };
    let mut connections = Vec::new();
    for entry in entries {
        let kept = entry
            .slot
            .and_then(|slot| held.iter().find(|s| s.kind == slot.kind && s.provider == slot.provider));
        let not_for = (entry.not_for)(&reader);
        let agreement = entry.connections.agreement(&reader)?;
        let state = match (&not_for, kept.map(|k| k.state.as_str())) {
            (Some(_), _) => "not_for_you".to_owned(),
            (None, Some("needs_relink" | "expired")) => "needs_sign_in".to_owned(),
            (None, _) if agreement == Agreement::Outdated => "needs_sign_in".to_owned(),
            (None, _) => entry
                .connections
                .status(&reader)
                .await
                .map_or_else(|_| "unavailable".to_owned(), |s| s.wire().to_owned()),
        };
        let question = asking.question(&entry.id, &reader, owns)?.map(question);
        let declared = entry.connections.declaration();
        connections.push(Connection {
            provider: entry.id.to_string(),
            label: entry.label.to_string(),
            domain: entry.domain.to_string(),
            state,
            method: entry.method,
            last_used_at: kept.and_then(|k| k.last_used_at),
            credential: entry
                .slot
                .filter(|_| entry.method == "api_key")
                .map(|slot| format!("{}/{}", slot.kind, slot.provider)),
            tasks: declared.task_names(),
            cost: Some(entry.cost.as_ref().unwrap_or(&declared.cost).pick(language).to_owned()),
            data_handling: Some(
                entry
                    .data_handling
                    .as_ref()
                    .unwrap_or(&declared.data_handling)
                    .pick(language)
                    .to_owned(),
            ),
            reason: not_for.map(|told| told.pick(language).to_owned()),
            harness: entry.harness.as_ref().map(ToString::to_string),
            monogram: declared.monogram.as_ref().map(ToString::to_string),
            disclosure: disclosed(entry.connections.disclosure(), agreement),
            question,
            manage: entry.connections.access_page().map(str::to_owned),
            history: history::for_account(&events, &entry.id),
        });
    }
    Ok(ok(&Listed {
        connections,
        sign_in_here: mine,
        unresolved: if mine {
            unresolved::<S>(&asking, &reader)?
        } else {
            Vec::new()
        },
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    flow: String,
    authorize_url: String,
    domain: String,
    expires_at: i64,
    user_code: Option<String>,
}

impl From<wordperch_providers_api::readers::Pending> for Started {
    fn from(pending: wordperch_providers_api::readers::Pending) -> Self {
        Self {
            flow: pending.id,
            authorize_url: pending.authorize_url,
            domain: pending.domain,
            expires_at: pending.expires_at,
            user_code: pending.user_code,
        }
    }
}

#[derive(Serialize)]
struct Account {
    provider: String,
    state: &'static str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Agreed {
    version: String,
    #[serde(default)]
    adult: bool,
}

async fn agree<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    if surface == Surface::Tv {
        return Err(Error::Failure(code(&entry.id, "sign_in_on_tv")).into());
    }
    let input: Agreed = call.json(512, code(&entry.id, "agreement_changed")).await?;
    let connections = Arc::clone(&entry.connections);
    api.db(move |_| connections.agree(&reader, &input.version, input.adult))
        .await?;
    Ok(no_content())
}

fn question(asked: Asked) -> AiQuestion {
    let (state, choice) = match asked.answer {
        Answer::Waiting => (AiQuestionState::Waiting, None),
        Answer::Given(choice) => (AiQuestionState::Given, Some(choice)),
        Answer::Passed(choice) => (AiQuestionState::Passed, Some(choice)),
        Answer::Elsewhere => (AiQuestionState::Elsewhere, None),
    };
    let links = asked.links.into_iter();
    AiQuestion {
        version: asked.version,
        vendor: asked.vendor,
        points: asked.points,
        links: links
            .map(|(label, address)| AiQuestionLink { label, address })
            .collect(),
        label: asked.label,
        about: asked.about,
        reach: asked.reach,
        state,
        choice,
    }
}

async fn answer<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    if surface == Surface::Tv {
        return Err(Error::Failure(code(&entry.id, "sign_in_on_tv")).into());
    }
    let input: AiAnswer = call.json(512, code(&entry.id, "agreement_changed")).await?;
    let owns = super::access::of(&call.parts)?.may::<S>(Permission::ManageServer);
    let accounts = accounts(api).await?;
    api.db(move |_| accounts.answer_question(&entry.id, &reader, owns, &input.version, input.choice))
        .await?;
    Ok(no_content())
}

async fn begin<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, surface) = signer(api, parts).await?;
    if super::access::of(parts)?.may::<S>(Permission::ManageServer) {
        super::marketplace::claim(api, &reader).await?;
    }
    let entry = entry(api, provider).await?;
    let pending = entry.connections.begin(&reader, surface).await?;
    Ok(ok(&Started::from(pending)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Code {
    code: String,
}

async fn complete<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    provider: &str,
    flow: &str,
) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    id_in(flow, 16..=128, code(&entry.id, "sign_in_invalid"))?;
    let input: Code = call.json(4096, code(&entry.id, "sign_in_code_format")).await?;
    let status: AccountStatus = entry.connections.complete(&reader, surface, flow, &input.code).await?;
    if entry.method == "api_key" {
        super::tv::lent::connected(api, &reader).await;
    }
    Ok(ok(&Account {
        provider: entry.id.to_string(),
        state: status.wire(),
    }))
}

async fn progress<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str, flow: &str) -> Result<Response, Stop> {
    let (reader, _) = signer(api, parts).await?;
    let entry = entry(api, provider).await?;
    Ok(ok(&Account {
        provider: entry.id.to_string(),
        state: entry.connections.progress(&reader, flow),
    }))
}

async fn cancel<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str, flow: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, _) = signer(api, parts).await?;
    entry(api, provider).await?.connections.cancel_sign_in(&reader, flow);
    Ok(no_content())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Handoff {
    reference: String,
    expires_at: i64,
}

async fn asking<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(String, Surface), Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_some() {
        signer(api, parts).await
    } else if cookie(&parts.headers, DISPLAY_COOKIE).is_some() {
        Ok((reader(api, parts, true).await?, Surface::Tv))
    } else {
        Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")))
    }
}

async fn handoff<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, surface) = asking(api, parts).await?;
    let reference = entry(api, provider).await?.connections.handoff(&reader, surface)?;
    Ok(ok(&Handoff {
        reference: reference.reference,
        expires_at: reference.expires_at,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Redeem {
    reference: String,
}

async fn redeem<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    let input: Redeem = call.json(512, code(&entry.id, "handoff_invalid")).await?;
    let pending = entry.connections.redeem(&reader, surface, &input.reference).await?;
    Ok(ok(&Started::from(pending)))
}

async fn handed<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, _) = asking(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    let input: Redeem = call.json(512, code(&entry.id, "handoff_invalid")).await?;
    Ok(ok(&Account {
        provider: entry.id.to_string(),
        state: entry.connections.handed(&reader, &input.reference),
    }))
}

fn disclosed(shown: Option<&Disclosure>, agreement: Agreement) -> Option<Disclosed> {
    shown.map(|shown| Disclosed {
        version: shown.version.clone(),
        adults_only: shown.adults_only,
        points: shown.points.clone(),
        manage: shown.manage.clone(),
        agreed: agreement == Agreement::Given,
    })
}

fn unresolved<S: Services>(accounts: &Accounts<S>, reader: &str) -> Result<Vec<AiUnresolved>, Error> {
    let shown = |left: Unresolved| AiUnresolved {
        provider: left.provider,
        label: left.label,
        page: left.page,
        held: left.held,
        since: left.since,
    };
    Ok(accounts.unresolved(reader)?.into_iter().map(shown).collect())
}

async fn disconnect<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, _) = signer(api, parts).await?;
    let entry = entry(api, provider).await?;
    let ended = entry.connections.disconnect(&reader).await?;
    Ok(ok(&AiDisconnected {
        provider: entry.id.to_string(),
        removed: ended.removed,
        access: ended.access.map(|access| match access {
            Access::Revoked => AiAccess::Revoked,
            Access::Open => AiAccess::Open,
            Access::Unresolved => AiAccess::Unresolved,
        }),
    }))
}

async fn settle<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: String) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, _) = signer(api, parts).await?;
    let accounts = accounts(api).await?;
    api.db(move |_| accounts.settle(&reader, &provider)).await?;
    Ok(no_content())
}
