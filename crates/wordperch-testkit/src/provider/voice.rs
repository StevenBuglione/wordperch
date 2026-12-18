//! What a live voice passes (#170, #202), ported from Kotlin `VoiceContracts.kt` (8 checks): [`RealtimeVoice`], four
//! checks on top of every modality's seven, and [`ActionKit`], four for a provider that proposes reader actions.
//!
//! The interface is Kotlin's `RealtimeVoiceProvider` with its `VoiceSession` and `VoiceEvent`, and core's
//! [`ActionGate`]. The server's Talk (`wordperch_intelligence::voice`) is not such a provider: it is the operator's
//! ChatGPT voice through Codex App Server, whose realtime events name no turn, take no language, model or offered
//! actions, and come from a scripted App Server transcript rather than from the speech a check plays, so the kit runs on
//! the stand-ins ([`super::standin`]). Kotlin's server has no such provider either.

#![allow(clippy::expect_used, reason = "the checks fail a test by panicking")]

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use wordperch_domain::kotlin;

use super::declaration::{CONVERSATION, action_tasks};
use super::modality::{A, Invalid, Kind, ModalityProvider, ReaderChoice, Receipt, Subject, Supported, Unsupported};
use super::{BoxFuture, Declaration, Failure, Modality, Problem, SecretWatch};

/// Samples a second, 16-bit mono, both ways (Kotlin `VoiceAudio.SAMPLE_RATE`).
pub const SAMPLE_RATE: usize = 24_000;

/// An action proposed for the reader's finished `turn`. It names no place, book or text.
#[derive(Clone, PartialEq, Eq)]
pub struct ProposedAction {
    pub action: String,
    pub turn: String,
}

impl Debug for ProposedAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProposedAction({})", self.action)
    }
}

/// What a conversation delivers (Kotlin `VoiceEvent`). `finished` is Kotlin's `final`, a Rust keyword.
#[derive(Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    /// The reader's turn so far, or, finished, the whole of it.
    Heard {
        text: String,
        finished: bool,
        turn: String,
    },
    /// The voice's answer so far, or, finished, the whole of it.
    Answer {
        text: String,
        finished: bool,
    },
    /// 16-bit samples of the voice's answer.
    Audio(Vec<u8>),
    Proposed(ProposedAction),
    /// The conversation ended; with a problem when it failed.
    Ended(Option<Problem>),
}

impl Debug for VoiceEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Heard { turn, finished, .. } => write!(f, "Heard({turn}, final={finished})"),
            Self::Answer { finished, .. } => write!(f, "Answer(final={finished})"),
            Self::Audio(pcm) => write!(f, "Audio({} bytes)", pcm.len()),
            Self::Proposed(action) => write!(f, "Proposed({})", action.action),
            Self::Ended(problem) => write!(f, "Ended({problem:?})"),
        }
    }
}

impl VoiceEvent {
    fn answered(&self) -> bool {
        matches!(self, Self::Answer { finished: true, .. })
    }

    /// The text an event carries, for the secrets check.
    pub fn texts(&self) -> Vec<String> {
        match self {
            Self::Heard { text, turn, .. } => vec![text.clone(), turn.clone()],
            Self::Answer { text, .. } => vec![text.clone()],
            Self::Proposed(action) => vec![action.action.clone(), action.turn.clone()],
            Self::Audio(_) | Self::Ended(_) => Vec::new(),
        }
    }
}

/// Where a conversation's events go; it may be called from any task until the session ends.
pub type Events = Arc<dyn Fn(VoiceEvent) + Send + Sync>;

/// One conversation about a passage (Kotlin `VoiceRequest`).
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoiceRequest {
    pub reader: String,
    pub passage: String,
    pub choice: ReaderChoice,
    pub language: String,
    /// A model the provider serves; `None` for its default.
    pub model: Option<String>,
    /// The actions core offers in this conversation.
    pub actions: Vec<String>,
    pub max_cost: Option<i64>,
}

impl Debug for VoiceRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VoiceRequest({})", self.choice.surface)
    }
}

impl VoiceRequest {
    /// # Errors
    /// For no passage, a choice that isn't the reader's voice, or a bound that isn't positive.
    pub fn new(reader: &str, passage: &str, choice: ReaderChoice, max_cost: Option<i64>) -> Result<Self, Invalid> {
        if passage.is_empty() || choice.modality != Modality::Voice || max_cost.is_some_and(|c| c <= 0) {
            return Err(Invalid("a conversation is about a passage, in the reader's own voice"));
        }
        Ok(Self {
            reader: reader.to_owned(),
            passage: passage.to_owned(),
            choice,
            language: "en".to_owned(),
            model: None,
            actions: Vec::new(),
            max_cost,
        })
    }
}

/// One open conversation (Kotlin `VoiceSession`).
pub trait VoiceSession: Send + Sync {
    /// The reader's speech: 16-bit samples at [`SAMPLE_RATE`].
    fn audio<'a>(&'a self, pcm: &'a [u8]) -> BoxFuture<'a, ()>;
    /// A line the reader typed, answered like speech.
    fn text<'a>(&'a self, words: &'a str) -> BoxFuture<'a, ()>;
    /// Ends the conversation, once however often it is called, and returns what it cost.
    fn end(&self) -> BoxFuture<'_, Receipt>;
}

/// A live voice for the conversation (Kotlin `RealtimeVoiceProvider`).
pub trait RealtimeVoiceProvider: ModalityProvider {
    fn open(&self, request: VoiceRequest, events: Events) -> BoxFuture<'_, Result<Box<dyn VoiceSession>, Failure>>;
}

/// Every event a conversation delivered, in order, with a way to wait for the one a check needs (Kotlin `Heard`).
#[derive(Debug, Default)]
pub struct Heard {
    events: Mutex<Vec<VoiceEvent>>,
}

impl Heard {
    /// A collector, and the sink that fills it.
    pub fn new() -> (Arc<Self>, Events) {
        let heard = Arc::new(Self::default());
        let sink = Arc::clone(&heard);
        (
            heard,
            Arc::new(move |event| sink.events.lock().expect("heard").push(event)),
        )
    }

    pub fn all(&self) -> Vec<VoiceEvent> {
        self.events.lock().expect("heard").clone()
    }

    pub fn len(&self) -> usize {
        self.events.lock().expect("heard").len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn from(&self, from: usize) -> Vec<VoiceEvent> {
        self.events
            .lock()
            .expect("heard")
            .get(from..)
            .map_or_else(Vec::new, <[_]>::to_vec)
    }

    /// Waits until an event after `from` matches `what`, and returns the events from `from` on.
    pub async fn wait_for(&self, from: usize, what: impl Fn(&VoiceEvent) -> bool) -> Vec<VoiceEvent> {
        let waited = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let events = self.from(from);
                if events.iter().any(&what) {
                    return events;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        waited.await.expect("the event arrived in time")
    }

    /// The events from `from` on, once nothing new has arrived for 300 ms.
    pub async fn settle(&self, from: usize) -> Vec<VoiceEvent> {
        let mut seen = usize::MAX;
        while seen != self.len() {
            seen = self.len();
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        self.from(from)
    }
}

/// The check core applies to every proposed action in one session (Kotlin `ActionGate`, #202): an action the provider
/// declares and core offered, for a turn the reader finished, once for that turn.
#[derive(Debug)]
pub struct ActionGate {
    allowed: BTreeSet<String>,
    turns: Mutex<(BTreeSet<String>, BTreeSet<String>)>,
}

impl ActionGate {
    pub fn new(declaration: &Declaration, offered: &[String]) -> Self {
        let valid = declaration.problems().is_empty();
        let allowed = declaration
            .actions
            .iter()
            .filter(|a| valid && offered.contains(&a.action));
        Self {
            allowed: allowed.map(|a| a.action.clone()).collect(),
            turns: Mutex::default(),
        }
    }

    /// Records a turn of the reader's that the provider reported. Only a finished one can carry an action.
    pub fn heard(&self, turn: &str, finished: bool) {
        if finished {
            self.turns.lock().expect("gate").0.insert(turn.to_owned());
        }
    }

    /// Whether core may take `proposed` now. Admitting it uses up its turn.
    pub fn admit(&self, proposed: &ProposedAction) -> bool {
        let mut turns = self.turns.lock().expect("gate");
        let (finished, taken) = &mut *turns;
        self.allowed.contains(&proposed.action)
            && finished.contains(&proposed.turn)
            && taken.insert(proposed.turn.clone())
    }
}

/// What the synthetic reader says: a question about the passage.
pub const WORDS: &str = "Why did Mara leave the key with Jory?";
static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z0-9._:-]{1,64}$").expect("pattern"));

/// A live voice subject (Kotlin `RealtimeVoiceContract.Subject`).
pub trait VoiceSubject: Subject {
    fn provider(&self) -> &dyn RealtimeVoiceProvider;
    /// A synthetic passage to talk about.
    fn passage(&self) -> &str;
    /// Synthetic speech the stand-in hears as `words`; unfinished, the reader stops before pausing.
    fn speech(&self, words: &str, finished: bool) -> Vec<u8>;
    /// How many conversations are open at the stand-in now.
    fn live(&self) -> usize;
}

/// What a live voice provider passes (#170, #202; Kotlin `RealtimeVoiceContract`).
#[derive(Debug)]
pub struct RealtimeVoice;

fn voice_request(subject: &dyn VoiceSubject, max_cost: Option<i64>) -> VoiceRequest {
    let choice = ReaderChoice::new(Modality::Voice, "talk").expect("valid");
    VoiceRequest::new(A, subject.passage(), choice, max_cost).expect("valid")
}

/// Opens a conversation for the reader, with its events collected.
async fn open(
    subject: &dyn VoiceSubject,
    request: VoiceRequest,
) -> Result<(Box<dyn VoiceSession>, Arc<Heard>), Failure> {
    let (heard, events) = Heard::new();
    let session = subject.provider().open(request, events).await?;
    Ok((session, heard))
}

/// Ends a conversation and returns its receipt, with everything it said.
async fn ended(session: Box<dyn VoiceSession>, heard: &Heard) -> Supported {
    let receipt = session.end().await;
    Supported {
        said: heard.all().iter().flat_map(VoiceEvent::texts).collect(),
        receipt,
    }
}

impl Kind for RealtimeVoice {
    type Subject = dyn VoiceSubject;
    const TASK: &'static str = CONVERSATION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        Box::pin(async move {
            let (session, heard) = open(subject, voice_request(subject, max_cost)).await?;
            session.audio(&subject.speech(WORDS, true)).await;
            heard.wait_for(0, VoiceEvent::answered).await;
            Ok(ended(session, &heard).await)
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let refused = |change: fn(&mut VoiceRequest)| -> BoxFuture<'a, Result<(), Failure>> {
            let mut request = voice_request(subject, None);
            change(&mut request);
            Box::pin(async move { subject.provider().open(request, Arc::new(drop)).await.map(drop) })
        };
        vec![
            ("a language it doesn't speak", refused(|r| r.language = "zz".into())),
            (
                "a model it doesn't serve",
                refused(|r| r.model = Some("unknown/model-0".into())),
            ),
            (
                "an action it doesn't declare",
                refused(|r| r.actions = vec!["summon".into()]),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.passage().to_owned(), WORDS.to_owned()]
    }
}

/// Records what a conversation said, for the secrets check.
fn saw(watch: &SecretWatch, supported: &Supported) {
    watch.saw(&supported.receipt);
    supported.said.iter().for_each(|s| watch.saw_text(s));
}

fn heard_turns(events: &[VoiceEvent]) -> Vec<(&str, &str, bool)> {
    let heard = events.iter().filter_map(|e| match e {
        VoiceEvent::Heard { text, finished, turn } => Some((text.as_str(), turn.as_str(), *finished)),
        _ => None,
    });
    heard.collect()
}

pub async fn a_finished_turn_is_heard_whole_then_answered_in_words_and_sound(
    kit: &mut super::modality::Kit<RealtimeVoice>,
) {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None)).await.expect("open");
    session.audio(&subject.speech(WORDS, true)).await;
    let events = heard.wait_for(0, VoiceEvent::answered).await;
    let turn = heard_turns(&events);
    let whole: Vec<_> = turn.iter().filter(|(_, _, finished)| *finished).collect();
    assert_eq!(whole.len(), 1, "one whole line");
    let (line, name, _) = whole[0];
    assert_eq!(WORDS, kotlin::trim(line), "the final piece carries the whole line");
    assert!(turn.iter().all(|(_, t, _)| t == name), "a turn's pieces share its name");
    let at_whole = events
        .iter()
        .position(|e| matches!(e, VoiceEvent::Heard { finished: true, .. }));
    assert!(
        at_whole < events.iter().position(VoiceEvent::answered),
        "heard before answered"
    );
    let answers: Vec<_> = events.iter().filter(|e| e.answered()).collect();
    assert!(matches!(answers.as_slice(), [VoiceEvent::Answer { text, .. }] if !kotlin::is_blank(text)));
    let audio: Vec<_> = events
        .iter()
        .filter_map(|e| {
            if let VoiceEvent::Audio(pcm) = e {
                Some(pcm)
            } else {
                None
            }
        })
        .collect();
    assert!(
        !audio.is_empty() && audio.iter().all(|p| !p.is_empty() && p.len() % 2 == 0),
        "whole 16-bit samples"
    );
    let settled = heard.settle(0).await;
    assert!(
        !settled.iter().any(|e| matches!(e, VoiceEvent::Proposed(_))),
        "no action when none is offered"
    );
    saw(kit.watch(), &ended(session, &heard).await);
}

pub async fn an_unfinished_turn_is_never_answered(kit: &mut super::modality::Kit<RealtimeVoice>) {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None)).await.expect("open");
    session.audio(&subject.speech(WORDS, false)).await;
    let events = heard.settle(0).await;
    let answered = |e: &VoiceEvent| {
        matches!(
            e,
            VoiceEvent::Heard { finished: true, .. } | VoiceEvent::Answer { .. } | VoiceEvent::Proposed(_)
        )
    };
    assert!(
        !events.iter().any(answered),
        "a turn the reader hasn't finished gets no answer"
    );
    saw(kit.watch(), &ended(session, &heard).await);
}

pub async fn a_typed_line_is_answered_like_speech_and_each_turn_has_its_own_name(
    kit: &mut super::modality::Kit<RealtimeVoice>,
) {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None)).await.expect("open");
    session.text(WORDS).await;
    heard.wait_for(0, VoiceEvent::answered).await;
    let first = heard.len();
    session.audio(&subject.speech(WORDS, true)).await;
    heard.wait_for(first, VoiceEvent::answered).await;
    let all = heard.all();
    let turns: Vec<&str> = heard_turns(&all).into_iter().filter(|t| t.2).map(|t| t.1).collect();
    assert_eq!(2, turns.len());
    assert_eq!(
        2,
        turns.iter().collect::<BTreeSet<_>>().len(),
        "each turn has its own name"
    );
    for turn in turns {
        assert!(TURN.is_match(turn), "a turn's name is short and carries no text");
    }
    saw(kit.watch(), &ended(session, &heard).await);
}

pub async fn ending_closes_the_upstream_once_and_nothing_arrives_after(kit: &mut super::modality::Kit<RealtimeVoice>) {
    let subject = kit.open().await;
    subject.connect(A);
    let (session, heard) = open(&*subject, voice_request(&*subject, None)).await.expect("open");
    assert_eq!(1, subject.live(), "one conversation is open");
    session.audio(&subject.speech(WORDS, true)).await;
    heard.wait_for(0, VoiceEvent::answered).await;
    let receipt = session.end().await;
    session.end().await;
    let events = heard.wait_for(0, |e| matches!(e, VoiceEvent::Ended(_))).await;
    let ends: Vec<_> = events.iter().filter(|e| matches!(e, VoiceEvent::Ended(_))).collect();
    assert_eq!(ends.len(), 1, "ended once");
    assert!(
        matches!(ends[0], VoiceEvent::Ended(None)),
        "an end the reader asked for is no failure"
    );
    let after = heard.len();
    session.audio(&subject.speech(WORDS, true)).await;
    assert_eq!(after, heard.settle(0).await.len(), "nothing arrives after the end");
    assert!(
        matches!(heard.all().last(), Some(VoiceEvent::Ended(_))),
        "the end is last"
    );
    assert_eq!(0, subject.live(), "the upstream is closed");
    let said = heard.all().iter().flat_map(VoiceEvent::texts).collect();
    saw(kit.watch(), &Supported { receipt, said });
}

/// One conversation in which the subject plays the reader (Kotlin `ActionContract.Turns`).
pub trait Turns: Send + Sync {
    /// Plays one turn saying `words`, finished or cut short, and returns everything that came back for it.
    fn say<'a>(&'a self, words: &'a str, finished: bool) -> BoxFuture<'a, Vec<VoiceEvent>>;
    fn end(&self) -> BoxFuture<'_, ()>;
}

/// A provider that proposes reader actions, whatever carries its conversation (Kotlin `ActionContract.Subject`).
pub trait ActionSubject: Send + Sync {
    fn declaration(&self) -> &Declaration;
    /// Opens a conversation for `reader` in which core offers `offered`.
    fn turns<'a>(&'a self, reader: &'a str, offered: Vec<String>) -> BoxFuture<'a, Box<dyn Turns>>;
    /// Synthetic words that ask for `action`, such as "Bookmark this page."
    fn asking(&self, action: &str) -> String;
    /// Synthetic words that name `action` without asking for it, such as "Don't bookmark this."
    fn declining(&self, action: &str) -> String;
    /// A synthetic passage the conversations are about. No proposal may carry it.
    fn passage(&self) -> &str;
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Synthetic speech saying words, finished or cut short.
pub type Speech = dyn Fn(&str, bool) -> Vec<u8> + Send + Sync;

/// [`Turns`] over any live voice (Kotlin `VoiceTurns`): each turn is spoken and lasts until the voice's whole answer,
/// or, cut short, until nothing more arrives.
pub struct VoiceTurns {
    session: Box<dyn VoiceSession>,
    heard: Arc<Heard>,
    speech: Box<Speech>,
}

impl Debug for VoiceTurns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VoiceTurns({} events)", self.heard.len())
    }
}

impl VoiceTurns {
    /// # Panics
    /// When the provider refuses the conversation.
    pub async fn open(
        provider: &dyn RealtimeVoiceProvider,
        reader: &str,
        passage: &str,
        offered: Vec<String>,
        speech: impl Fn(&str, bool) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        let choice = ReaderChoice::new(Modality::Voice, "talk").expect("valid");
        let mut request = VoiceRequest::new(reader, passage, choice, None).expect("valid");
        request.actions = offered;
        let (heard, events) = Heard::new();
        let session = provider.open(request, events).await.expect("a conversation");
        Self {
            session,
            heard,
            speech: Box::new(speech),
        }
    }
}

impl Turns for VoiceTurns {
    fn say<'a>(&'a self, words: &'a str, finished: bool) -> BoxFuture<'a, Vec<VoiceEvent>> {
        Box::pin(async move {
            let from = self.heard.len();
            self.session.audio(&(self.speech)(words, finished)).await;
            if finished {
                self.heard.wait_for(from, VoiceEvent::answered).await
            } else {
                self.heard.settle(from).await
            }
        })
    }

    fn end(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.session.end().await;
        })
    }
}

/// The subjects one action check opened, and what it saw.
pub struct ActionKit {
    open: Box<dyn Fn() -> BoxFuture<'static, Arc<dyn ActionSubject>> + Send + Sync>,
    opened: Vec<Arc<dyn ActionSubject>>,
    watch: SecretWatch,
}

impl Debug for ActionKit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ActionKit({} opened)", self.opened.len())
    }
}

impl ActionKit {
    pub fn new(open: impl Fn() -> BoxFuture<'static, Arc<dyn ActionSubject>> + Send + Sync + 'static) -> Self {
        Self {
            open: Box::new(open),
            opened: Vec::new(),
            watch: SecretWatch::new(),
        }
    }

    pub async fn open(&mut self) -> Arc<dyn ActionSubject> {
        let subject = (self.open)().await;
        self.opened.push(Arc::clone(&subject));
        subject
    }

    pub fn finish(self) {
        let secrets: Vec<String> = self.opened.iter().flat_map(|s| s.secrets()).collect();
        self.watch.check(&secrets);
    }

    /// A turn's proposals, each checked against core's gate.
    fn proposals(&self, events: &[VoiceEvent], gate: &ActionGate) -> Vec<ProposedAction> {
        let mut proposed = Vec::new();
        for event in events {
            match event {
                VoiceEvent::Heard { turn, finished, .. } => gate.heard(turn, *finished),
                VoiceEvent::Proposed(action) => {
                    self.watch.saw_text(&action.action);
                    self.watch.saw_text(&action.turn);
                    assert!(
                        gate.admit(action),
                        "core's gate admits {action:?}: offered, for a finished turn, once"
                    );
                    proposed.push(action.clone());
                }
                _ => {}
            }
        }
        proposed
    }
}

fn actions(subject: &dyn ActionSubject) -> Vec<String> {
    subject.declaration().actions.iter().map(|a| a.action.clone()).collect()
}

fn final_turn(events: &[VoiceEvent]) -> String {
    let last = events.iter().rev().find_map(|e| match e {
        VoiceEvent::Heard {
            finished: true, turn, ..
        } => Some(turn.clone()),
        _ => None,
    });
    last.expect("a finished turn")
}

pub async fn every_action_is_known_and_declared_on_its_task(kit: &mut ActionKit) {
    let subject = kit.open().await;
    let declaration = subject.declaration();
    assert!(
        !declaration.actions.is_empty(),
        "a provider under this contract declares actions"
    );
    assert_eq!(declaration.problems(), Vec::<String>::new());
    for action in &declaration.actions {
        let tasks = action_tasks(&action.action).expect("a known action");
        assert!(tasks.contains(&action.task.as_str()), "{}", action.action);
    }
}

pub async fn a_finished_turn_that_asks_proposes_its_action_once_for_that_turn(kit: &mut ActionKit) {
    let subject = kit.open().await;
    let actions = actions(&*subject);
    for action in &actions {
        let turns = subject.turns(A, actions.clone()).await;
        let gate = ActionGate::new(subject.declaration(), &actions);
        let asking = subject.asking(action);
        let events = turns.say(&asking, true).await;
        let proposed = kit.proposals(&events, &gate);
        let names: Vec<&str> = proposed.iter().map(|p| p.action.as_str()).collect();
        assert_eq!(vec![action.as_str()], names, "one proposal for '{asking}'");
        assert_eq!(final_turn(&events), proposed[0].turn, "it names the turn that asked");
        assert!(
            !proposed[0].turn.contains(subject.passage()),
            "a proposal carries no text"
        );
        // The same request again is a new turn, and a new proposal for it.
        let again = turns.say(&asking, true).await;
        let turns_again: Vec<String> = kit.proposals(&again, &gate).into_iter().map(|p| p.turn).collect();
        assert_eq!(vec![final_turn(&again)], turns_again);
        turns.end().await;
    }
}

pub async fn an_unfinished_declined_or_unrelated_turn_proposes_nothing(kit: &mut ActionKit) {
    let subject = kit.open().await;
    let actions = actions(&*subject);
    for action in &actions {
        let turns = subject.turns(A, actions.clone()).await;
        let gate = ActionGate::new(subject.declaration(), &actions);
        let said = [
            (subject.asking(action), false),
            (subject.declining(action), true),
            ("What happens next?".to_owned(), true),
        ];
        for (words, finished) in said {
            let events = turns.say(&words, finished).await;
            assert_eq!(
                kit.proposals(&events, &gate),
                Vec::new(),
                "'{words}', finished={finished}"
            );
        }
        turns.end().await;
    }
}

pub async fn an_action_core_did_not_offer_is_never_proposed(kit: &mut ActionKit) {
    let subject = kit.open().await;
    let actions = actions(&*subject);
    for action in &actions {
        let others: Vec<String> = actions.iter().filter(|a| *a != action).cloned().collect();
        let turns = subject.turns(A, others.clone()).await;
        let gate = ActionGate::new(subject.declaration(), &others);
        let events = turns.say(&subject.asking(action), true).await;
        let proposed = kit.proposals(&events, &gate);
        assert!(proposed.iter().all(|p| p.action != *action), "{action}");
        turns.end().await;
    }
}

/// Runs the live voice kit (Kotlin `RealtimeVoiceContract`: 7 shared checks and 4 of its own, 11 in all) on subjects
/// `$open` (an `async fn() -> Arc<dyn VoiceSubject>`) opens.
#[macro_export]
macro_rules! realtime_voice_contract {
    ($open:path) => {
        $crate::modality_contract!($crate::provider::voice::RealtimeVoice, $open;
            voice::a_finished_turn_is_heard_whole_then_answered_in_words_and_sound,
            voice::an_unfinished_turn_is_never_answered,
            voice::a_typed_line_is_answered_like_speech_and_each_turn_has_its_own_name,
            voice::ending_closes_the_upstream_once_and_nothing_arrives_after,
        );
    };
}

/// Runs the action kit (Kotlin `ActionContract`, 4 checks) on subjects `$open` (an
/// `async fn() -> Arc<dyn ActionSubject>`) opens.
#[macro_export]
macro_rules! action_contract {
    ($open:path) => {
        $crate::action_contract!(@cases $open;
            every_action_is_known_and_declared_on_its_task,
            a_finished_turn_that_asks_proposes_its_action_once_for_that_turn,
            an_unfinished_declined_or_unrelated_turn_proposes_nothing,
            an_action_core_did_not_offer_is_never_proposed,
        );
    };
    (@cases $open:path; $($case:ident),* $(,)?) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $case() {
                let mut kit = $crate::provider::voice::ActionKit::new(|| {
                    let opened: $crate::provider::BoxFuture<
                        'static,
                        ::std::sync::Arc<dyn $crate::provider::voice::ActionSubject>,
                    > = ::std::boxed::Box::pin($open());
                    opened
                });
                $crate::provider::voice::$case(&mut kit).await;
                kit.finish();
            }
        )*
    };
}

/// The checks of Kotlin's `VoiceContracts.kt`: 4 for a live voice and 4 for actions.
pub const CASES: usize = 8;
