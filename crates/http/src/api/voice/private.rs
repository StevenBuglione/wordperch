use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_contract::types::{OwnerVoice, OwnerVoiceChange};
use wordperch_intelligence_api::providers::accounts::Accounts as _;
use wordperch_store::now;

use super::{READER_COOKIE, owner};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, owner_session, trusted, untrusted};
use crate::api::support::{cookie, error};

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Option<String> {
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned)?;
    if !api.serves_library().await {
        return None;
    }
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, Some(&token), false, now()))
        .await;
    grant.ok().map(|grant| grant.id)
}

pub(super) async fn listed<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Vec<OwnerVoice>, Stop> {
    let accounts = crate::api::ai_accounts::accounts(api).await?;
    let found = api.db(move |_| accounts.owner_voices()).await?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let reader = signed_in(api, parts).await;
    let shown = found.into_iter().map(|voice| OwnerVoice {
        on: voice.reader.is_some(),
        yours: voice.reader.is_some() && voice.reader == reader,
        id: voice.id,
        name: voice.name,
        provider: voice.vendor,
        reason: voice.reason,
        points: voice.points,
        version: voice.version,
    });
    Ok(shown.collect())
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner_session(api, &call.parts).await?;
    let change: OwnerVoiceChange = call.json(2048, "invalid_voice_request").await?;
    let accounts = crate::api::ai_accounts::accounts(api).await?;
    if change.on {
        let reader = signed_in(api, &call.parts).await;
        let reader = reader.ok_or_else(|| Stop::Reply(error(StatusCode::CONFLICT, "voice_reader_required")))?;
        let agreed = change.agreed.unwrap_or_default();
        api.db(move |_| accounts.allow_owner_voice(&id, &reader, &agreed))
            .await?;
    } else {
        api.db(move |_| accounts.end_owner_voice(&id)).await?;
    }
    owner::shown(api, &call.parts).await
}
