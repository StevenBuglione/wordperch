use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use wordperch_harness_api::{Conversation, Failure, Input, Loaded, Operation, Outcome, Output, Problem};

use super::{Program, Running};

const WORDS: usize = 64;
const ANSWERS: usize = 512;

pub struct Talk {
    say: mpsc::Sender<Input>,
    running: JoinHandle<()>,
    patience: Duration,
}

impl std::fmt::Debug for Talk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Talk").finish_non_exhaustive()
    }
}

impl Talk {
    pub async fn open(
        loaded: &Loaded,
        program: Program,
        talk: Conversation,
        patience: Duration,
    ) -> Result<(Self, mpsc::Receiver<Output>), Failure> {
        let opening = opened(loaded, program, talk);
        let late = || Failure::new(Problem::OutcomeUnknown, "did not start the conversation in time");
        let running = tokio::time::timeout(patience, opening)
            .await
            .unwrap_or_else(|_| Err(late()))?;
        let (say, said) = mpsc::channel(WORDS);
        let (tell, told) = mpsc::channel(ANSWERS);
        let running = tokio::spawn(carry(running, said, tell));
        Ok((Self { say, running, patience }, told))
    }

    pub async fn say(&self, input: Input) {
        drop(self.say.send(input).await);
    }

    pub async fn close(self) {
        self.say(Input::Stop).await;
        let stop = self.running.abort_handle();
        if tokio::time::timeout(self.patience, self.running).await.is_err() {
            stop.abort();
        }
    }
}

async fn opened(loaded: &Loaded, program: Program, talk: Conversation) -> Result<Running, Failure> {
    let (mut running, mut outputs) = Running::start(loaded, program, Operation::Conversation(talk)).await?;
    loop {
        for output in outputs {
            match output {
                Output::Started(_) => return Ok(running),
                Output::Ended(Outcome::Failed(failure)) => return Err(failure),
                Output::Ended(Outcome::Finished(_)) => {
                    return Err(Failure::new(Problem::Failed, "ended before the conversation"));
                }
                Output::Write(_)
                | Output::CloseInput
                | Output::Reference(_)
                | Output::Answer { .. }
                | Output::Reasoning { .. }
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::ToolCall { .. }
                | Output::Usage(_)
                | Output::Account(_)
                | Output::Models(_) => {}
            }
        }
        let input = running.heard().await?;
        outputs = running.feed(input).await;
    }
}

async fn carry(mut running: Running, mut said: mpsc::Receiver<Input>, tell: mpsc::Sender<Output>) {
    let mut listening = true;
    while !running.ended() {
        let input = tokio::select! {
            input = said.recv(), if listening => {
                listening = input.as_ref().is_some_and(|input| *input != Input::Stop);
                Ok(input.unwrap_or(Input::Stop))
            }
            heard = running.heard() => heard,
        };
        let outputs = match input {
            Ok(input) => running.feed(input).await,
            Err(failure) => vec![Output::Ended(Outcome::Failed(failure))],
        };
        for output in outputs {
            let last = matches!(output, Output::Ended(_));
            drop(tell.try_send(output));
            if last {
                return;
            }
        }
    }
}
