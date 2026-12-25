#[path = "../../../../plugins/sdk/rust/src/speech/places.rs"]
mod places;
mod sound;
mod times;

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::OwnedSemaphorePermit;
use wasmtime::Store;
use wasmtime::component::ResourceAny;
use wordperch_plugins_api::host::PluginSpeaker;
use wordperch_speech_api::{Audio, Failure, MOST_TEXT, Pending, Reading, Request, Speaker, Voice, Word};

use self::times::Times;

use super::{Running, arm, classify, describe};
use crate::bindings::aloud::ReadingAloudHost;
use crate::bindings::aloud::exports::wordperch::plugin::speech;
use crate::bindings::speech_times::SpeechTimesHost;
use crate::imports::{Caller, State};
use crate::manifest::TEXT_READ;

const START: Duration = Duration::from_secs(70);
const PART: Duration = Duration::from_secs(40);
const MOST_VOICES: usize = 500;

struct Held {
    store: Store<State>,
    exports: ReadingAloudHost,
    times: Option<SpeechTimesHost>,
}

#[derive(Clone)]
pub struct Aloud(Arc<Running>);

impl fmt::Debug for Aloud {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Aloud").field(&self.0).finish()
    }
}

struct PluginReading {
    held: Held,
    reading: ResourceAny,
    audio: Audio,
    times: Option<Times>,
    ready: Vec<Word>,
    running: Arc<Running>,
    ended: bool,
    _turn: OwnedSemaphorePermit,
}

impl fmt::Debug for PluginReading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginReading")
            .field("audio", &self.audio)
            .field("plugin", &self.running)
            .finish_non_exhaustive()
    }
}

fn told(failure: speech::SpeechFailure) -> Failure {
    match failure {
        speech::SpeechFailure::KeyRejected => Failure::KeyRejected,
        speech::SpeechFailure::UnknownVoice => Failure::UnknownVoice,
        speech::SpeechFailure::TextRefused => Failure::TextRefused,
        speech::SpeechFailure::Busy(seconds) => Failure::Busy(seconds),
        speech::SpeechFailure::OutOfCredit => Failure::OutOfCredit,
        speech::SpeechFailure::Unavailable => Failure::Unavailable,
        speech::SpeechFailure::Failed(reason) => Failure::Failed(reason.chars().take(200).collect()),
    }
}

const fn format(audio: speech::Audio) -> Audio {
    match audio {
        speech::Audio::Mp3 => Audio::Mp3,
        speech::Audio::Wav => Audio::Wav,
        speech::Audio::Ogg => Audio::Ogg,
        speech::Audio::Aac => Audio::Aac,
        speech::Audio::Flac => Audio::Flac,
    }
}

async fn within<T>(
    limit: Duration,
    call: impl Future<Output = wasmtime::Result<Result<T, speech::SpeechFailure>>>,
) -> Result<T, Failure> {
    match tokio::time::timeout(limit, call).await {
        Ok(Ok(answer)) => answer.map_err(told),
        Ok(Err(error)) => Err(Failure::Failed(describe(&classify(&error)))),
        Err(_) => Err(Failure::Unavailable),
    }
}

impl Running {
    pub fn aloud(self: &Arc<Self>) -> Option<Aloud> {
        (self.aloud.is_some() && !self.closing()).then(|| Aloud(Arc::clone(self)))
    }

    pub(crate) fn speaker(self: &Arc<Self>) -> Option<PluginSpeaker> {
        let (speaker, reads) = (self.aloud()?, self.aloud.as_ref()?);
        Some(PluginSpeaker {
            id: self.env.id.clone(),
            name: self.name.clone(),
            destination: reads.destination.clone(),
            data: reads.data.clone(),
            speaker: Arc::new(speaker),
        })
    }

    async fn hold(&self) -> Result<Held, Failure> {
        if self.closing() || !self.env.granted.contains(TEXT_READ) {
            return Err(Failure::Unavailable);
        }
        let failed = |error: wasmtime::Error| Failure::Failed(describe(&classify(&error)));
        let mut store = super::new_store(&self.engine, &self.env, &Caller::Plugin, self.limits);
        let instance = tokio::time::timeout(super::CALL_TIMEOUT, async {
            let instance = self.pre.instance_pre().instantiate_async(&mut store).await?;
            let plugin = crate::bindings::WordperchPlugin::new(&mut store, &instance)?;
            let started = plugin.wordperch_plugin_plugin().call_start(&mut store).await?;
            Ok(started.map(|_| instance))
        })
        .await
        .map_err(|_| Failure::Unavailable)?
        .map_err(failed)?
        .map_err(Failure::Failed)?;
        let exports = ReadingAloudHost::new(&mut store, &instance).map_err(failed)?;
        let tells = self.aloud.as_ref().is_some_and(|reads| reads.tells_times);
        let times = tells
            .then(|| SpeechTimesHost::new(&mut store, &instance))
            .transpose()
            .map_err(failed)?;
        Ok(Held { store, exports, times })
    }
}

impl Held {
    async fn times(&mut self, text: &str, audio: Audio) -> Result<Option<Times>, Failure> {
        let Some(guest) = &self.times else {
            return Ok(None);
        };
        let told = guest.wordperch_plugin_speech_times().call_told(&mut self.store);
        let told = within(super::CALL_TIMEOUT, async { Ok(Ok(told.await?)) }).await?;
        Ok(told.then(|| Times::new(text, audio)).flatten())
    }

    async fn words(&mut self, times: &mut Times) -> Result<(), Failure> {
        if let Some(guest) = &self.times {
            let words = guest.wordperch_plugin_speech_times().call_words(&mut self.store);
            times.tell(within(super::CALL_TIMEOUT, async { Ok(Ok(words.await?)) }).await?);
        }
        Ok(())
    }
}

impl Speaker for Aloud {
    fn word_times(&self) -> bool {
        self.0.aloud.as_ref().is_some_and(|reads| reads.tells_times)
    }

    fn voices(&self) -> Pending<'_, Vec<Voice>> {
        Box::pin(async move {
            let mut held = self.0.hold().await?;
            arm(&mut held.store, START, self.0.limits.fuel);
            let call = held.exports.wordperch_plugin_speech().call_voices(&mut held.store);
            let voices = within(START, call).await?;
            Ok(voices
                .into_iter()
                .take(MOST_VOICES)
                .filter(|voice| !voice.id.is_empty() && voice.id.len() <= 200)
                .map(|voice| Voice {
                    name: voice.name.chars().take(100).collect(),
                    language: voice.language,
                    id: voice.id,
                })
                .collect())
        })
    }

    fn speak(&self, request: Request) -> Pending<'_, Box<dyn Reading>> {
        Box::pin(async move {
            if request.text.trim().is_empty() || request.text.chars().count() > MOST_TEXT {
                return Err(Failure::TextRefused);
            }
            let turn = Arc::clone(&self.0.readings)
                .try_acquire_owned()
                .map_err(|_| Failure::Busy(None))?;
            let mut held = self.0.hold().await?;
            arm(&mut held.store, START, self.0.limits.fuel);
            let asked = speech::Request {
                text: request.text.clone(),
                voice: request.voice,
                language: request.language,
                speed_percent: request.speed_percent,
            };
            let guest = held.exports.wordperch_plugin_speech();
            let reading = within(START, guest.call_speak(&mut held.store, &asked)).await?;
            arm(&mut held.store, super::CALL_TIMEOUT, self.0.limits.fuel);
            let audio = guest
                .reading()
                .call_audio(&mut held.store, reading)
                .await
                .map_err(|error| Failure::Failed(describe(&classify(&error))))?;
            let audio = format(audio);
            let times = held.times(&request.text, audio).await?;
            let reading: Box<dyn Reading> = Box::new(PluginReading {
                held,
                reading,
                audio,
                times,
                ready: Vec::new(),
                running: Arc::clone(&self.0),
                ended: false,
                _turn: turn,
            });
            Ok(reading)
        })
    }
}

impl Reading for PluginReading {
    fn audio(&self) -> Audio {
        self.audio
    }

    fn word_times(&self) -> bool {
        self.times.is_some()
    }

    fn words(&mut self) -> Vec<Word> {
        std::mem::take(&mut self.ready)
    }

    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>> {
        Box::pin(async move {
            if self.ended {
                return Ok(None);
            }
            let mut stopping = self.running.stopping.subscribe();
            let part = tokio::select! {
                biased;
                _ = stopping.wait_for(|stop| *stop) => Err(Failure::Unavailable),
                part = self.part() => part,
            };
            self.ended = !matches!(part, Ok(Some(_)));
            part
        })
    }
}

impl PluginReading {
    async fn part(&mut self) -> Result<Option<Vec<u8>>, Failure> {
        arm(&mut self.held.store, PART, self.running.limits.fuel);
        let deadline = Instant::now() + PART;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let reading = self.held.exports.wordperch_plugin_speech().reading();
            let part = within(left, reading.call_next(&mut self.held.store, self.reading)).await?;
            self.time(part.as_deref()).await?;
            if part.as_ref().is_none_or(|bytes| !bytes.is_empty()) {
                return Ok(part);
            }
        }
    }

    async fn time(&mut self, part: Option<&[u8]>) -> Result<(), Failure> {
        let Some(times) = &mut self.times else {
            return Ok(());
        };
        self.held.words(times).await?;
        if let Some(part) = part {
            times.hear(part);
            self.ready.extend(times.ready());
            return Ok(());
        }
        self.ready.extend(times.end());
        if times.left_out() > 0 {
            tracing::warn!(
                plugin = self.running.env.id,
                left_out = times.left_out(),
                "a reading named words or times that can't be right"
            );
        }
        Ok(())
    }
}
