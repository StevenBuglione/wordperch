use std::collections::VecDeque;
use std::future::ready;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use serde_json::Value;

use crate::bench::Bench;
use crate::checks::{Agent, Event, Service, Talk};
use crate::{Conversation, Input, Operation, Outcome, Output, Thinking, Tools, Translator, VoiceSpec, WorkState};

#[derive(Debug)]
pub struct Rehearsal<T, S> {
    bench: Bench<T>,
    service: S,
    wire: VecDeque<Value>,
    asked: usize,
    told: usize,
}

impl<T: Translator, S: Service> Rehearsal<T, S> {
    pub fn new(bench: Bench<T>, service: S) -> Self {
        let mut rehearsal = Self {
            bench,
            service,
            wire: VecDeque::new(),
            asked: 0,
            told: 0,
        };
        rehearsal.carry();
        rehearsal
    }

    pub const fn bench(&self) -> &Bench<T> {
        &self.bench
    }

    fn carry(&mut self) {
        assert_eq!(
            self.bench.refused,
            Vec::<String>::new(),
            "messages the manifest doesn't list"
        );
        for message in self.bench.written.iter().skip(self.asked) {
            self.wire.extend(self.service.hears(message));
        }
        self.asked = self.bench.written.len();
    }

    fn say(&mut self, input: Input) {
        self.bench.handle(input);
        self.carry();
    }

    fn told(&mut self) -> Option<Event> {
        while let Some(output) = self.bench.outputs.get(self.told) {
            self.told += 1;
            if let Some(event) = event(output) {
                return Some(event);
            }
        }
        None
    }

    fn step(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.told() {
                return Some(event);
            }
            let message = self.wire.pop_front()?;
            self.bench.line(&message);
            self.carry();
        }
    }

    pub fn started(&mut self) -> bool {
        while !self
            .bench
            .outputs
            .iter()
            .any(|output| matches!(output, Output::Started(_)))
        {
            let Some(message) = self.wire.pop_front() else {
                return false;
            };
            self.bench.line(&message);
            self.carry();
        }
        true
    }
}

fn event(output: &Output) -> Option<Event> {
    match output {
        Output::Heard(piece) => Some(Event::Heard {
            turn: piece.turn,
            text: piece.text.clone(),
            last: piece.last,
        }),
        Output::Answer(piece) => Some(Event::Answer {
            answer: piece.answer,
            text: piece.text.clone(),
            last: piece.last,
        }),
        Output::Audio(sound) => Some(Event::Audio {
            answer: sound.answer,
            pcm: sound.pcm.clone(),
        }),
        Output::Proposed(proposed) => Some(Event::Proposed {
            action: proposed.action.clone(),
            turn: proposed.turn,
        }),
        Output::Reasoning(piece) => Some(Event::Thought {
            text: piece.text.clone(),
            last: piece.last,
        }),
        Output::Work(work) => Some(Event::Work {
            id: work.id.clone(),
            running: work.state == WorkState::Started,
        }),
        Output::Ended(outcome) => Some(Event::Ended {
            failed: matches!(outcome, Outcome::Failed(_)),
        }),
        Output::Write(_)
        | Output::CloseInput
        | Output::Started(_)
        | Output::Reference(_)
        | Output::Called(_)
        | Output::UsedTool(_)
        | Output::Usage(_)
        | Output::Account(_)
        | Output::Models(_)
        | Output::Question(_) => None,
    }
}

impl<T: Translator, S: Service> Talk for Rehearsal<T, S> {
    fn text(&mut self, words: &str) -> impl Future<Output = ()> {
        self.say(Input::Text(words.to_owned()));
        ready(())
    }

    fn audio(&mut self, pcm: Vec<u8>) -> impl Future<Output = ()> {
        self.say(Input::Audio(pcm));
        ready(())
    }

    fn interrupt(&mut self) -> impl Future<Output = ()> {
        self.say(Input::Interrupt);
        ready(())
    }

    fn stop(&mut self) -> impl Future<Output = ()> {
        self.say(Input::Stop);
        ready(())
    }

    fn lose_connection(&mut self) -> impl Future<Output = ()> {
        self.wire.clear();
        self.say(Input::Exited(None));
        ready(())
    }

    fn next(&mut self) -> impl Future<Output = Option<Event>> {
        ready(self.step())
    }
}

#[derive(Debug)]
pub struct Rehearsed<F> {
    pub actions: Vec<String>,
    pub typed: bool,
    pub opens: bool,
    pub thinks: bool,
    pub open: F,
}

impl<T: Translator, S: Service, F: Fn(Operation) -> Rehearsal<T, S>> Agent for Rehearsed<F> {
    type Talk = Rehearsal<T, S>;

    fn open(&self, offered: &[String]) -> impl Future<Output = Rehearsal<T, S>> {
        let mut talk = (self.open)(Operation::Conversation(Conversation {
            instructions: "Answer from the passage.".to_owned(),
            context: crate::checks::PASSAGE.to_owned(),
            language: "en".to_owned(),
            model: None,
            voice: None,
            offer: None,
            actions: offered.to_vec(),
            functions: Vec::new(),
            tools: Tools {
                server: "wordperch".into(),
                url: String::new(),
                token: String::new(),
                names: Vec::new(),
            },
            work: String::new(),
            earlier: Vec::new(),
        }));
        assert!(talk.started(), "the conversation starts");
        ready(talk)
    }

    fn actions(&self) -> Vec<String> {
        self.actions.clone()
    }

    fn typed(&self) -> bool {
        self.typed
    }

    fn opens(&self) -> bool {
        self.opens
    }

    fn thinks(&self) -> bool {
        self.thinks
    }
}

pub fn rehearse<T: Translator, S: Service + Default>(
    spec: &VoiceSpec,
) -> Rehearsed<impl Fn(Operation) -> Rehearsal<T, S> + use<T, S>> {
    let protocol = spec.protocol.clone();
    Rehearsed {
        actions: spec.actions.clone(),
        typed: spec.typed,
        opens: spec.opens,
        thinks: spec.thinking.is_some_and(Thinking::has_words),
        open: move |operation| Rehearsal::new(Bench::with(protocol.clone(), String::new(), operation), S::default()),
    }
}

pub fn now<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    for _ in 0..1_000 {
        match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(done) => return done,
            Poll::Pending => {}
        }
    }
    unreachable!("a rehearsal never waits")
}

#[doc(hidden)]
pub fn declared(json: &str) -> VoiceSpec {
    let (manifest, report) = crate::manifest::check(json);
    assert_eq!(report.problems, Vec::<String>::new(), "plugin.json is refused");
    let voice = manifest.and_then(|manifest| manifest.voice);
    assert!(voice.is_some(), "plugin.json has no voice section");
    voice.unwrap_or_else(|| unreachable!("the voice section was just checked"))
}

#[macro_export]
macro_rules! voice_agent_contract {
    ($translator:ty, $service:ty, $manifest:expr) => {
        mod voice_agent_contract {
            use super::*;

            fn agent() -> impl $crate::checks::Agent {
                $crate::rehearsal::rehearse::<$translator, $service>(&$crate::rehearsal::declared($manifest))
            }

            $crate::voice_agent_checks!(::std::future::ready(agent()), $crate::rehearsal::now);
        }
    };
}
