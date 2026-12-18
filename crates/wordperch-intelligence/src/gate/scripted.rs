//! A provider that sends nothing anywhere: it plays a script onto the call's task and receipt, for tests of the gate
//! and of whatever runs calls through it. No account, network or agent program is involved.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use wordperch_accounts::{Error, Result};

use super::{Outcome, Provider, Receipt, Reply, Request};
use crate::tasks::model::ToolCall;

/// One thing the script does while it "answers".
#[derive(Debug, Clone)]
pub enum Beat {
    /// Words of the answer.
    Text(String),
    /// Thinking, raw or a summary.
    Reasoning { text: String, summary: bool },
    /// A tool call, in whatever state.
    Tool(ToolCall),
    /// The provider's own id for the request.
    Reference(String),
    /// A pause, so a test can stop the call part-way.
    Wait(Duration),
}

/// How the script ends.
#[derive(Debug, Clone)]
pub enum Ending {
    /// Answers with the text it streamed, reporting `usage`'s outcome.
    Answer(Outcome),
    /// Fails with `reason`, settling the receipt with `outcome` first.
    Fail { reason: &'static str, outcome: Outcome },
}

/// A scripted provider.
#[derive(Debug)]
pub struct Scripted {
    /// Whether it reaches the point of sending; a script that refuses before it never calls [`Receipt::sending`].
    pub sends: bool,
    pub beats: Vec<Beat>,
    pub ending: Ending,
    /// The requests it was asked to run, in order.
    pub asked: Mutex<Vec<Request>>,
}

impl Scripted {
    /// A provider that sends, streams `text` and answers with it.
    pub fn answering(text: &str) -> Self {
        Self {
            sends: true,
            beats: vec![Beat::Text(text.to_owned())],
            ending: Ending::Answer(Outcome::Finished(super::Usage::default())),
            asked: Mutex::new(Vec::new()),
        }
    }

    /// A provider that ends with `reason` after `beats`.
    pub fn failing(beats: Vec<Beat>, reason: &'static str, outcome: Outcome) -> Self {
        Self {
            sends: true,
            beats,
            ending: Ending::Fail { reason, outcome },
            asked: Mutex::new(Vec::new()),
        }
    }

    async fn play(&self, request: &Request, receipt: &dyn Receipt) -> Result<Reply> {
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
                Beat::Tool(call) => task.tool(call.clone()),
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
        receipt: &'a dyn Receipt,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>> {
        Box::pin(self.play(request, receipt))
    }
}
