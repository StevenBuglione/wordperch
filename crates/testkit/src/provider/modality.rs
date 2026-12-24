use std::fmt::Debug;
use std::sync::Arc;

use wordperch_core::utf16;
use wordperch_intelligence_api::providers::task::Citation;

use super::{Accounts, BoxFuture, Declaration, Failure, Modality, ModelInfo, Problem, SecretWatch, Usage};

mod cases;
mod image;
mod speech;
mod transcription;

pub use cases::{
    a_signed_out_reader_sends_nothing, cancelling_stops_the_request_and_leaves_the_provider_usable,
    failures_carry_no_text, the_declaration_is_one_task_with_exactly_its_modalities, the_readers_spend_bound_holds,
    usage_names_only_declared_hosts, what_the_provider_does_not_support_is_refused_before_anything_is_sent,
};
pub use image::{
    ImageDescriptions, ImageSubject, a_chosen_figure_is_described_from_its_approved_context,
    only_the_readers_own_choice_of_image_sends_it,
};
pub use speech::{
    AUDIO, MAX_SEGMENT, Speech, SpeechSubject, a_segment_comes_back_as_audio_with_its_words_placed,
    every_voice_is_named_with_its_languages,
};
pub use transcription::{
    Transcription, TranscriptionSubject, only_the_readers_own_choice_of_voice_sends_audio,
    the_readers_recording_comes_back_as_text,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Receipt {
    pub usage: Usage,
    pub destinations: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReaderChoice {
    pub modality: Modality,
    pub surface: String,
}

impl ReaderChoice {
    pub fn new(modality: Modality, surface: &str) -> Result<Self, Invalid> {
        if modality == Modality::Text || utf16::is_blank(surface) {
            return Err(Invalid("a reader's choice is of voice or an image, on a named surface"));
        }
        Ok(Self {
            modality,
            surface: surface.to_owned(),
        })
    }
}

fn bound(max_cost: Option<i64>) -> Result<(), Invalid> {
    match max_cost {
        Some(cost) if cost <= 0 => Err(Invalid("a spend bound is positive")),
        _ => Ok(()),
    }
}

pub trait ModalityProvider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn accounts(&self) -> Option<&dyn Accounts> {
        None
    }
    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        let _ = reader;
        let declared = self
            .declaration()
            .models
            .as_ref()
            .map_or_else(Vec::new, |m| m.models.clone());
        Box::pin(async move { Ok(declared) })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub label: String,
    pub languages: Vec<String>,
}

pub trait SpeechProvider: ModalityProvider {
    fn voices(&self) -> &[Voice];
    fn speak(&self, request: SpeechRequest) -> BoxFuture<'_, Result<SpeechResult, Failure>>;
}

#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpeechRequest {
    pub reader: String,
    pub segment: String,
    pub text: String,
    pub voice: String,
    pub language: String,
    pub rate: f64,
    pub max_cost: Option<i64>,
}

impl Debug for SpeechRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SpeechRequest({})", self.segment)
    }
}

impl SpeechRequest {
    pub fn new(reader: &str, segment: &str, text: &str, voice: &str, max_cost: Option<i64>) -> Result<Self, Invalid> {
        if text.is_empty() {
            return Err(Invalid("a segment has text"));
        }
        bound(max_cost)?;
        Ok(Self {
            reader: reader.to_owned(),
            segment: segment.to_owned(),
            text: text.to_owned(),
            voice: voice.to_owned(),
            language: "en".to_owned(),
            rate: 1.0,
            max_cost,
        })
    }

    pub fn at_rate(mut self, rate: f64) -> Result<Self, Invalid> {
        if !(0.5..=3.0).contains(&rate) {
            return Err(Invalid("a rate is from 0.5 to 3"));
        }
        self.rate = rate;
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordTiming {
    pub start: usize,
    pub end: usize,
    pub at_millis: i64,
    pub duration_millis: i64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SpeechResult {
    pub audio: Vec<u8>,
    pub media_type: String,
    pub timings: Option<Vec<WordTiming>>,
    pub receipt: Receipt,
}

impl Debug for SpeechResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SpeechResult({}, {} bytes)", self.media_type, self.audio.len())
    }
}

pub trait TranscriptionProvider: ModalityProvider {
    fn media_types(&self) -> &[String];
    fn transcribe(&self, request: TranscriptionRequest) -> BoxFuture<'_, Result<TranscriptionResult, Failure>>;
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranscriptionRequest {
    pub reader: String,
    pub audio: Vec<u8>,
    pub media_type: String,
    pub choice: ReaderChoice,
    pub language: String,
    pub max_cost: Option<i64>,
}

impl Debug for TranscriptionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TranscriptionRequest({})", self.media_type)
    }
}

impl TranscriptionRequest {
    pub fn new(
        reader: &str,
        audio: Vec<u8>,
        media_type: &str,
        choice: ReaderChoice,
        max_cost: Option<i64>,
    ) -> Result<Self, Invalid> {
        if audio.is_empty() || choice.modality != Modality::Voice {
            return Err(Invalid("only the reader's own voice sends audio"));
        }
        bound(max_cost)?;
        Ok(Self {
            reader: reader.to_owned(),
            audio,
            media_type: media_type.to_owned(),
            choice,
            language: "en".to_owned(),
            max_cost,
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TranscriptionResult {
    pub text: String,
    pub receipt: Receipt,
}

impl Debug for TranscriptionResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TranscriptionResult")
    }
}

pub trait ImageDescriptionProvider: ModalityProvider {
    fn media_types(&self) -> &[String];
    fn max_image_bytes(&self) -> usize;
    fn describe(&self, request: ImageRequest) -> BoxFuture<'_, Result<ImageDescription, Failure>>;
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageRequest {
    pub reader: String,
    pub image: Vec<u8>,
    pub media_type: String,
    pub context: Vec<String>,
    pub choice: ReaderChoice,
    pub language: String,
    pub max_cost: Option<i64>,
}

impl Debug for ImageRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageRequest({})", self.media_type)
    }
}

impl ImageRequest {
    pub fn new(
        reader: &str,
        image: Vec<u8>,
        media_type: &str,
        context: Vec<String>,
        choice: ReaderChoice,
        max_cost: Option<i64>,
    ) -> Result<Self, Invalid> {
        if image.is_empty() || choice.modality != Modality::Image {
            return Err(Invalid("only the reader's own choice of image sends it"));
        }
        bound(max_cost)?;
        Ok(Self {
            reader: reader.to_owned(),
            image,
            media_type: media_type.to_owned(),
            context,
            choice,
            language: "en".to_owned(),
            max_cost,
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ImageDescription {
    pub description: String,
    pub citations: Vec<Citation>,
    pub receipt: Receipt,
}

impl Debug for ImageDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImageDescription")
    }
}

pub trait Subject: Send + Sync {
    fn sent(&self) -> usize;
    fn stall_next(&self);
    fn connect(&self, _reader: &str) {}
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
    fn configured_hosts(&self) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Debug, Clone)]
pub struct Supported {
    pub receipt: Receipt,
    pub said: Vec<String>,
}

pub type Unsupported<'a> = (&'static str, BoxFuture<'a, Result<(), Failure>>);

pub trait Kind: Send + Sync + 'static {
    type Subject: ?Sized + Subject;
    const TASK: &'static str;
    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider;
    fn supported<'a>(
        subject: &'a Self::Subject,
        reader: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>>;
    fn unsupported<'a>(subject: &'a Self::Subject, reader: &'a str) -> Vec<Unsupported<'a>>;
    fn private_text(subject: &Self::Subject) -> Vec<String>;
}

pub type Open<K> = Box<dyn Fn() -> BoxFuture<'static, Arc<<K as Kind>::Subject>> + Send + Sync>;

pub struct Kit<K: Kind> {
    open: Open<K>,
    opened: Vec<Arc<K::Subject>>,
    watch: SecretWatch,
}

impl<K: Kind> Debug for Kit<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kit({}, {} opened)", K::TASK, self.opened.len())
    }
}

impl<K: Kind> Kit<K> {
    pub fn new(open: impl Fn() -> BoxFuture<'static, Arc<K::Subject>> + Send + Sync + 'static) -> Self {
        Self {
            open: Box::new(open),
            opened: Vec::new(),
            watch: SecretWatch::new(),
        }
    }

    pub async fn open(&mut self) -> Arc<K::Subject> {
        let subject = (self.open)().await;
        self.opened.push(Arc::clone(&subject));
        subject
    }

    pub const fn watch(&self) -> &SecretWatch {
        &self.watch
    }

    pub fn finish(self) {
        let secrets: Vec<String> = self.opened.iter().flat_map(|s| s.secrets()).collect();
        self.watch.check(&secrets);
    }

    async fn supported(&self, subject: &K::Subject, max_cost: Option<i64>) -> Result<Receipt, Failure> {
        let ran = K::supported(subject, A, max_cost).await;
        match ran {
            Ok(supported) => {
                self.watch.saw(&supported.receipt);
                supported.said.iter().for_each(|s| self.watch.saw_text(s));
                Ok(supported.receipt)
            }
            Err(failure) => {
                self.watch.saw(&failure);
                Err(failure)
            }
        }
    }
}

pub(crate) const A: &str = "reader-a";

pub(crate) async fn failure<T: Debug>(
    watch: &SecretWatch,
    call: impl Future<Output = Result<T, Failure>>,
) -> anyhow::Result<Failure> {
    match call.await {
        Err(failure) => {
            watch.saw(&failure);
            Ok(failure)
        }
        Ok(value) => anyhow::bail!("expected a failure, got {value:?}"),
    }
}

pub(crate) fn refused(invalid: Invalid) -> Failure {
    Failure::with(Problem::Failed, invalid.0)
}

pub(crate) fn failure_text(failure: &Failure) -> String {
    format!("{failure} {}", failure.detail.as_deref().unwrap_or_default())
}

fn sorted(list: &[Modality]) -> Vec<Modality> {
    let mut list = list.to_vec();
    list.sort();
    list.dedup();
    list
}

#[macro_export]
macro_rules! modality_cases {
    ($kind:ty, $open:path; $($module:ident :: $case:ident),* $(,)?) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $case() {
                let mut kit = $crate::provider::modality::Kit::<$kind>::new(|| {
                    let opened: $crate::provider::BoxFuture<
                        'static,
                        ::std::sync::Arc<<$kind as $crate::provider::modality::Kind>::Subject>,
                    > = ::std::boxed::Box::pin($open());
                    opened
                });
                $crate::provider::$module::$case(&mut kit).await.unwrap();
                kit.finish();
            }
        )*
    };
}

#[macro_export]
macro_rules! modality_contract {
    ($kind:ty, $open:path; $($module:ident :: $case:ident),* $(,)?) => {
        $crate::modality_cases!($kind, $open;
            modality::the_declaration_is_one_task_with_exactly_its_modalities,
            modality::what_the_provider_does_not_support_is_refused_before_anything_is_sent,
            modality::a_signed_out_reader_sends_nothing,
            modality::usage_names_only_declared_hosts,
            modality::the_readers_spend_bound_holds,
            modality::cancelling_stops_the_request_and_leaves_the_provider_usable,
            modality::failures_carry_no_text,
            $($module::$case,)*
        );
    };
}

#[macro_export]
macro_rules! speech_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::Speech, $open;
            modality::every_voice_is_named_with_its_languages,
            modality::a_segment_comes_back_as_audio_with_its_words_placed,
        );
    };
}

#[macro_export]
macro_rules! transcription_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::Transcription, $open;
            modality::the_readers_recording_comes_back_as_text,
            modality::only_the_readers_own_choice_of_voice_sends_audio,
        );
    };
}

#[macro_export]
macro_rules! image_description_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::ImageDescriptions, $open;
            modality::a_chosen_figure_is_described_from_its_approved_context,
            modality::only_the_readers_own_choice_of_image_sends_it,
        );
    };
}

pub const CASES: usize = 13;
