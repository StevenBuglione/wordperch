use super::{Account, DISPLAY_COOKIE, READER_COOKIE, Started, entry, guarded, reader, signer};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, trusted};
use crate::api::support::{cookie, error};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::{Surface, code};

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

pub(super) async fn handoff<S: Services>(api: &Arc<Api<S>>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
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

pub(super) async fn redeem<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    let input: Redeem = call.json(512, code(&entry.id, "handoff_invalid")).await?;
    let pending = entry.connections.redeem(&reader, surface, &input.reference).await?;
    Ok(ok(&Started::from(pending)))
}

pub(super) async fn handed<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, _) = asking(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    let input: Redeem = call.json(512, code(&entry.id, "handoff_invalid")).await?;
    Ok(ok(&Account {
        provider: entry.id.to_string(),
        state: entry.connections.handed(&reader, &input.reference),
    }))
}
