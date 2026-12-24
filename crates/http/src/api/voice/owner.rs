use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{VoiceAgentName, VoiceFirstAgent, VoiceService, VoiceServiceChange, VoiceTest};
use wordperch_crypto::aad;
use wordperch_harness_api::{Failure, Problem};
use wordperch_intelligence_api::voice::session::{SessionCalls as _, Trial};
use wordperch_plugins_api::host::VOICE_SERVICE;
use wordperch_store::{Error, now};
use wordperch_voice_api::{Choices as _, Connect as _, KeyChange, Saved, Service, VoiceAgent};

use super::agents::{everyone, opened, server};
use super::private;
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, no_content, ok, owner_session, trusted, untrusted};
use crate::api::marketplace::need;
use crate::api::support::error;

const MOST_VOICES: usize = 100;

fn stop(code: &'static str) -> Stop {
    Stop::Reply(error(StatusCode::UNPROCESSABLE_ENTITY, code))
}

pub(super) fn refused(failure: &Failure) -> Stop {
    let (status, code) = match failure.problem {
        Problem::Account | Problem::SignedOut => (StatusCode::BAD_GATEWAY, "voice_key_rejected"),
        Problem::Unavailable | Problem::OutcomeUnknown => (StatusCode::SERVICE_UNAVAILABLE, "voice_unavailable"),
        Problem::Credit | Problem::Quota => (StatusCode::BAD_GATEWAY, "voice_out_of_credit"),
        Problem::Cancelled | Problem::NotAllowed | Problem::Failed | Problem::Unsupported => {
            (StatusCode::BAD_GATEWAY, "voice_failed")
        }
    };
    Stop::Reply(error(status, code))
}

async fn saved<S: Services>(api: &Arc<Api<S>>) -> Result<Option<Saved>, Stop> {
    Ok(api.db(|store| store.read(S::VoiceChoices::service)).await?)
}

pub(super) async fn shown<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let owner_voices = private::listed(api, parts).await?;
    let private = |id: &str| owner_voices.iter().any(|voice| voice.id == id);
    let (service, has_key) = saved(api)
        .await?
        .map_or_default(|saved| (saved.service, saved.sealed_key.is_some()));
    let agent = api.db(|store| store.read(S::VoiceChoices::first)).await?;
    let named = |agent: Arc<dyn VoiceAgent>| VoiceAgentName {
        id: agent.about().id.clone(),
        name: agent.about().name.clone(),
        destination: agent.about().destination.clone(),
        provider: agent.about().supplier.clone(),
    };
    Ok(ok(&VoiceService {
        address: service.address,
        has_key,
        has_certificate: service.certificate.is_some(),
        model: service.model,
        voices: service.voices,
        agent,
        agents: everyone(api, None)
            .await?
            .into_iter()
            .filter(|agent| !private(&agent.about().id))
            .map(named)
            .collect(),
        owner_voices,
        plugin: need(api, VOICE_SERVICE).await,
    }))
}

pub(super) async fn service<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner_session(api, parts).await?;
    shown(api, parts).await
}

pub(super) async fn disconnect<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_session(api, parts).await?;
    api.db(|store| store.write(|tx| S::VoiceChoices::forget(tx))).await?;
    Ok(no_content())
}

pub(super) async fn first<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner_session(api, &call.parts).await?;
    let change: VoiceFirstAgent = call.json(2048, "invalid_voice_request").await?;
    if let Some(id) = &change.agent
        && (everyone(api, None).await?.iter().all(|agent| agent.about().id != *id)
            || private::listed(api, &call.parts)
                .await?
                .iter()
                .any(|voice| voice.id == *id))
    {
        return Err(Stop::Fail(Error::Failure("voice_agent_not_found")));
    }
    api.db(move |store| store.write(|tx| S::VoiceChoices::set_first(tx, change.agent.as_deref())))
        .await?;
    shown(api, &call.parts).await
}

pub(super) async fn test<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_session(api, parts).await?;
    let agent = server(api)
        .await?
        .ok_or(Stop::Fail(Error::Failure("voice_agent_not_found")))?;
    let trial = S::AiVoiceSession::trial(agent.as_ref(), true).await;
    let Trial { answer, spoken, millis } = trial.map_err(|failure| refused(&failure))?;
    Ok(ok(&VoiceTest { answer, spoken, millis }))
}

fn entered(change: &VoiceServiceChange, before: Option<&Saved>) -> Result<Service, Stop> {
    let sized = |text: &str, most: usize| text.chars().count() <= most;
    let previous = before.map_or_default(|saved| saved.service.clone());
    let voices = change.voices.clone().unwrap_or(previous.voices);
    let service = Service {
        address: change.address.trim().to_owned(),
        certificate: change
            .certificate
            .clone()
            .or(previous.certificate)
            .filter(|pem| !pem.trim().is_empty()),
        model: change.model.clone().unwrap_or(previous.model).trim().to_owned(),
        voices: voices
            .iter()
            .map(|voice| voice.trim().to_owned())
            .filter(|voice| !voice.is_empty())
            .collect(),
    };
    let fits = sized(&service.address, 500)
        && sized(&service.model, 100)
        && service.certificate.as_deref().is_none_or(|pem| sized(pem, 32_000))
        && change.key.as_deref().is_none_or(|key| sized(key, 4000))
        && service.voices.len() <= MOST_VOICES
        && service.voices.iter().all(|voice| sized(voice, 100));
    if fits {
        Ok(service)
    } else {
        Err(stop("invalid_voice_service"))
    }
}

pub(super) async fn connect<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner_session(api, &call.parts).await?;
    let change: VoiceServiceChange = call.json(65_536, "invalid_voice_service").await?;
    let before = saved(api).await?;
    let service = entered(&change, before.as_ref())?;
    let kept = before.as_ref().filter(|saved| saved.sealed_key.is_some());
    if change.key.is_none() && kept.is_some_and(|saved| saved.service.address != service.address) {
        return Err(stop("voice_key_needed"));
    }
    let new = change.key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    let old = kept
        .filter(|_| change.key.is_none())
        .and_then(|saved| opened(api, saved));
    let format = crate::api::plugins::voice_format(api).await;
    let format = format.ok_or_else(|| Stop::Reply(error(StatusCode::CONFLICT, "voice_plugin_needed")))?;
    let agent = S::VoiceConnect::connect(&service, new.or(old.as_deref()), &format)
        .map_err(|_| stop("voice_address_refused"))?;
    S::AiVoiceSession::trial(agent.as_ref(), false)
        .await
        .map_err(|failure| refused(&failure))?;
    let sealed = new.map(|key| sealed(api, key)).transpose()?;
    let removes = change.key.is_some() && sealed.is_none();
    api.db(move |store| {
        store.write(|tx| {
            let key = match sealed.as_deref() {
                Some(sealed) => KeyChange::Set(sealed),
                None if removes => KeyChange::Remove,
                None => KeyChange::Keep,
            };
            S::VoiceChoices::save(tx, &service, key, now())
        })
    })
    .await?;
    shown(api, &call.parts).await
}

fn sealed<S: Services>(api: &Api<S>, key: &str) -> Result<Vec<u8>, Stop> {
    api.installation_key()
        .and_then(|aead| aead.encrypt(key.as_bytes(), aad::VOICE_SERVICE_KEY).ok())
        .ok_or_else(|| stop("voice_key_unavailable"))
}
