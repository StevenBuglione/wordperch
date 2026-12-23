use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::settings::SettingsCalls as _;
use wordperch_intelligence_api::usage::UsageCalls as _;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_intelligence_api::settings::Change;

use wordperch_store::{Error, now};

use crate::Ports;
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Private, Stop, ok, owner, trusted, untrusted};
use crate::api::support::{cookie, error, failure};

const READER_COOKIE: &str = "wordperch-reader";

type Answer = (Private, Result<Response, Stop>);

pub(super) async fn usage<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Answer {
    let answer = async {
        owner(api, parts).await?;
        let totals = api
            .db(|store| store.read(|db| S::AiUsage::readers::<Ports<S>>(db, now())))
            .await?;
        Ok(ok(&totals))
    };
    (Private::Before, answer.await)
}

async fn current<S: Services>(api: &Arc<Api<S>>) -> Result<wordperch_intelligence_api::settings::Body, Stop> {
    let providers = crate::api::marketplace::providers(api).await;
    Ok(api
        .db(move |store| store.read(|db| S::AiSettings::read(db, &providers)))
        .await?)
}

pub(super) async fn settings<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Answer {
    let answer = async {
        owner(api, parts).await?;
        Ok(ok(&current(api).await?))
    };
    (Private::Before, answer.await)
}

fn conflict(code: &str) -> Stop {
    Stop::Reply(error(StatusCode::CONFLICT, code))
}

pub(in crate::api) async fn signed_in_reader<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
) -> Result<Option<String>, Stop> {
    if !api.serves_library().await {
        return Ok(None);
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, now()))
        .await;
    Ok(grant.ok().map(|g| g.id))
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Answer {
    (Private::Before, change_settings(api, call).await)
}

async fn change_settings<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let body: Change = super::object(call, 2048, "invalid_settings").await?;
    if body.reader_open_code.is_some() && crate::api::marketplace::providers(api).await.openrouter.is_some() {
        return Err(conflict("reader_keys_fixed"));
    }
    let reader = if body.codex_operator == Some(true) {
        match signed_in_reader(api, &call.parts).await? {
            Some(reader) => Some(reader),
            None => return Err(conflict("codex_operator_reader_required")),
        }
    } else {
        None
    };
    let names_open_code = body.reader_open_code.is_some();
    let refused_voice = body.codex_voice == Some(true)
        && body.codex_operator != Some(true)
        && (body.codex_operator == Some(false)
            || api
                .db(|store| store.read(S::AiSettings::codex_operator))
                .await?
                .is_none());
    if refused_voice {
        return Err(conflict("codex_voice_operator_required"));
    }
    let applied = api
        .db(move |store| store.write(|tx| S::AiSettings::write::<Ports<S>>(tx, &body, reader.as_deref(), now())))
        .await?;
    if !applied {
        return Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_settings")));
    }
    if names_open_code {
        let after = api.db(|store| store.read(S::AiSettings::reader_open_code)).await?;
        if let Some(refused) = api.config.ai.open_code_refusal(&after) {
            return Err(Stop::Reply(failure(&Error::Unhandled(refused.to_owned()))));
        }
    }
    Ok(ok(&current(api).await?))
}
