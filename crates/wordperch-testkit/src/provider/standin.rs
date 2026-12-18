//! Stand-in modality and voice providers (Kotlin `ModalityStandIns.kt` and `VoiceStandIns.kt`): the starting point
//! for a real one, and what the modality and voice kits check themselves with. Each counts what reached its "engine",
//! stalls when asked, and costs one millionth of a dollar per unit, refused before sending above the reader's bound.

#![allow(clippy::expect_used, reason = "a poisoned lock is a failed test")]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use wordperch_domain::kotlin;
use wordperch_intelligence::providers::task::Citation;

use super::declaration::{CONVERSATION, IMAGE_DESCRIPTION, SPEECH, TRANSCRIPTION};
use super::modality::{
    ImageDescription, ImageDescriptionProvider, ImageRequest, MAX_SEGMENT, ModalityProvider, Receipt, SpeechProvider,
    SpeechRequest, SpeechResult, TranscriptionProvider, TranscriptionRequest, TranscriptionResult, Voice, WordTiming,
};
use super::voice::{
    Events, ProposedAction, RealtimeVoiceProvider, SAMPLE_RATE, VoiceEvent, VoiceRequest, VoiceSession,
};
use super::{
    AccountModel, ActionCapability, BoxFuture, Branding, Declaration, Destination, Disclosure, Execution, Failure,
    Modality, ModelDiscovery, ModelInfo, ModelSource, Problem, TaskCapability, Usage,
};

/// The one model every stand-in declares.
pub const MODEL: &str = "stand-in-1";

/// What every stand-in shares (Kotlin `StandInModality`).
#[derive(Debug, Default)]
pub struct StandIn {
    stall: AtomicBool,
    count: AtomicUsize,
}

impl StandIn {
    /// Requests that reached the stand-in's engine.
    pub fn sent(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    pub fn stall_next(&self) {
        self.stall.store(true, Ordering::SeqCst);
    }

    /// Checks the price against `max_cost` before anything is sent, then "sends": counts, and stalls when asked.
    async fn send(&self, units: usize, max_cost: Option<i64>) -> Result<Receipt, Failure> {
        let units = i64::try_from(units).unwrap_or(i64::MAX);
        if max_cost.is_some_and(|bound| units > bound) {
            return Err(Failure::with(
                Problem::Quota,
                "the request costs more than the reader's bound",
            ));
        }
        let sent = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        if self.stall.swap(false, Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let usage = Usage {
            model: Some(MODEL.to_owned()),
            input_units: Some(units),
            cost: Some(units),
            currency: Some("USD".to_owned()),
            reference: Some(format!("standin-{sent}")),
            ..Usage::default()
        };
        Ok(Receipt {
            usage,
            destinations: Vec::new(),
        })
    }
}

/// A local stand-in's declaration of one modality task, and the actions it may propose on it.
pub fn declaration(id: &str, label: &str, task: &str, actions: &[&str]) -> Declaration {
    Declaration {
        id: id.to_owned(),
        label: label.to_owned(),
        execution: Execution::InProcess,
        destination: Destination::Local,
        recipient: "local".to_owned(),
        payer: "local".to_owned(),
        account: AccountModel::None,
        tasks: vec![TaskCapability::modality(task)],
        disclosure: Disclosure {
            cost: "Free. A stand-in for tests.".to_owned(),
            data_handling: "Keeps nothing. A stand-in for tests.".to_owned(),
            licensing: "Part of WordPerch's tests.".to_owned(),
            sign_in: None,
        },
        recipe: None,
        device_sign_in: None,
        hosts: Vec::new(),
        branding: Some(Branding {
            monogram: "S".to_owned(),
            site: None,
            via: None,
        }),
        models: Some(ModelDiscovery {
            source: ModelSource::Declared,
            models: vec![ModelInfo::new(MODEL, "Stand-in")],
        }),
        actions: actions
            .iter()
            .map(|action| ActionCapability {
                action: (*action).to_owned(),
                task: task.to_owned(),
            })
            .collect(),
    }
}

fn unsupported(what: &str) -> Failure {
    Failure::with(Problem::Unsupported, what)
}

/// A stand-in speech provider for Listen (#104): one voice, silent WAV audio, and one timing per word, 300 ms apart.
#[derive(Debug)]
pub struct StandInSpeech {
    pub stand_in: StandIn,
    declaration: Declaration,
    voices: Vec<Voice>,
}

impl Default for StandInSpeech {
    fn default() -> Self {
        Self {
            stand_in: StandIn::default(),
            declaration: declaration("standin-speech", "Stand-in voice", SPEECH, &[]),
            voices: vec![Voice {
                id: "standin-calm".to_owned(),
                label: "Calm stand-in".to_owned(),
                languages: vec!["en".to_owned()],
            }],
        }
    }
}

/// The start of a WAV file. The rest is silence: the stand-in makes no real sound.
const WAV_HEADER: &[u8] = b"RIFF\0\0\0\0WAVE";

/// Each run of non-whitespace in `text`, as a UTF-16 range (Kotlin `Regex("\\S+")`).
fn words(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    let mut at = 0;
    for c in text.chars() {
        match (kotlin::is_whitespace(c), start) {
            (true, Some(from)) => {
                found.push((from, at));
                start = None;
            }
            (false, None) => start = Some(at),
            _ => {}
        }
        at += c.len_utf16();
    }
    found.extend(start.map(|from| (from, at)));
    found
}

impl ModalityProvider for StandInSpeech {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
}

impl SpeechProvider for StandInSpeech {
    fn voices(&self) -> &[Voice] {
        &self.voices
    }

    fn speak(&self, request: SpeechRequest) -> BoxFuture<'_, Result<SpeechResult, Failure>> {
        Box::pin(async move {
            let voice = self
                .voices
                .iter()
                .find(|v| v.id == request.voice)
                .ok_or_else(|| unsupported("unknown voice"))?;
            if !voice.languages.contains(&request.language) {
                return Err(unsupported("language"));
            }
            let length = kotlin::utf16_len(&request.text);
            if length > MAX_SEGMENT {
                return Err(unsupported("segment too long"));
            }
            let receipt = self.stand_in.send(length, request.max_cost).await?;
            let words = words(&request.text);
            let timings = (0_i64..).zip(&words).map(|(index, &(start, end))| WordTiming {
                start,
                end,
                at_millis: index * 300,
                duration_millis: 250,
            });
            let mut audio = WAV_HEADER.to_vec();
            audio.resize(WAV_HEADER.len() + words.len() * 300, 0);
            Ok(SpeechResult {
                audio,
                media_type: "audio/wav".to_owned(),
                timings: Some(timings.collect()),
                receipt,
            })
        })
    }
}

/// Synthetic words, written for these tests.
pub const WORDS: &str = "Why did Mara leave the key with Jory?";

/// A stand-in transcription provider for dictation: it "hears" its words in any recording of a type it takes.
#[derive(Debug)]
pub struct StandInTranscription {
    pub stand_in: StandIn,
    declaration: Declaration,
    media_types: Vec<String>,
    words: String,
}

impl Default for StandInTranscription {
    fn default() -> Self {
        Self::new(WORDS)
    }
}

impl StandInTranscription {
    pub fn new(words: &str) -> Self {
        Self {
            stand_in: StandIn::default(),
            declaration: declaration("standin-transcription", "Stand-in dictation", TRANSCRIPTION, &[]),
            media_types: vec!["audio/ogg".to_owned(), "audio/wav".to_owned()],
            words: words.to_owned(),
        }
    }
}

impl ModalityProvider for StandInTranscription {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
}

impl TranscriptionProvider for StandInTranscription {
    fn media_types(&self) -> &[String] {
        &self.media_types
    }

    fn transcribe(&self, request: TranscriptionRequest) -> BoxFuture<'_, Result<TranscriptionResult, Failure>> {
        Box::pin(async move {
            if !self.media_types.contains(&request.media_type) {
                return Err(unsupported("audio type"));
            }
            assert_eq!(request.choice.modality, Modality::Voice);
            let receipt = self.stand_in.send(request.audio.len(), request.max_cost).await?;
            Ok(TranscriptionResult {
                text: self.words.clone(),
                receipt,
            })
        })
    }
}

/// A stand-in image description provider for figures (#72): it describes any figure it takes from its first context
/// entry, and cites that entry.
#[derive(Debug)]
pub struct StandInImageDescription {
    pub stand_in: StandIn,
    declaration: Declaration,
    media_types: Vec<String>,
}

impl Default for StandInImageDescription {
    fn default() -> Self {
        Self {
            stand_in: StandIn::default(),
            declaration: declaration("standin-figures", "Stand-in figures", IMAGE_DESCRIPTION, &[]),
            media_types: vec!["image/png".to_owned(), "image/jpeg".to_owned()],
        }
    }
}

impl ModalityProvider for StandInImageDescription {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
}

impl ImageDescriptionProvider for StandInImageDescription {
    fn media_types(&self) -> &[String] {
        &self.media_types
    }

    fn max_image_bytes(&self) -> usize {
        1_000_000
    }

    fn describe(&self, request: ImageRequest) -> BoxFuture<'_, Result<ImageDescription, Failure>> {
        Box::pin(async move {
            if !self.media_types.contains(&request.media_type) || request.image.len() > self.max_image_bytes() {
                return Err(unsupported("image type or size"));
            }
            assert_eq!(request.choice.modality, Modality::Image);
            let receipt = self
                .stand_in
                .send(request.image.len() / 1000 + 1, request.max_cost)
                .await?;
            let first = request.context.first();
            let description = first.map_or_else(
                || "A figure with no caption.".to_owned(),
                |entry| format!("A figure: {}.", entry.trim_end_matches('.')),
            );
            let citations = first.map(|_| Citation {
                passage: 0,
                label: "Alt text".to_owned(),
            });
            Ok(ImageDescription {
                description,
                citations: citations.into_iter().collect(),
                receipt,
            })
        })
    }
}

/// A tenth of a second of silence: what a voice detector hears as the reader pausing.
pub const PAUSE: usize = SAMPLE_RATE / 10;

/// The synthetic speech the voice stand-ins hear (Kotlin `SyntheticSpeech`, #202): one 16-bit sample per UTF-16 unit,
/// then [`PAUSE`] silent samples when the reader finishes. It makes no sound and carries only the test's words.
pub fn speech(words: &str, finished: bool) -> Vec<u8> {
    let pause = if finished { PAUSE } else { 0 };
    let samples = words.encode_utf16().map(|unit| unit.clamp(1, 0x7fff));
    let samples = samples.chain(std::iter::repeat_n(0, pause));
    samples.flat_map(u16::to_le_bytes).collect()
}

/// A minute: the ceiling a session is priced at, charged when it opens.
pub const MINUTE: usize = 60;

/// Whether `line` asks for `action`: it names it and doesn't refuse it.
pub fn asks(line: &str, action: &str) -> bool {
    let said = line.to_lowercase();
    said.contains(action) && !["don't", "do not", "never", "not "].iter().any(|no| said.contains(no))
}

/// A stand-in live voice for the conversation (#170, #202). It hears [`speech`], reports each word as a piece of the
/// reader's turn and the whole line when they pause, then answers from the passage's first sentence, in pieces and
/// whole, with silent audio. Declared with actions, it proposes one when a finished turn asks for it and core offered
/// it: "bookmark" without "don't", "do not" or "never".
#[derive(Debug)]
pub struct StandInRealtimeVoice {
    pub stand_in: StandIn,
    declaration: Declaration,
    live: Arc<AtomicUsize>,
}

impl Default for StandInRealtimeVoice {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl StandInRealtimeVoice {
    /// With `actions` it is the stand-in that proposes them (Kotlin `StandInVoiceActions` with the bookmark).
    pub fn new(actions: &[&str]) -> Self {
        let (id, label) = if actions.is_empty() {
            ("standin-voice", "Stand-in voice chat")
        } else {
            ("standin-voice-actions", "Stand-in voice with actions")
        };
        Self {
            stand_in: StandIn::default(),
            declaration: declaration(id, label, CONVERSATION, actions),
            live: Arc::default(),
        }
    }

    /// Conversations open now at the stand-in.
    pub fn open_now(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }
}

impl ModalityProvider for StandInRealtimeVoice {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
}

impl RealtimeVoiceProvider for StandInRealtimeVoice {
    fn open(&self, request: VoiceRequest, events: Events) -> BoxFuture<'_, Result<Box<dyn VoiceSession>, Failure>> {
        Box::pin(async move {
            if request.language != "en" {
                return Err(unsupported("language"));
            }
            if request.model.as_deref().is_some_and(|m| m != MODEL) {
                return Err(unsupported("another model"));
            }
            let declared: Vec<&str> = self.declaration.actions.iter().map(|a| a.action.as_str()).collect();
            if request.actions.iter().any(|a| !declared.contains(&a.as_str())) {
                return Err(unsupported("an action it doesn't declare"));
            }
            let receipt = self.stand_in.send(MINUTE, request.max_cost).await?;
            self.live.fetch_add(1, Ordering::SeqCst);
            let session = Session {
                request,
                receipt,
                events,
                live: Arc::clone(&self.live),
                state: Mutex::default(),
            };
            Ok(Box::new(session) as Box<dyn VoiceSession>)
        })
    }
}

#[derive(Debug, Default)]
struct State {
    words: String,
    quiet: usize,
    turns: usize,
    ended: bool,
}

/// One conversation with the stand-in.
struct Session {
    request: VoiceRequest,
    receipt: Receipt,
    events: Events,
    live: Arc<AtomicUsize>,
    state: Mutex<State>,
}

impl Session {
    fn turn(state: &State) -> String {
        format!("turn-{}", state.turns + 1)
    }

    /// The reader finished a turn: the whole line, any action it asks for, and the answer in pieces and whole.
    fn finish(&self, state: &mut State) {
        let line = kotlin::trim(&state.words).to_owned();
        let turn = Self::turn(state);
        state.turns += 1;
        state.words.clear();
        state.quiet = 0;
        (self.events)(VoiceEvent::Heard {
            text: line.clone(),
            finished: true,
            turn: turn.clone(),
        });
        let asked = self.request.actions.iter().find(|action| asks(&line, action));
        if let Some(action) = asked {
            (self.events)(VoiceEvent::Proposed(ProposedAction {
                action: action.clone(),
                turn,
            }));
        }
        let answer = if asked.is_some() {
            "Done.".to_owned()
        } else {
            let first = self.request.passage.split('.').next().unwrap_or_default();
            format!("In the passage: {}.", kotlin::trim(first))
        };
        let pieces: Vec<&str> = answer.split(' ').collect();
        for end in 1..pieces.len() {
            (self.events)(VoiceEvent::Answer {
                text: pieces[..end].join(" "),
                finished: false,
            });
        }
        (self.events)(VoiceEvent::Audio(vec![0; 960]));
        (self.events)(VoiceEvent::Answer {
            text: answer,
            finished: true,
        });
    }

    fn hear(&self, pcm: &[u8]) {
        let mut state = self.state.lock().expect("session");
        if state.ended {
            return;
        }
        for pair in pcm.as_chunks::<2>().0 {
            let sample = u16::from_le_bytes(*pair);
            if sample == 0 {
                state.quiet += 1;
                if state.quiet >= PAUSE && !state.words.is_empty() {
                    self.finish(&mut state);
                }
                continue;
            }
            state.quiet = 0;
            let heard = char::decode_utf16([sample])
                .next()
                .and_then(Result::ok)
                .unwrap_or('\u{fffd}');
            state.words.push(heard);
            if heard == ' ' {
                let event = VoiceEvent::Heard {
                    text: state.words.clone(),
                    finished: false,
                    turn: Self::turn(&state),
                };
                (self.events)(event);
            }
        }
    }
}

impl VoiceSession for Session {
    fn audio<'a>(&'a self, pcm: &'a [u8]) -> BoxFuture<'a, ()> {
        self.hear(pcm);
        Box::pin(async {})
    }

    fn text<'a>(&'a self, words: &'a str) -> BoxFuture<'a, ()> {
        let mut state = self.state.lock().expect("session");
        if !state.ended && !kotlin::is_blank(words) {
            words.clone_into(&mut state.words);
            self.finish(&mut state);
        }
        Box::pin(async {})
    }

    fn end(&self) -> BoxFuture<'_, Receipt> {
        let mut state = self.state.lock().expect("session");
        if !state.ended {
            state.ended = true;
            self.live.fetch_sub(1, Ordering::SeqCst);
            (self.events)(VoiceEvent::Ended(None));
        }
        let receipt = self.receipt.clone();
        Box::pin(async move { receipt })
    }
}
