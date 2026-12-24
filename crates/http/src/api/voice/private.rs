use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_permissions_api::Permission;
use wordperch_contract::types::{OwnerVoice, OwnerVoiceChange};
use wordperch_intelligence_api::providers::accounts::{Accounts as _, OwnerVoice as Voice};
use wordperch_permissions_api::Permission;
use wordperch_store::now;

use super::{READER_COOKIE, owner};
use crate::Services;
use crate::api::Api;
use crate::api::access;
use crate::api::account::{Call, Stop, sent_from_here};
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
    Ok(found.into_iter().map(|voice| told(voice, reader.as_deref())).collect())
}

fn told(voice: Voice, reader: Option<&str>) -> OwnerVoice {
    OwnerVoice {
        on: voice.reader.is_some(),
        yours: voice.reader.is_some() && voice.reader.as_deref() == reader,
        id: voice.id,
        name: voice.name,
        provider: voice.vendor,
        reason: voice.reason,
        points: voice.points,
        version: voice.version,
    }
}

pub(in crate::api) async fn owns<S: Services>(api: &Arc<Api<S>>, parts: &Parts, reader: &str) -> Result<bool, Stop> {
    if access::of(parts)?.may::<S>(Permission::ManageServer) {
        return Ok(true);
    }
    let reader = reader.to_owned();
    let found = api
        .db(move |store| store.read(S::AccountsAdminTrust::linked_accounts))
        .await?;
    Ok(found.contains(&reader))
}

pub(super) async fn waiting<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: &str,
) -> Result<Vec<OwnerVoice>, Stop> {
    let accounts = crate::api::ai_accounts::accounts(api).await?;
    let found = accounts
        .waiting_owner_voices(reader, owns(api, parts, reader).await?)
        .await?;
    Ok(found.into_iter().map(|voice| told(voice, Some(reader))).collect())
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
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
