use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use wordperch_harness_api::{Conversation, Failure, Input, Loaded, Operation, Outcome, Output, Problem};
use wordperch_voice_api::{Line, VoiceFormat};

use super::{Program, Running, Settling};
use wordperch_providers_api::why::note;

const WORDS: usize = 64;
const ANSWERS: usize = 32;
const MOST_PENDING: usize = 512;

enum Told {
    Output(Output),
    Stopped,
}

pub struct Talk {
    say: mpsc::Sender<Input>,
    told: mpsc::Receiver<Told>,
    stopping: usize,
    running: JoinHandle<()>,
    patience: Duration,
    reply: Option<String>,
}

impl std::fmt::Debug for Talk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Talk").finish_non_exhaustive()
    }
}

pub struct Opening<'a> {
    pub patience: Duration,
    pub question: &'a (dyn Fn(bool) + Send + Sync),
    pub settling: Arc<Settling>,
}

impl std::fmt::Debug for Opening<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opening").finish_non_exhaustive()
    }
}

type Began = Result<(Running, Vec<Output>), Failure>;

impl Talk {
    pub async fn open(
        loaded: &Loaded,
        program: Program,
        talk: Conversation,
        patience: Duration,
    ) -> Result<Self, Failure> {
        let beginning = Running::start(loaded, program, Operation::Conversation(talk));
        Self::began(beginning, patience, &|_| {}).await
    }

    pub async fn answering(
        loaded: &Loaded,
        program: Program,
        talk: Conversation,
        opening: Opening<'_>,
    ) -> Result<Self, Failure> {
        let beginning = async {
            let operation = Operation::Conversation(talk);
            let (mut running, outputs) = Running::start(loaded, program, operation).await?;
            running.settles(&opening.settling);
            Ok((running, outputs))
        };
        Self::began(beginning, opening.patience, opening.question).await
    }

    pub async fn over(
        format: &VoiceFormat,
        line: impl Future<Output = Result<Box<dyn Line>, Failure>>,
        talk: Conversation,
        patience: Duration,
    ) -> Result<Self, Failure> {
        let beginning = async {
            let operation = Operation::Conversation(talk);
            Running::dialled(format, line.await?, operation).await
        };
        Self::began(beginning, patience, &|_| {}).await
    }

    async fn began(
        beginning: impl Future<Output = Began>,
        patience: Duration,
        question: &(dyn Fn(bool) + Send + Sync),
    ) -> Result<Self, Failure> {
        let late = || Failure::new(Problem::OutcomeUnknown, "did not start the conversation in time");
        let (running, reply) = tokio::time::timeout(patience, async { opened(beginning.await?, question).await })
            .await
            .unwrap_or_else(|_| Err(late()))
            .inspect_err(note)?;
        let (say, said) = mpsc::channel(WORDS);
        let (tell, told) = mpsc::channel(ANSWERS);
        let running = tokio::spawn(carry(running, said, tell));
        Ok(Self {
            say,
            told,
            stopping: 0,
            running,
            patience,
            reply,
        })
    }

    pub fn reply(&self) -> Option<&str> {
        self.reply.as_deref()
    }

    pub async fn say(&mut self, input: Input) {
        self.stopping += usize::from(input == Input::Interrupt);
        drop(self.say.send(input).await);
    }

    pub async fn heard(&mut self) -> Option<Output> {
        loop {
            match self.told.recv().await? {
                Told::Stopped => self.stopping = self.stopping.saturating_sub(1),
                Told::Output(output) if self.stopping > 0 && answers(&output) => {}
                Told::Output(output) => return Some(output),
            }
        }
    }

    pub async fn close(mut self) {
        self.say(Input::Stop).await;
        drop(self.told);
        let stop = self.running.abort_handle();
        if tokio::time::timeout(self.patience, self.running).await.is_err() {
            stop.abort();
        }
    }
}

const fn answers(output: &Output) -> bool {
    matches!(
        output,
        Output::Answer { .. } | Output::Audio { .. } | Output::Called { .. } | Output::Reasoning { .. }
    )
}

async fn opened(
    (mut running, mut outputs): (Running, Vec<Output>),
    question: &(dyn Fn(bool) + Send + Sync),
) -> Result<(Running, Option<String>), Failure> {
    loop {
        for output in outputs {
            match output {
                Output::Started(reply) => return Ok((running, reply)),
                Output::Ended(Outcome::Failed(failure)) => return Err(failure),
                Output::Ended(Outcome::Finished(_)) => {
                    return Err(running.saw(Failure::new(Problem::Failed, "ended before the conversation")));
                }
                Output::Question(passed) => question(passed),
                Output::Write(_)
                | Output::CloseInput
                | Output::Reference(_)
                | Output::Answer { .. }
                | Output::Reasoning { .. }
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::Called { .. }
                | Output::Work { .. }
                | Output::UsedTool(_)
                | Output::Usage(_)
                | Output::Account(_)
                | Output::Models(_) => {}
            }
        }
        let input = running.heard().await.map_err(|failure| running.saw(failure))?;
        outputs = running.feed(input).await;
    }
}

async fn carry(mut running: Running, mut said: mpsc::Receiver<Input>, tell: mpsc::Sender<Told>) {
    let mut listening = true;
    let mut pending: VecDeque<Told> = VecDeque::new();
    while !running.ended() {
        let input = tokio::select! {
            biased;
            input = said.recv(), if listening => {
                let input = input.unwrap_or(Input::Stop);
                listening = input != Input::Stop;
                Ok(input)
            }
            room = tell.reserve(), if !pending.is_empty() => {
                match (room, pending.pop_front()) {
                    (Ok(room), Some(output)) => room.send(output),
                    (Ok(_), None) => {}
                    (Err(_), _) => pending.clear(),
                }
                continue;
            }
            heard = running.heard(), if pending.len() < MOST_PENDING => heard,
        };
        if input == Ok(Input::Interrupt) {
            pending.retain(|told| !matches!(told, Told::Output(output) if answers(output)));
            pending.push_back(Told::Stopped);
        }
        match input {
            Ok(input) => pending.extend(running.feed(input).await.into_iter().map(Told::Output)),
            Err(failure) => {
                pending.push_back(Told::Output(Output::Ended(Outcome::Failed(running.saw(failure)))));
                break;
            }
        }
    }
    for output in pending {
        if tell.send(output).await.is_err() {
            return;
        }
    }
}
