use std::collections::BTreeSet;
use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::modality::{Invalid, ModalityProvider, ReaderChoice, Receipt};
use super::{BoxFuture, Declaration, Failure, Modality, Problem};

mod actions;
mod realtime;

pub use actions::{
    ActionKit, ActionSubject, Speech, Turns, VoiceTurns,
    a_finished_turn_that_asks_proposes_its_action_once_for_that_turn, an_action_core_did_not_offer_is_never_proposed,
    an_unfinished_declined_or_unrelated_turn_proposes_nothing, every_action_is_known_and_declared_on_its_task,
};
pub use realtime::{
    RealtimeVoice, VoiceSubject, WORDS, a_finished_turn_is_heard_whole_then_answered_in_words_and_sound,
    a_typed_line_is_answered_like_speech_and_each_turn_has_its_own_name, an_unfinished_turn_is_never_answered,
    ending_closes_the_upstream_once_and_nothing_arrives_after,
};

pub const SAMPLE_RATE: usize = 24_000;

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

#[derive(Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    Heard { text: String, finished: bool, turn: String },
    Answer { text: String, finished: bool },
    Audio(Vec<u8>),
    Proposed(ProposedAction),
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

    pub fn texts(&self) -> Vec<String> {
        match self {
            Self::Heard { text, turn, .. } => vec![text.clone(), turn.clone()],
            Self::Answer { text, .. } => vec![text.clone()],
            Self::Proposed(action) => vec![action.action.clone(), action.turn.clone()],
            Self::Audio(_) | Self::Ended(_) => Vec::new(),
        }
    }
}

pub type Events = Arc<dyn Fn(VoiceEvent) + Send + Sync>;

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoiceRequest {
    pub reader: String,
    pub passage: String,
    pub choice: ReaderChoice,
    pub language: String,
    pub model: Option<String>,
    pub actions: Vec<String>,
    pub max_cost: Option<i64>,
}

impl Debug for VoiceRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VoiceRequest({})", self.choice.surface)
    }
}

impl VoiceRequest {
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

pub trait VoiceSession: Send + Sync {
    fn audio<'a>(&'a self, pcm: &'a [u8]) -> BoxFuture<'a, ()>;
    fn text<'a>(&'a self, words: &'a str) -> BoxFuture<'a, ()>;
    fn end(&self) -> BoxFuture<'_, Receipt>;
}

pub trait RealtimeVoiceProvider: ModalityProvider {
    fn open(&self, request: VoiceRequest, events: Events) -> BoxFuture<'_, Result<Box<dyn VoiceSession>, Failure>>;
}

#[derive(Debug, Default)]
pub struct Heard {
    events: Mutex<Vec<VoiceEvent>>,
}

impl Heard {
    pub fn new() -> (Arc<Self>, Events) {
        let heard = Arc::new(Self::default());
        let sink = Arc::clone(&heard);
        (
            heard,
            Arc::new(move |event| sink.events.lock().unwrap_or_else(PoisonError::into_inner).push(event)),
        )
    }

    pub fn all(&self) -> Vec<VoiceEvent> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn len(&self) -> usize {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn from(&self, from: usize) -> Vec<VoiceEvent> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(from..)
            .map_or_else(Vec::new, <[_]>::to_vec)
    }

    pub async fn wait_for(&self, from: usize, what: impl Fn(&VoiceEvent) -> bool) -> Vec<VoiceEvent> {
        let waited = tokio::time::timeout(Duration::from_secs(10), self.arrived(from, what)).await;
        assert!(waited.is_ok(), "the event arrived in time");
        waited.unwrap_or_default()
    }

    async fn arrived(&self, from: usize, what: impl Fn(&VoiceEvent) -> bool) -> Vec<VoiceEvent> {
        loop {
            let events = self.from(from);
            if events.iter().any(&what) {
                return events;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub async fn settle(&self, from: usize) -> Vec<VoiceEvent> {
        let mut seen = usize::MAX;
        while seen != self.len() {
            seen = self.len();
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        self.from(from)
    }
}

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

    pub fn heard(&self, turn: &str, finished: bool) {
        if finished {
            self.turns
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .0
                .insert(turn.to_owned());
        }
    }

    pub fn admit(&self, proposed: &ProposedAction) -> bool {
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        let (finished, taken) = &mut *turns;
        self.allowed.contains(&proposed.action)
            && finished.contains(&proposed.turn)
            && taken.insert(proposed.turn.clone())
    }
}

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
                $crate::provider::voice::$case(&mut kit).await.unwrap();
                kit.finish();
            }
        )*
    };
}

pub const CASES: usize = 8;
