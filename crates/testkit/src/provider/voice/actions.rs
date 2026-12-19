use std::fmt::Debug;
use std::sync::Arc;

use super::super::declaration::action_tasks;
use super::super::modality::{A, ReaderChoice};
use super::super::{BoxFuture, Declaration, Modality, SecretWatch};
use super::{ActionGate, Events, Heard, ProposedAction, RealtimeVoiceProvider, VoiceEvent, VoiceRequest, VoiceSession};
use crate::expected::Expected;

pub trait Turns: Send + Sync {
    fn say<'a>(&'a self, words: &'a str, finished: bool) -> BoxFuture<'a, Vec<VoiceEvent>>;
    fn end(&self) -> BoxFuture<'_, ()>;
}

pub trait ActionSubject: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn turns<'a>(&'a self, reader: &'a str, offered: Vec<String>) -> BoxFuture<'a, Box<dyn Turns>>;
    fn asking(&self, action: &str) -> String;
    fn declining(&self, action: &str) -> String;
    fn passage(&self) -> &str;
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
}

pub type Speech = dyn Fn(&str, bool) -> Vec<u8> + Send + Sync;

pub struct VoiceTurns {
    session: Option<Box<dyn VoiceSession>>,
    heard: Arc<Heard>,
    speech: Box<Speech>,
}

impl Debug for VoiceTurns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VoiceTurns({} events)", self.heard.len())
    }
}

impl VoiceTurns {
    pub async fn open(
        provider: &dyn RealtimeVoiceProvider,
        reader: &str,
        passage: &str,
        offered: Vec<String>,
        speech: impl Fn(&str, bool) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        let (heard, events) = Heard::new();
        let opened = conversation(provider, reader, passage, offered, events).await;
        assert!(opened.is_ok(), "{:?}", opened.as_ref().err());
        Self {
            session: opened.ok(),
            heard,
            speech: Box::new(speech),
        }
    }
}

async fn conversation(
    provider: &dyn RealtimeVoiceProvider,
    reader: &str,
    passage: &str,
    offered: Vec<String>,
    events: Events,
) -> anyhow::Result<Box<dyn VoiceSession>> {
    let choice = ReaderChoice::new(Modality::Voice, "talk").expected("valid")?;
    let mut request = VoiceRequest::new(reader, passage, choice, None).expected("valid")?;
    request.actions = offered;
    provider.open(request, events).await.expected("a conversation")
}

impl Turns for VoiceTurns {
    fn say<'a>(&'a self, words: &'a str, finished: bool) -> BoxFuture<'a, Vec<VoiceEvent>> {
        Box::pin(async move {
            let from = self.heard.len();
            if let Some(session) = &self.session {
                session.audio(&(self.speech)(words, finished)).await;
            }
            if finished {
                self.heard.wait_for(from, VoiceEvent::answered).await
            } else {
                self.heard.settle(from).await
            }
        })
    }

    fn end(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            if let Some(session) = &self.session {
                session.end().await;
            }
        })
    }
}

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
                VoiceEvent::Answer { .. } | VoiceEvent::Audio(_) | VoiceEvent::Ended(_) => {}
            }
        }
        proposed
    }
}

fn actions(subject: &dyn ActionSubject) -> Vec<String> {
    subject.declaration().actions.iter().map(|a| a.action.clone()).collect()
}

fn final_turn(events: &[VoiceEvent]) -> anyhow::Result<String> {
    let last = events.iter().rev().find_map(|e| match e {
        VoiceEvent::Heard {
            finished: true, turn, ..
        } => Some(turn.clone()),
        VoiceEvent::Heard { .. }
        | VoiceEvent::Answer { .. }
        | VoiceEvent::Audio(_)
        | VoiceEvent::Proposed(_)
        | VoiceEvent::Ended(_) => None,
    });
    last.expected("a finished turn")
}

pub async fn every_action_is_known_and_declared_on_its_task(kit: &mut ActionKit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let declaration = subject.declaration();
    assert!(
        !declaration.actions.is_empty(),
        "a provider under this contract declares actions"
    );
    assert_eq!(declaration.problems(), Vec::<String>::new());
    for action in &declaration.actions {
        let tasks = action_tasks(&action.action).expected("a known action")?;
        assert!(tasks.contains(&action.task.as_str()), "{}", action.action);
    }
    Ok(())
}

pub async fn a_finished_turn_that_asks_proposes_its_action_once_for_that_turn(
    kit: &mut ActionKit,
) -> anyhow::Result<()> {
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
        let first = proposed.first().expected("a proposal")?;
        assert_eq!(final_turn(&events)?, first.turn, "it names the turn that asked");
        assert!(!first.turn.contains(subject.passage()), "a proposal carries no text");
        let again = turns.say(&asking, true).await;
        let turns_again: Vec<String> = kit.proposals(&again, &gate).into_iter().map(|p| p.turn).collect();
        assert_eq!(vec![final_turn(&again)?], turns_again);
        turns.end().await;
    }
    Ok(())
}

pub async fn an_unfinished_declined_or_unrelated_turn_proposes_nothing(kit: &mut ActionKit) -> anyhow::Result<()> {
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
    Ok(())
}

pub async fn an_action_core_did_not_offer_is_never_proposed(kit: &mut ActionKit) -> anyhow::Result<()> {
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
    Ok(())
}
