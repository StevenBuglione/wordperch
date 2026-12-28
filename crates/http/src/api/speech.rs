mod owner;
mod reading;
pub(super) mod receipts;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
mod timed;

use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use wordperch_contract::types::{PluginPayer, SpeechConsent, SpeechSpeaker, SpeechSpeakers, SpeechVoice, SpeechVoices};
use wordperch_speech_api::{Choices as _, Connect as _, Connected, Failure, Saved, Speaker};
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, trusted, untrusted};
use super::reading::signed_in;
use super::support::error;
use super::tv::lent;
use crate::Services;

const SERVER: &str = "server";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Service,
    Connect,
    Disconnect,
    Speakers { display: bool },
    Consent(String),
    Voices { display: bool, speaker: String },
    Read { display: bool, speaker: String },
    ReadTimed { display: bool, speaker: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "admin/speech" {
        return match *method {
            Method::GET => Some(Route::Service),
            Method::PUT => Some(Route::Connect),
            Method::DELETE => Some(Route::Disconnect),
            _ => None,
        };
    }
    let (display, rest) = match local.strip_prefix("display/me/speech") {
        Some(rest) => (true, rest),
        None => (false, local.strip_prefix("me/speech")?),
    };
    if rest.is_empty() {
        return (*method == Method::GET).then_some(Route::Speakers { display });
    }
    let (speaker, action) = match rest.strip_prefix('/')?.split_once('/') {
        Some((speaker, action)) => (speaker, action),
        None => (rest.strip_prefix('/')?, ""),
    };
    let speaker = super::segment(speaker)?;
    match (method, action) {
        (&Method::PUT, "") if !display => Some(Route::Consent(speaker)),
        (&Method::GET, "voices") => Some(Route::Voices { display, speaker }),
        (&Method::POST, "readings") => Some(Route::Read { display, speaker }),
        (&Method::POST, "readings/timed") => Some(Route::ReadTimed { display, speaker }),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Service => owner::service(api).await,
        Route::Connect => owner::connect(api, &mut call).await,
        Route::Disconnect => owner::disconnect(api, &call.parts).await,
        Route::Speakers { display } => speakers(api, &call.parts, display).await,
        Route::Consent(speaker) => consent(api, &mut call, speaker).await,
        Route::Voices { display, speaker } => voices(api, &call.parts, display, &speaker).await,
        Route::Read { display, speaker } => reading::read(api, &mut call, display, speaker).await,
        Route::ReadTimed { display, speaker } => timed::read(api, &mut call, display, speaker).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug, Default)]
pub(super) struct Held(Mutex<Option<(Saved, Connected)>>);

#[derive(Debug, Clone)]
struct Found {
    id: String,
    name: String,
    destination: String,
    kept: Option<String>,
    paid_by: PluginPayer,
    speaker: Arc<dyn Speaker>,
}

fn opened<S: Services>(api: &Api<S>, saved: &Saved) -> Option<String> {
    let sealed = saved.sealed_key.as_deref()?;
    let plain = api
        .installation_key()?
        .decrypt(sealed, wordperch_crypto::aad::SPEECH_SERVICE_KEY)
        .ok()?;
    String::from_utf8(plain).ok()
}

async fn connected<S: Services>(api: &Arc<Api<S>>) -> Result<Option<(Saved, Connected)>, Stop> {
    let Some(saved) = api.db(|store| store.read(S::SpeechChoices::service)).await? else {
        return Ok(None);
    };
    let mut held = api.speech.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(ready) = held.as_ref().filter(|(known, _)| *known == saved) {
        return Ok(Some(ready.clone()));
    }
    let key = opened(api, &saved);
    if saved.sealed_key.is_some() && key.is_none() {
        tracing::warn!("the speech service's key could not be opened");
        return Ok(None);
    }
    *held = S::SpeechConnect::connect(&saved.service, key.as_deref())
        .inspect_err(|_| tracing::warn!("the saved speech service could not be used"))
        .ok()
        .map(|connected| (saved, connected));
    Ok(held.clone())
}

async fn everyone<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<Found>, Stop> {
    let mut found: Vec<Found> = connected(api)
        .await?
        .map(|(saved, connected)| Found {
            id: SERVER.to_owned(),
            name: connected.destination.clone(),
            destination: connected.destination,
            kept: None,
            paid_by: if saved.sealed_key.is_some() {
                PluginPayer::Owner
            } else {
                PluginPayer::Nobody
            },
            speaker: connected.speaker,
        })
        .into_iter()
        .collect();
    let plugins = super::plugins::speakers(api, reader).await?;
    found.extend(plugins.into_iter().filter(|p| p.id != SERVER).map(|plugin| Found {
        id: plugin.id,
        name: plugin.name,
        destination: plugin.destination,
        paid_by: plugin.data.as_ref().map_or(PluginPayer::Nobody, |data| data.paid_by),
        kept: plugin.data.map(|data| data.kept),
        speaker: plugin.speaker,
    }));
    Ok(found)
}

async fn one<S: Services>(api: &Arc<Api<S>>, reader: &str, speaker: &str) -> Result<Found, Stop> {
    everyone(api, reader)
        .await?
        .into_iter()
        .find(|found| found.id == speaker)
        .ok_or(Stop::Fail(Error::Failure("speaker_not_found")))
}

async fn allowed<S: Services>(api: &Arc<Api<S>>, reader: &str, found: &[Found]) -> Result<Vec<bool>, Stop> {
    let reader = reader.to_owned();
    let asked: Vec<(String, String)> = found
        .iter()
        .map(|one| (one.id.clone(), one.destination.clone()))
        .collect();
    let agreed = api.db(move |store| {
        store.read(|db| {
            asked
                .iter()
                .map(|(id, to)| Ok(!receipts::leaves(to) || S::SpeechChoices::allowed(db, &reader, id, to)?))
                .collect::<wordperch_store::Result<Vec<bool>>>()
        })
    });
    Ok(agreed.await?)
}

fn withheld(paid_by: PluginPayer, lent: bool) -> bool {
    !lent && paid_by == PluginPayer::Reader
}

async fn listed<S: Services>(api: &Arc<Api<S>>, reader: &str, tv: Option<&str>) -> Result<Response, Stop> {
    let found = everyone(api, reader).await?;
    let lent = lent::may_ask(api, tv, true).await.is_ok();
    let agreed = allowed(api, reader, &found).await?;
    let speakers = found
        .into_iter()
        .zip(agreed)
        .map(|(one, allowed)| SpeechSpeaker {
            id: one.id,
            name: one.name,
            destination: one.destination,
            kept: one.kept,
            paid_by: one.paid_by,
            allowed: allowed && !withheld(one.paid_by, lent),
            not_on_this_tv: withheld(one.paid_by, lent).then_some(true),
            word_times: Some(one.speaker.word_times()),
        })
        .collect();
    Ok(ok(&SpeechSpeakers { speakers }))
}

async fn speakers<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    listed(api, &reader.grant.id, reader.device.as_deref()).await
}

async fn consent<S: Services>(api: &Arc<Api<S>>, call: &mut Call, speaker: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, &call.parts, false, true).await?;
    let change: SpeechConsent = call.json(2048, "invalid_speech_request").await?;
    let principal = reader.grant.id.clone();
    if change.allowed {
        let found = one(api, &principal, &speaker).await?;
        if found.destination != change.destination {
            return Err(Stop::Fail(Error::Failure("speech_destination_changed")));
        }
    }
    let who = principal.clone();
    api.db(move |store| {
        store.write(|tx| {
            if change.allowed {
                S::SpeechChoices::allow(tx, &who, &speaker, &change.destination, wordperch_store::now())
            } else {
                S::SpeechChoices::withdraw(tx, &who, &speaker)
            }
        })
    })
    .await?;
    listed(api, &principal, None).await
}

async fn voices<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, speaker: &str) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let found = one(api, &reader.grant.id, speaker).await?;
    let voices = found.speaker.voices().await.map_err(|failure| refused(&failure))?;
    let voices = voices
        .into_iter()
        .map(|voice| SpeechVoice {
            id: voice.id,
            name: voice.name,
            language: voice.language,
            description: None,
        })
        .collect();
    Ok(ok(&SpeechVoices { voices }))
}

fn refused(failure: &Failure) -> Stop {
    let status = match failure {
        Failure::UnknownVoice | Failure::TextRefused => StatusCode::UNPROCESSABLE_ENTITY,
        Failure::Busy(_) => StatusCode::TOO_MANY_REQUESTS,
        Failure::OutOfCredit => StatusCode::PAYMENT_REQUIRED,
        Failure::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        Failure::KeyRejected | Failure::Failed(_) => StatusCode::BAD_GATEWAY,
    };
    let mut reply = error(status, failure.code());
    if let Failure::Busy(Some(seconds)) = failure {
        reply
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(*seconds));
    }
    Stop::Reply(reply)
}
