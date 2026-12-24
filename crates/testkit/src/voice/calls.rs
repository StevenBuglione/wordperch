use std::sync::Arc;
use std::time::Duration;

use wordperch_harness_api::{Conversation, Input, Outcome, Output, WorkState};
use wordperch_voice_api::checks::{Agent, Event, PASSAGE, Talk};
use wordperch_voice_api::{Behind, LiveTool, LiveTools, Talking, Unmet, VoiceAgent};

const QUIET: Duration = Duration::from_millis(150);

#[derive(Debug)]
pub struct NoScreen;

impl LiveTools for NoScreen {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }

    fn call(&self, _name: &str, _arguments: &str) -> Result<String, Unmet> {
        Ok(String::new())
    }

    fn opened(&self, _chapter: i64) {}
}

pub struct Calls {
    pub agent: Arc<dyn VoiceAgent>,
    pub reader: &'static str,
    pub cut: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calls")
            .field("agent", &self.agent)
            .finish_non_exhaustive()
    }
}

pub struct Call {
    talking: Option<Box<dyn Talking>>,
    cut: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Call")
            .field("talking", &self.talking)
            .finish_non_exhaustive()
    }
}

pub fn run<T>(future: impl Future<Output = T>) -> T {
    let built = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build();
    match built {
        Ok(runtime) => runtime.block_on(future),
        Err(error) => unreachable!("a runtime starts: {error}"),
    }
}

impl Agent for Calls {
    type Talk = Call;

    async fn open(&self, offered: &[String]) -> Call {
        let talk = Conversation {
            instructions: "Answer from the passage.".to_owned(),
            context: PASSAGE.to_owned(),
            language: "en".to_owned(),
            actions: offered.to_vec(),
            functions: Vec::new(),
            ..Conversation::default()
        };
        let behind = self.agent.abilities().hands_off.then(|| Behind {
            book: None,
            thread: None,
            id: "a-call".to_owned(),
            tools: Arc::new(NoScreen),
        });
        let opened = self.agent.open(self.reader, talk, behind).await;
        assert!(opened.is_ok(), "the conversation starts: {opened:?}");
        Call {
            talking: opened.ok(),
            cut: Arc::clone(&self.cut),
        }
    }

    fn actions(&self) -> Vec<String> {
        self.agent.abilities().actions.clone()
    }

    fn opens(&self) -> bool {
        self.agent.abilities().opens
    }

    fn typed(&self) -> bool {
        self.agent.abilities().typed
    }

    fn thinks(&self) -> bool {
        self.agent.abilities().thinking.has_words()
    }
}

impl Call {
    async fn say(&mut self, input: Input) {
        if let Some(talking) = &mut self.talking {
            talking.say(input).await;
        }
    }
}

fn event(output: Output) -> Option<Event> {
    match output {
        Output::Heard { turn, text, last } => Some(Event::Heard { turn, text, last }),
        Output::Answer { answer, text, last } => Some(Event::Answer { answer, text, last }),
        Output::Audio { answer, pcm } => Some(Event::Audio { answer, pcm }),
        Output::Proposed { action, turn } => Some(Event::Proposed { action, turn }),
        Output::Reasoning { text, last } => Some(Event::Thought { text, last }),
        Output::Work { id, state } => Some(Event::Work {
            id,
            running: state == WorkState::Started,
        }),
        Output::Ended(outcome) => Some(Event::Ended {
            failed: matches!(outcome, Outcome::Failed(_)),
        }),
        Output::Write(_)
        | Output::CloseInput
        | Output::Started(_)
        | Output::Reference(_)
        | Output::Called { .. }
        | Output::UsedTool(_)
        | Output::Usage(_)
        | Output::Account(_)
        | Output::Models(_)
        | Output::Question(_) => None,
    }
}

impl Talk for Call {
    async fn text(&mut self, words: &str) {
        self.say(Input::Text(words.to_owned())).await;
    }

    async fn audio(&mut self, pcm: Vec<u8>) {
        self.say(Input::Audio(pcm)).await;
    }

    async fn interrupt(&mut self) {
        self.say(Input::Interrupt).await;
    }

    async fn stop(&mut self) {
        self.say(Input::Stop).await;
    }

    async fn lose_connection(&mut self) {
        (self.cut)();
        self.say(Input::Audio(vec![0; 2])).await;
    }

    async fn next(&mut self) -> Option<Event> {
        let talking = self.talking.as_mut()?;
        loop {
            let output = tokio::time::timeout(QUIET, talking.heard()).await.ok()??;
            if let Some(event) = event(output) {
                return Some(event);
            }
        }
    }
}
