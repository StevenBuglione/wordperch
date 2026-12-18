//! What every modality provider passes (#71), ported from Kotlin `ModalityContracts.kt` (13 checks): the seven any
//! modality passes, whatever it takes in, and two more each for speech ([`Speech`]), transcription ([`Transcription`])
//! and image description ([`ImageDescriptions`]). Live voice adds its own in [`super::voice`].
//!
//! The provider interfaces are Kotlin's `Modalities.kt` (`SpeechProvider`, `TranscriptionProvider`,
//! `ImageDescriptionProvider`), since the server has no such interface of its own: no server provider, Kotlin or Rust,
//! speaks, transcribes or describes figures, so the kits run on their stand-ins ([`super::standin`]). Requests check what
//! Kotlin's `init` blocks require when they are made, and refuse with [`Invalid`]. A result's [`Receipt`] is Kotlin's
//! `Usage`: the server's own `Usage` plus the hosts the request reached.

#![allow(clippy::expect_used, reason = "the checks fail a test by panicking")]

use std::fmt::Debug;
use std::sync::Arc;
use std::time::Duration;

use wordperch_domain::kotlin;
use wordperch_intelligence::providers::task::Citation;

use super::declaration::{IMAGE_DESCRIPTION, SPEECH, TRANSCRIPTION, modality_io};
use super::{Accounts, BoxFuture, Declaration, Failure, Modality, ModelInfo, Problem, SecretWatch, Usage};

/// What a request costs and where it went (Kotlin `Usage` with its `destinations`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Receipt {
    pub usage: Usage,
    pub destinations: Vec<String>,
}

/// A request Kotlin's `init` would refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

/// The reader's own choice of a modality on a surface, such as their voice for dictation (Kotlin `ReaderChoice`). Only
/// such a choice sends audio or an image; text needs none.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReaderChoice {
    pub modality: Modality,
    pub surface: String,
}

impl ReaderChoice {
    /// # Errors
    /// For text, or a blank surface.
    pub fn new(modality: Modality, surface: &str) -> Result<Self, Invalid> {
        if modality == Modality::Text || kotlin::is_blank(surface) {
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

/// What every modality provider is (Kotlin `ModalityProvider`).
pub trait ModalityProvider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn accounts(&self) -> Option<&dyn Accounts> {
        None
    }
    /// The models `reader` may choose now; listing sends nothing.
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

/// One voice a speech provider reads with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub label: String,
    pub languages: Vec<String>,
}

/// Reads one segment aloud for Listen (#104; Kotlin `SpeechProvider`).
pub trait SpeechProvider: ModalityProvider {
    fn voices(&self) -> &[Voice];
    fn speak(&self, request: SpeechRequest) -> BoxFuture<'_, Result<SpeechResult, Failure>>;
}

/// One segment to read (Kotlin `SpeechRequest`).
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpeechRequest {
    pub reader: String,
    pub segment: String,
    pub text: String,
    pub voice: String,
    pub language: String,
    /// From half to three times normal speed.
    pub rate: f64,
    pub max_cost: Option<i64>,
}

impl Debug for SpeechRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SpeechRequest({})", self.segment)
    }
}

impl SpeechRequest {
    /// `text` in English at normal speed.
    ///
    /// # Errors
    /// For empty text or a bound that isn't positive.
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

    /// # Errors
    /// For a rate outside half to three times normal speed.
    pub fn at_rate(mut self, rate: f64) -> Result<Self, Invalid> {
        if !(0.5..=3.0).contains(&rate) {
            return Err(Invalid("a rate is from 0.5 to 3"));
        }
        self.rate = rate;
        Ok(self)
    }
}

/// Where one word of a segment is said: its UTF-16 range in the text, as Kotlin indexes it, and its time in the audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordTiming {
    pub start: usize,
    pub end: usize,
    pub at_millis: i64,
    pub duration_millis: i64,
}

/// A segment's audio, and its words placed in it when the provider knows where.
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

/// Turns the reader's recording into text for dictation (Kotlin `TranscriptionProvider`).
pub trait TranscriptionProvider: ModalityProvider {
    /// The audio types it takes.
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
    /// # Errors
    /// For no audio, a choice that isn't the reader's voice, or a bound that isn't positive.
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

/// Describes a figure the reader chose (#72; Kotlin `ImageDescriptionProvider`).
pub trait ImageDescriptionProvider: ModalityProvider {
    fn media_types(&self) -> &[String];
    fn max_image_bytes(&self) -> usize;
    fn describe(&self, request: ImageRequest) -> BoxFuture<'_, Result<ImageDescription, Failure>>;
}

/// One figure, with only the context the reader approved: alt text, caption and nearby text.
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
    /// # Errors
    /// For no image, a choice that isn't the reader's image, or a bound that isn't positive.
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
    /// Each cites an entry of the request's context, by its index.
    pub citations: Vec<Citation>,
    pub receipt: Receipt,
}

impl Debug for ImageDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImageDescription")
    }
}

/// What every modality subject gives the kit (Kotlin `ModalityContract.Subject`).
pub trait Subject: Send + Sync {
    /// How many requests reached the stand-in since the subject opened.
    fn sent(&self) -> usize;
    /// Makes the next request wait for cancellation instead of answering.
    fn stall_next(&self);
    /// Signs `reader` in at the stand-in, for a provider with per-reader accounts.
    fn connect(&self, _reader: &str) {}
    /// Every secret the stand-in uses, such as a synthetic key. None may reach a log or a result.
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
    /// A local provider's configured address, which it may report as its destination.
    fn configured_hosts(&self) -> Vec<String> {
        Vec::new()
    }
}

/// One request the provider supports ran: its receipt, and the text it returned, for the secrets check.
#[derive(Debug, Clone)]
pub struct Supported {
    pub receipt: Receipt,
    pub said: Vec<String>,
}

/// A request the provider must refuse as unsupported before anything is sent, and what is wrong with it.
pub type Unsupported<'a> = (&'static str, BoxFuture<'a, Result<(), Failure>>);

/// What one kind of modality provider adds to the shared checks (Kotlin's abstract members of `ModalityContract`).
pub trait Kind: Send + Sync + 'static {
    type Subject: ?Sized + Subject;
    /// The modality task this kind of provider declares.
    const TASK: &'static str;
    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider;
    /// Runs one request the provider supports for `reader`.
    fn supported<'a>(
        subject: &'a Self::Subject,
        reader: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>>;
    fn unsupported<'a>(subject: &'a Self::Subject, reader: &'a str) -> Vec<Unsupported<'a>>;
    /// Text in the requests or the stand-in's answers that a failure must never repeat.
    fn private_text(subject: &Self::Subject) -> Vec<String>;
}

/// Opens a fresh subject of kind `K`.
pub type Open<K> = Box<dyn Fn() -> BoxFuture<'static, Arc<<K as Kind>::Subject>> + Send + Sync>;

/// The subjects one check opened, and what it saw.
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

    /// After a check: no subject's secrets reached anything the check saw.
    pub fn finish(self) {
        let secrets: Vec<String> = self.opened.iter().flat_map(|s| s.secrets()).collect();
        self.watch.check(&secrets);
    }

    /// Runs a supported request, which must succeed, and records what it returned.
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

/// The failure `call` must end in, recorded for the secrets check.
pub(crate) async fn failure<T: Debug>(watch: &SecretWatch, call: impl Future<Output = Result<T, Failure>>) -> Failure {
    match call.await {
        Err(failure) => {
            watch.saw(&failure);
            failure
        }
        Ok(value) => panic!("expected a failure, got {value:?}"),
    }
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

pub async fn the_declaration_is_one_task_with_exactly_its_modalities<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    let provider = K::provider(&subject);
    let declaration = provider.declaration();
    assert_eq!(declaration.problems(), Vec::<String>::new());
    assert_eq!(declaration.task_names(), vec![K::TASK.to_owned()], "one modality task");
    let declared = &declaration.tasks[0];
    let (input, output) = modality_io(K::TASK).expect("a modality task");
    assert_eq!((input, output), (sorted(&declared.input), sorted(&declared.output)));
    assert_eq!(
        declared.live,
        K::TASK == super::declaration::CONVERSATION,
        "only the conversation is live"
    );
    assert_eq!(
        declaration.account.per_reader(),
        provider.accounts().is_some(),
        "reader accounts exactly when each reader has one"
    );
    // Core draws its badge and lists its models from what it declares (#202).
    assert!(
        declaration.branding.is_some() && declaration.models.is_some(),
        "declare branding and where models come from"
    );
    subject.connect(A);
    let listed = provider.models(A).await.expect("the models");
    for model in listed {
        assert_eq!(
            model.problems(&declaration.task_names()),
            Vec::<String>::new(),
            "{}",
            model.id
        );
    }
}

pub async fn what_the_provider_does_not_support_is_refused_before_anything_is_sent<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    subject.connect(A);
    let before = subject.sent();
    for (why, request) in K::unsupported(&subject, A) {
        assert_eq!(
            failure(&kit.watch, request).await.problem,
            Problem::Unsupported,
            "{why}"
        );
        assert_eq!(before, subject.sent(), "{why} sends nothing");
    }
}

pub async fn a_signed_out_reader_sends_nothing<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    if !K::provider(&subject).declaration().account.per_reader() {
        return;
    }
    let before = subject.sent();
    let refused = failure(&kit.watch, K::supported(&subject, A, None)).await;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(before, subject.sent());
}

pub async fn usage_names_only_declared_hosts<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    subject.connect(A);
    let receipt = kit.supported(&subject, None).await.expect("supported");
    if receipt.usage.cost.unwrap_or(0) > 0 {
        assert!(receipt.usage.currency.is_some(), "a cost has a currency");
    }
    let declaration = K::provider(&subject).declaration();
    let configured = subject.configured_hosts();
    for host in &receipt.destinations {
        assert!(
            declaration.declares(host) || configured.contains(host),
            "{host} is declared"
        );
    }
}

pub async fn the_readers_spend_bound_holds<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    subject.connect(A);
    let before = subject.sent();
    match kit.supported(&subject, Some(1)).await {
        Ok(receipt) => assert!(
            receipt.usage.cost.unwrap_or(0) <= 1,
            "the request cost no more than the bound"
        ),
        Err(refused) => {
            assert_eq!(refused.problem, Problem::Quota);
            assert_eq!(before, subject.sent(), "nothing was sent");
        }
    }
}

pub async fn cancelling_stops_the_request_and_leaves_the_provider_usable<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    subject.connect(A);
    subject.stall_next();
    let running = Arc::clone(&subject);
    let request = tokio::spawn(async move { K::supported(&*running, A, None).await.map(|s| s.receipt) });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!request.is_finished(), "the stalled request is still running");
    request.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), request)
        .await
        .expect("cancelled in time");
    assert!(ended.is_err_and(|e| e.is_cancelled()), "cancelled");
    kit.supported(&subject, None).await.expect("usable again");
}

pub async fn failures_carry_no_text<K: Kind>(kit: &mut Kit<K>) {
    let subject = kit.open().await;
    subject.connect(A);
    let mut text = String::new();
    for (_, request) in K::unsupported(&subject, A) {
        text.push_str(&failure_text(&failure(&kit.watch, request).await));
        text.push(' ');
    }
    for private in K::private_text(&subject) {
        assert!(!text.contains(&private), "a failure repeats no text");
    }
}

/// The longest segment a speech provider must take in one request, in UTF-16 units.
pub const MAX_SEGMENT: usize = 5000;
/// The standard audio types a segment may come back as.
pub const AUDIO: [&str; 7] = [
    "audio/mpeg",
    "audio/ogg",
    "audio/opus",
    "audio/wav",
    "audio/aac",
    "audio/flac",
    "audio/webm",
];

/// A speech subject: a provider and a synthetic segment to read (Kotlin `SpeechContract.Subject`).
pub trait SpeechSubject: Subject {
    fn provider(&self) -> &dyn SpeechProvider;
    fn text(&self) -> &str;
}

/// What a speech provider for Listen passes (#104; Kotlin `SpeechContract`).
#[derive(Debug)]
pub struct Speech;

fn speech_request(
    subject: &dyn SpeechSubject,
    voice: Option<&str>,
    text: Option<String>,
    max_cost: Option<i64>,
) -> SpeechRequest {
    let first = &subject.provider().voices()[0];
    let text = text.unwrap_or_else(|| subject.text().to_owned());
    let mut request = SpeechRequest::new(A, "segment-1", &text, voice.unwrap_or(&first.id), max_cost).expect("valid");
    request.language.clone_from(&first.languages[0]);
    request
}

impl Kind for Speech {
    type Subject = dyn SpeechSubject;
    const TASK: &'static str = SPEECH;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = speech_request(subject, None, None, max_cost);
        Box::pin(async move {
            let result = subject.provider().speak(request).await?;
            Ok(Supported {
                said: vec![format!("{result:?}")],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let provider = subject.provider();
        let mut other_language = speech_request(subject, None, None, None);
        "zz".clone_into(&mut other_language.language);
        let length = kotlin::utf16_len(subject.text());
        let long = subject.text().repeat(1 + MAX_SEGMENT / length);
        let speak = |request: SpeechRequest| -> BoxFuture<'a, Result<(), Failure>> {
            Box::pin(async move { provider.speak(request).await.map(drop) })
        };
        vec![
            (
                "an unknown voice",
                speak(speech_request(subject, Some("no-such-voice"), None, None)),
            ),
            ("a language the voice doesn't speak", speak(other_language)),
            (
                "a segment too long to read at once",
                speak(speech_request(subject, None, Some(long), None)),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.text().to_owned()]
    }
}

pub async fn every_voice_is_named_with_its_languages(kit: &mut Kit<Speech>) {
    let subject = kit.open().await;
    let voices = subject.provider().voices();
    assert!(!voices.is_empty(), "at least one voice");
    let ids: std::collections::BTreeSet<_> = voices.iter().map(|v| &v.id).collect();
    assert_eq!(voices.len(), ids.len(), "voice ids are unique");
    for voice in voices {
        assert!(
            !kotlin::is_blank(&voice.label) && !voice.languages.is_empty(),
            "{}",
            voice.id
        );
    }
}

pub async fn a_segment_comes_back_as_audio_with_its_words_placed(kit: &mut Kit<Speech>) {
    let subject = kit.open().await;
    subject.connect(A);
    let text = subject.text();
    let result = subject
        .provider()
        .speak(speech_request(&*subject, None, None, None))
        .await;
    kit.watch.saw(&result);
    let result = result.expect("spoken");
    assert!(!result.audio.is_empty(), "audio");
    assert!(
        AUDIO.contains(&result.media_type.as_str()),
        "{} is a standard audio type",
        result.media_type
    );
    // Without timings core estimates them; with them, each places one word of the text, in order.
    let Some(timings) = result.timings else {
        return;
    };
    assert_ne!(timings.len(), 0, "timings");
    for pair in timings.windows(2) {
        assert!(
            pair[0].end <= pair[1].start && pair[0].at_millis <= pair[1].at_millis,
            "words in order"
        );
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    for word in timings {
        assert!(
            word.start < word.end && word.end <= units.len(),
            "a word within the text"
        );
        let said = String::from_utf16_lossy(&units[word.start..word.end]);
        assert!(!kotlin::is_blank(&said) && word.duration_millis >= 0);
    }
}

/// A transcription subject: a synthetic recording and the words it says (Kotlin `TranscriptionContract.Subject`).
pub trait TranscriptionSubject: Subject {
    fn provider(&self) -> &dyn TranscriptionProvider;
    fn audio(&self) -> Vec<u8>;
    fn media_type(&self) -> &str;
    fn words(&self) -> &str;
}

/// What a transcription provider for dictation passes (Kotlin `TranscriptionContract`).
#[derive(Debug)]
pub struct Transcription;

fn transcription_request(
    subject: &dyn TranscriptionSubject,
    media_type: &str,
    max_cost: Option<i64>,
) -> TranscriptionRequest {
    let choice = ReaderChoice::new(Modality::Voice, "dictation").expect("valid");
    TranscriptionRequest::new(A, subject.audio(), media_type, choice, max_cost).expect("valid")
}

impl Kind for Transcription {
    type Subject = dyn TranscriptionSubject;
    const TASK: &'static str = TRANSCRIPTION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = transcription_request(subject, subject.media_type(), max_cost);
        Box::pin(async move {
            let result = subject.provider().transcribe(request).await?;
            Ok(Supported {
                said: vec![result.text],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let request = transcription_request(subject, "audio/x-unknown", None);
        let refused = Box::pin(async move { subject.provider().transcribe(request).await.map(drop) });
        vec![("an audio type it doesn't take", refused as BoxFuture<'a, _>)]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.words().to_owned()]
    }
}

pub async fn the_readers_recording_comes_back_as_text(kit: &mut Kit<Transcription>) {
    let subject = kit.open().await;
    subject.connect(A);
    let provider = subject.provider();
    assert!(
        provider.media_types().iter().any(|t| t == subject.media_type()),
        "the subject's recording is a type the provider takes"
    );
    let result = provider
        .transcribe(transcription_request(&*subject, subject.media_type(), None))
        .await;
    let result = result.expect("transcribed");
    kit.watch.saw_text(&result.text);
    assert_eq!(subject.words(), kotlin::trim(&result.text));
}

pub async fn only_the_readers_own_choice_of_voice_sends_audio(kit: &mut Kit<Transcription>) {
    let subject = kit.open().await;
    let image = ReaderChoice::new(Modality::Image, "dictation").expect("valid");
    assert!(TranscriptionRequest::new(A, subject.audio(), subject.media_type(), image, None).is_err());
    assert!(ReaderChoice::new(Modality::Text, "dictation").is_err());
}

/// An image description subject: a synthetic figure and its approved context (Kotlin `ImageDescriptionContract.Subject`).
pub trait ImageSubject: Subject {
    fn provider(&self) -> &dyn ImageDescriptionProvider;
    fn image(&self) -> Vec<u8>;
    fn media_type(&self) -> &str;
    fn context(&self) -> Vec<String>;
}

/// What an image description provider for figures passes (#72; Kotlin `ImageDescriptionContract`).
#[derive(Debug)]
pub struct ImageDescriptions;

fn image_request(subject: &dyn ImageSubject, image: Vec<u8>, media_type: &str, max_cost: Option<i64>) -> ImageRequest {
    let choice = ReaderChoice::new(Modality::Image, "figure").expect("valid");
    ImageRequest::new(A, image, media_type, subject.context(), choice, max_cost).expect("valid")
}

impl Kind for ImageDescriptions {
    type Subject = dyn ImageSubject;
    const TASK: &'static str = IMAGE_DESCRIPTION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = image_request(subject, subject.image(), subject.media_type(), max_cost);
        Box::pin(async move {
            let result = subject.provider().describe(request).await?;
            Ok(Supported {
                said: vec![result.description],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let provider = subject.provider();
        let describe = |request: ImageRequest| -> BoxFuture<'a, Result<(), Failure>> {
            Box::pin(async move { provider.describe(request).await.map(drop) })
        };
        let oversized = vec![0; provider.max_image_bytes() + 1];
        vec![
            (
                "an image type it doesn't take",
                describe(image_request(subject, subject.image(), "image/x-unknown", None)),
            ),
            (
                "an image over its size limit",
                describe(image_request(subject, oversized, subject.media_type(), None)),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        subject.context()
    }
}

pub async fn a_chosen_figure_is_described_from_its_approved_context(kit: &mut Kit<ImageDescriptions>) {
    let subject = kit.open().await;
    subject.connect(A);
    let provider = subject.provider();
    let image = subject.image();
    assert!(
        provider.media_types().iter().any(|t| t == subject.media_type()) && image.len() <= provider.max_image_bytes(),
        "the subject's figure is one it takes"
    );
    let result = provider
        .describe(image_request(&*subject, image, subject.media_type(), None))
        .await;
    let result = result.expect("described");
    kit.watch.saw_text(&result.description);
    assert!(!kotlin::is_blank(&result.description));
    assert!(!result.citations.is_empty(), "it cites the approved context");
    let context = subject.context();
    for citation in &result.citations {
        let real = usize::try_from(citation.passage).is_ok_and(|i| i < context.len());
        assert!(real && !kotlin::is_blank(&citation.label), "a real context entry");
    }
}

pub async fn only_the_readers_own_choice_of_image_sends_it(kit: &mut Kit<ImageDescriptions>) {
    let subject = kit.open().await;
    let voice = ReaderChoice::new(Modality::Voice, "figure").expect("valid");
    let request = ImageRequest::new(A, subject.image(), subject.media_type(), subject.context(), voice, None);
    assert!(request.is_err());
}

/// Runs one modality kit's checks, one test each: `$kind` is the [`Kind`], `$open` an
/// `async fn() -> Arc<<$kind as Kind>::Subject>`, and each case is `module::check`, under `$crate::provider`.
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
                $crate::provider::$module::$case(&mut kit).await;
                kit.finish();
            }
        )*
    };
}

/// The seven checks every modality kit runs, for [`modality_cases!`].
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

/// Runs the speech kit (Kotlin `SpeechContract`, 9 checks) on subjects `$open` opens.
#[macro_export]
macro_rules! speech_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::Speech, $open;
            modality::every_voice_is_named_with_its_languages,
            modality::a_segment_comes_back_as_audio_with_its_words_placed,
        );
    };
}

/// Runs the transcription kit (Kotlin `TranscriptionContract`, 9 checks) on subjects `$open` opens.
#[macro_export]
macro_rules! transcription_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::Transcription, $open;
            modality::the_readers_recording_comes_back_as_text,
            modality::only_the_readers_own_choice_of_voice_sends_audio,
        );
    };
}

/// Runs the image description kit (Kotlin `ImageDescriptionContract`, 9 checks) on subjects `$open` opens.
#[macro_export]
macro_rules! image_description_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::modality::ImageDescriptions, $open;
            modality::a_chosen_figure_is_described_from_its_approved_context,
            modality::only_the_readers_own_choice_of_image_sends_it,
        );
    };
}

/// The checks of Kotlin's `ModalityContracts.kt`: 7 shared, and 2 each for speech, transcription and figures.
pub const CASES: usize = 13;
