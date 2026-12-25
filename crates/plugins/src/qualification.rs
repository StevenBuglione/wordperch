use std::collections::BTreeSet;
use std::time::Duration;

use serde::Deserialize;
use wasmtime::component::Component;
use wordperch_harness_api::{AccountState, Conversation, Input, Operation, Outcome, Output, Task};

use crate::harness::{Bounds, Translator};

pub const MEDIA_TYPE: &str = "application/vnd.wordperch.plugin.scenarios.v1+json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    scenarios: Vec<Scenario>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    operation: Start,
    initial: Vec<Observation>,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Start {
    Account,
    Models,
    ModelCache(String),
    Task,
    Conversation,
}

impl Start {
    fn open(&self) -> Operation {
        match self {
            Self::Account => Operation::Account,
            Self::Models => Operation::Models(None),
            Self::ModelCache(cache) => Operation::Models(Some(cache.clone())),
            Self::Task => Operation::Task(Task {
                name: "explain".to_owned(),
                instructions: "Explain the passage.".to_owned(),
                prompt: "Jory keeps the key.".to_owned(),
                ..Task::default()
            }),
            Self::Conversation => Operation::Conversation(Conversation {
                instructions: "Answer from the passage.".to_owned(),
                context: "Jory keeps the key.".to_owned(),
                language: "en".to_owned(),
                ..Conversation::default()
            }),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    send: Send,
    expect: Vec<Observation>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
enum Send {
    Line(String),
    Text(String),
    Exited(i32),
    Sample,
    Interrupt,
    Stop,
}

impl Send {
    fn input(self) -> Input {
        match self {
            Self::Line(value) => Input::Line(value),
            Self::Text(text) => Input::Text(text),
            Self::Exited(code) => Input::Exited(Some(code)),
            Self::Sample => Input::Audio(vec![1, 0]),
            Self::Interrupt => Input::Interrupt,
            Self::Stop => Input::Stop,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Observation {
    Write(String),
    Close,
    Started,
    Answer(String),
    Audio(u32),
    Connected,
    SignedOut,
    Model(String),
    Finished,
    Failed,
}

impl Observation {
    fn sees(&self, actual: &Output) -> bool {
        match (self, actual) {
            (Self::Write(needle), Output::Write(value)) => !needle.is_empty() && value.contains(needle),
            (Self::Answer(needle), Output::Answer { text, .. }) => !needle.is_empty() && text == needle,
            (Self::Audio(index), Output::Audio { answer, .. }) => index == answer,
            (Self::Model(id), Output::Models(models)) => !id.is_empty() && models.iter().any(|model| model.id == *id),
            (Self::Close, Output::CloseInput)
            | (Self::Started, Output::Started(_))
            | (Self::Connected, Output::Account(AccountState::Connected))
            | (Self::SignedOut, Output::Account(AccountState::SignedOut))
            | (Self::Finished, Output::Ended(Outcome::Finished(_)))
            | (Self::Failed, Output::Ended(Outcome::Failed(_))) => true,
            _ => false,
        }
    }
}

fn compare(expected: &[Observation], outputs: &[Output]) -> Result<(), &'static str> {
    if expected.len() != outputs.len() || !expected.iter().zip(outputs).all(|(e, o)| e.sees(o)) {
        return Err("The program transcript no longer produces the expected events.");
    }
    Ok(())
}

impl Suite {
    fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 256 * 1024 {
            return Err("The scenario document is too large.");
        }
        let suite: Self = serde_json::from_slice(bytes).map_err(|_| "Unrecognized scenario format.")?;
        let mut names = BTreeSet::new();
        if !(1..=16).contains(&suite.scenarios.len())
            || !suite.scenarios.iter().all(|item| {
                (1..=64).contains(&item.name.len())
                    && item.name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    && names.insert(&item.name)
                    && item.steps.len() <= 64
                    && (!item.initial.is_empty() || item.steps.iter().any(|s| !s.expect.is_empty()))
            })
        {
            return Err("Use bounded, distinct scenarios with observable expectations.");
        }
        Ok(suite)
    }

    async fn run(self, translator: &Translator) -> Result<(), &'static str> {
        for item in self.scenarios {
            let (mut session, initial) = translator
                .begin(item.operation.open())
                .await
                .map_err(|_| "The scenario could not start.")?;
            compare(&item.initial, &initial)?;
            for step in item.steps {
                let outputs = session
                    .feed(step.send.input())
                    .await
                    .map_err(|_| "The translator stopped unexpectedly.")?;
                compare(&step.expect, &outputs)?;
            }
        }
        Ok(())
    }
}

pub async fn replay(component: Vec<u8>, scenarios: &[u8]) -> Result<(), &'static str> {
    let suite = Suite::parse(scenarios)?;
    let build = tokio::task::spawn_blocking(move || {
        let engine = crate::engine::ticking().ok()?;
        let abi = Component::new(&engine, component).ok()?;
        Translator::of(engine, &abi, Bounds::default()).ok()
    });
    let translator = build
        .await
        .ok()
        .flatten()
        .ok_or("Cannot compile the harness translator.")?;
    tokio::time::timeout(Duration::from_secs(12), suite.run(&translator))
        .await
        .map_err(|_| "Scenario time limit exceeded.")?
}
