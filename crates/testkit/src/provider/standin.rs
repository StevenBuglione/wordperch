use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use wordperch_core::utf16;
use wordperch_intelligence_api::providers::task::Citation;

use super::declaration::{IMAGE_DESCRIPTION, SPEECH, TRANSCRIPTION};
use super::modality::{
    ImageDescription, ImageDescriptionProvider, ImageRequest, MAX_SEGMENT, ModalityProvider, Receipt, SpeechProvider,
    SpeechRequest, SpeechResult, TranscriptionProvider, TranscriptionRequest, TranscriptionResult, Voice, WordTiming,
};
use super::{
    AccountModel, ActionCapability, BoxFuture, Branding, Declaration, Destination, Disclosure, Execution, Failure,
    Modality, ModelDiscovery, ModelInfo, ModelSource, Problem, TaskCapability, Usage,
};

pub const MODEL: &str = "stand-in-1";

#[derive(Debug, Default)]
pub struct StandIn {
    stall: AtomicBool,
    count: AtomicUsize,
}

impl StandIn {
    pub fn sent(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    pub fn stall_next(&self) {
        self.stall.store(true, Ordering::SeqCst);
    }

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

const WAV_HEADER: &[u8] = b"RIFF\0\0\0\0WAVE";

fn words(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    let mut at = 0;
    for c in text.chars() {
        match (utf16::is_whitespace(c), start) {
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
            let length = utf16::utf16_len(&request.text);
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

pub const WORDS: &str = "Why did Mara leave the key with Jory?";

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
