use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use wordperch_store::{Error, Result};

use super::{Outcome, Provider, Receipt, Reply, Request};
use crate::tasks::model::ToolCall;

#[derive(Debug, Clone)]
pub enum Beat {
    Text(String),
    Reasoning { text: String, summary: bool },
    Tool(ToolCall),
    Reference(String),
    Wait(Duration),
}

#[derive(Debug, Clone)]
pub enum Ending {
    Answer(Outcome),
    Fail { reason: &'static str, outcome: Outcome },
}

#[derive(Debug)]
pub struct Scripted {
    pub sends: bool,
    pub beats: Vec<Beat>,
    pub ending: Ending,
    pub asked: Mutex<Vec<Request>>,
}

impl Scripted {
    pub fn answering(text: &str) -> Self {
        Self {
            sends: true,
            beats: vec![Beat::Text(text.to_owned())],
            ending: Ending::Answer(Outcome::Finished(super::Usage::default())),
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn failing(beats: Vec<Beat>, reason: &'static str, outcome: Outcome) -> Self {
        Self {
            sends: true,
            beats,
            ending: Ending::Fail { reason, outcome },
            asked: Mutex::new(Vec::new()),
        }
    }

    async fn play(
        &self,
        request: &Request,
        receipt: &dyn Receipt<wordperch_store::Sqlite, crate::Intelligence>,
    ) -> Result<Reply> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        if self.sends {
            receipt.sending().await?;
        }
        let task = receipt.task();
        let mut text = String::new();
        for beat in &self.beats {
            match beat {
                Beat::Text(delta) => {
                    text.push_str(delta);
                    task.text(delta);
                }
                Beat::Reasoning { text, summary } => task.reasoning(text, *summary),
                Beat::Tool(call) => drop(task.tool(call.clone())),
                Beat::Reference(id) => receipt.reference(id),
                Beat::Wait(pause) => tokio::time::sleep(*pause).await,
            }
        }
        match &self.ending {
            Ending::Answer(outcome) => {
                receipt.settle(outcome.clone());
                Ok(Reply { text })
            }
            Ending::Fail { reason, outcome } => {
                receipt.settle(outcome.clone());
                Err(Error::Failure(reason))
            }
        }
    }
}

impl Provider for Scripted {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        request: &'a Request,
        receipt: &'a dyn Receipt<wordperch_store::Sqlite, crate::Intelligence>,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>> {
        Box::pin(self.play(request, receipt))
    }
}
