use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use tokio::sync::{OwnedMutexGuard, oneshot};
use wordperch_contract::types::VoiceSampleRequest;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::voice::session::{Sample, SessionCalls as _, Unheard};
use wordperch_store::Error;

use super::agents::{self, Picked};
use super::{owner, refusal};
use crate::api::Api;
use crate::api::account::{Call, Stop, trusted, untrusted};
use crate::api::support::{error, private};
use crate::{Ports, Services};

const MOST_KEPT: usize = 24 * 1024 * 1024;
const LONGEST_TAG: usize = 35;
const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    agent: String,
    destination: String,
    voice: Option<String>,
    language: String,
}

type Turns = Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>;

#[derive(Debug, Default)]
pub(super) struct Samples {
    kept: Mutex<VecDeque<(Key, Bytes)>>,
    turns: Turns,
}

impl Samples {
    fn find(&self, key: &Key) -> Option<Bytes> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.iter()
            .find(|(known, _)| known == key)
            .map(|(_, sound)| sound.clone())
    }

    fn keep(&self, key: Key, sound: Bytes) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(known, _)| *known != key);
        kept.push_back((key, sound));
        while kept.iter().map(|(_, sound)| sound.len()).sum::<usize>() > MOST_KEPT {
            kept.pop_front();
        }
    }

    async fn turn(&self, reader: &str, patience: Duration) -> Option<OwnedMutexGuard<()>> {
        let turn = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            turns.retain(|_, turn| Arc::strong_count(turn) > 1);
            Arc::clone(turns.entry(reader.to_owned()).or_default())
        };
        tokio::time::timeout(patience, turn.lock_owned()).await.ok()
    }
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_voice_request"))
}

fn tag(text: &str) -> bool {
    text.len() <= LONGEST_TAG && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn key(picked: &Picked, asked: VoiceSampleRequest) -> Result<Key, Stop> {
    let agent = &picked.found.agent;
    let voices = &agent.abilities().voices;
    let known = |id: &String| voices.iter().any(|voice| voice.id == *id);
    let language = asked.language.unwrap_or_default();
    if asked.voice.as_ref().is_some_and(|id| !known(id)) || !tag(&language) || !agent.abilities().typed {
        return Err(invalid());
    }
    Ok(Key {
        agent: agent.about().id.clone(),
        destination: agent.about().destination.clone(),
        voice: agent.abilities().voice(asked.voice.as_deref()),
        language,
    })
}

fn withheld(picked: &Picked, off: bool) -> Option<Stop> {
    let (code, status) = if off {
        ("voice_off", StatusCode::CONFLICT)
    } else {
        let status = if picked.found.allowed {
            StatusCode::CONFLICT
        } else {
            StatusCode::FORBIDDEN
        };
        (refusal(&picked.found, false)?.0, status)
    };
    Some(Stop::Reply(error(status, code)))
}

pub(super) async fn sample<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = agents::reader(api, &call.parts).await?;
    let asked: VoiceSampleRequest = call.json(2048, "invalid_voice_request").await?;
    let listed = agents::listed(api, &reader).await?;
    let missing = || Stop::Fail(Error::Failure("voice_agent_not_found"));
    let picked = listed.pick(Some(&id)).ok_or_else(missing)?;
    if let Some(refused) = withheld(&picked, listed.off()) {
        return Err(refused);
    }
    let key = key(&picked, asked)?;
    if let Some(sound) = api.voice.samples.find(&key) {
        return Ok(heard(sound));
    }
    let busy = || Stop::Fail(Error::Failure("voice_sample_busy"));
    let turn = api.voice.samples.turn(&reader, PATIENCE).await.ok_or_else(busy)?;
    if let Some(sound) = api.voice.samples.find(&key) {
        return Ok(heard(sound));
    }
    let sample = Sample {
        tasks: Arc::clone(api.threads()?.tasks()),
        agent: picked.found.agent,
        reader,
        voice: key.voice.clone(),
        language: key.language.clone(),
    };
    let held = Arc::clone(api);
    let (told, made) = oneshot::channel();
    tokio::spawn(async move {
        let tell = |made: Result<Vec<u8>, Unheard>| {
            let made = made.map(Bytes::from);
            if let Ok(sound) = &made {
                held.voice.samples.keep(key, sound.clone());
            }
            drop(told.send(made));
        };
        S::AiVoiceSession::sample::<Ports<S>>(sample, tell).await;
        drop(turn);
    });
    let failed = |_| Stop::Reply(error(StatusCode::BAD_GATEWAY, "voice_failed"));
    made.await.map_err(failed)?.map(heard).map_err(|unheard| match unheard {
        Unheard::Limit(code) => Stop::Fail(Error::Failure(code)),
        Unheard::Failed(failure) => owner::refused(&failure),
    })
}

fn heard(sound: Bytes) -> Response {
    let mut reply = Body::from(sound).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/pcm"));
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    fn key(voice: &str) -> Key {
        Key {
            agent: "server".into(),
            destination: "voice.home".into(),
            voice: Some(voice.into()),
            language: "en".into(),
        }
    }

    #[test]
    fn kept_samples_stay_within_their_room() {
        let samples = Samples::default();
        let large = Bytes::from(vec![0; MOST_KEPT / 2]);
        for voice in ["alto", "bass", "tenor"] {
            samples.keep(key(voice), large.clone());
        }
        assert_eq!(samples.find(&key("alto")), None);
        assert_eq!(samples.find(&key("bass")), Some(large.clone()));
        assert_eq!(samples.find(&key("tenor")), Some(large));
        let moved = Key {
            destination: "elsewhere.home".into(),
            ..key("bass")
        };
        assert_eq!(samples.find(&moved), None);
    }

    #[tokio::test]
    async fn a_reader_asks_for_one_new_sample_at_a_time() {
        let samples = Samples::default();
        let turn = samples.turn("ann", SOON).await;
        assert!(turn.is_some() && samples.turn("ben", SOON).await.is_some());
        assert!(samples.turn("ann", SOON).await.is_none());
        drop(turn);
        assert!(samples.turn("ann", SOON).await.is_some());
    }
}
