use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{SpeechService, SpeechServiceChange};
use wordperch_crypto::aad;
use wordperch_speech_api::{Choices as _, Connect as _, KeyChange, Saved, Service};

use super::{opened, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, no_content, ok, owner_session, trusted, untrusted};
use crate::api::support::error;

const MOST_VOICES: usize = 100;

fn stop(code: &'static str) -> Stop {
    Stop::Reply(error(StatusCode::UNPROCESSABLE_ENTITY, code))
}

async fn saved<S: Services>(api: &Arc<Api<S>>) -> Result<Option<Saved>, Stop> {
    Ok(api.db(|store| store.read(S::SpeechChoices::service)).await?)
}

async fn shown<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    let (service, has_key) = saved(api)
        .await?
        .map_or_default(|saved| (saved.service, saved.sealed_key.is_some()));
    Ok(ok(&SpeechService {
        address: service.address,
        has_key,
        has_certificate: service.certificate.is_some(),
        model: service.model,
        voices: service.voices,
    }))
}

pub(super) async fn service<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner_session(api, parts).await?;
    shown(api).await
}

pub(super) async fn disconnect<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_session(api, parts).await?;
    api.db(|store| store.write(|tx| S::SpeechChoices::forget(tx))).await?;
    Ok(no_content())
}

fn entered(change: &SpeechServiceChange, before: Option<&Saved>) -> Result<Service, Stop> {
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
        Err(stop("invalid_speech_service"))
    }
}

pub(super) async fn connect<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner_session(api, &call.parts).await?;
    let change: SpeechServiceChange = call.json(65_536, "invalid_speech_service").await?;
    let before = saved(api).await?;
    let service = entered(&change, before.as_ref())?;
    let kept = before.as_ref().filter(|saved| saved.sealed_key.is_some());
    if change.key.is_none() && kept.is_some_and(|saved| saved.service.address != service.address) {
        return Err(stop("speech_key_needed"));
    }
    let new = change.key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    let old = if change.key.is_none() {
        kept.and_then(|saved| opened(api, saved))
    } else {
        None
    };
    let connected =
        S::SpeechConnect::connect(&service, new.or(old.as_deref())).map_err(|_| stop("speech_address_refused"))?;
    let voices = connected.speaker.voices().await.map_err(|failure| refused(&failure))?;
    if voices.is_empty() {
        return Err(stop("speech_voices_needed"));
    }
    let sealed = new.map(|key| sealed(api, key)).transpose()?;
    let removes = change.key.is_some() && sealed.is_none();
    api.db(move |store| {
        store.write(|tx| {
            let key = match sealed.as_deref() {
                Some(sealed) => KeyChange::Set(sealed),
                None if removes => KeyChange::Remove,
                None => KeyChange::Keep,
            };
            S::SpeechChoices::save(tx, &service, key, wordperch_store::now())
        })
    })
    .await?;
    shown(api).await
}

fn sealed<S: Services>(api: &Api<S>, key: &str) -> Result<Vec<u8>, Stop> {
    api.installation_key()
        .and_then(|aead| aead.encrypt(key.as_bytes(), aad::SPEECH_SERVICE_KEY).ok())
        .ok_or_else(|| stop("speech_key_unavailable"))
}
