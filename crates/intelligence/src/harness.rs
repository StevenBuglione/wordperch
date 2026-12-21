use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::Instant;
use wordperch_agents::process::ContainerProcess;
use wordperch_harness_api::{
    Failure, Fault, Guard, Input, Loaded, Operation, Outcome, Output, Problem, Session, Task, Usage,
};
use zeroize::Zeroizing;

use crate::providers::lines::{Lines, Stop};

pub const MOST_LINE: usize = 1 << 20;
pub const MOST_OUTPUT: usize = 4 << 20;
const WAITING: usize = 64;
const EXIT: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(200);
const SHORTEST_SECRET: usize = 12;

#[derive(Debug)]
enum Heard {
    Line(String),
    TooMuch,
}

pub struct Program {
    pub process: Arc<ContainerProcess>,
    pub secrets: Vec<Zeroizing<String>>,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program").finish_non_exhaustive()
    }
}

pub struct Running {
    program: Program,
    session: Box<dyn Session>,
    guard: Guard,
    lines: mpsc::Receiver<Heard>,
    ended: bool,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running")
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

fn fault(fault: Fault) -> Failure {
    let problem = match fault {
        Fault::Unloaded => Problem::Unavailable,
        Fault::Stopped | Fault::TooSlow | Fault::TooMuch | Fault::Ended => Problem::Failed,
    };
    Failure::new(problem, fault.to_string())
}

async fn pump(process: Arc<ContainerProcess>, heard: mpsc::Sender<Heard>) {
    let Some(out) = process.stdout() else { return };
    let mut lines = Lines::bounded(out, MOST_LINE);
    loop {
        let next = match lines.next().await {
            Ok(Some(line)) => Heard::Line(line),
            Err(Stop::TooLong) => Heard::TooMuch,
            Ok(None) | Err(Stop::Broken) => return,
        };
        let last = matches!(next, Heard::TooMuch);
        if heard.send(next).await.is_err() || last {
            return;
        }
    }
}

impl Running {
    pub async fn start(
        loaded: &Loaded,
        program: Program,
        operation: Operation,
    ) -> Result<(Self, Vec<Output>), Failure> {
        let prompt = match &operation {
            Operation::Task(task) => task.prompt.clone(),
            Operation::Account | Operation::Models(_) | Operation::Conversation(_) => String::new(),
        };
        drop(program.process.stderr());
        let (send, lines) = mpsc::channel(WAITING);
        tokio::spawn(pump(Arc::clone(&program.process), send));
        let (session, outputs) = loaded.harness.open(operation).await.map_err(fault)?;
        let mut running = Self {
            program,
            session,
            guard: Guard::new(loaded.protocol.clone(), prompt),
            lines,
            ended: false,
        };
        let outputs = running.carry_out(outputs).await;
        Ok((running, outputs))
    }

    pub async fn heard(&mut self) -> Result<Input, Failure> {
        match self.lines.recv().await {
            Some(Heard::Line(line)) => Ok(Input::Line(line)),
            Some(Heard::TooMuch) => Err(Failure::new(Problem::Failed, "wrote too much")),
            None => {
                let code = self.program.process.wait_for(EXIT).await;
                Ok(Input::Exited(code.and_then(|code| i32::try_from(code).ok())))
            }
        }
    }

    pub async fn feed(&mut self, input: Input) -> Vec<Output> {
        if self.ended {
            return Vec::new();
        }
        let exited = matches!(input, Input::Exited(_));
        if let Input::Line(line) = &input {
            if self.program.secrets.iter().any(|secret| shows(line, secret)) {
                return self.end(Failure::new(Problem::NotAllowed, "showed a saved sign-in"));
            }
            self.guard.heard(line);
        }
        match self.session.handle(input).await {
            Ok(outputs) => {
                let mut outputs = self.carry_out(outputs).await;
                if exited && !self.ended {
                    outputs.extend(self.end(Failure::new(Problem::Failed, "ended without an answer")));
                }
                outputs
            }
            Err(Fault::Ended) => self.end(Failure::new(Problem::Failed, "ended without an answer")),
            Err(broken) => self.end(fault(broken)),
        }
    }

    fn end(&mut self, failure: Failure) -> Vec<Output> {
        self.ended = true;
        vec![Output::Ended(Outcome::Failed(failure))]
    }

    async fn write(&mut self, text: &str) -> bool {
        let Some(text) = self.guard.allowed(text) else {
            return false;
        };
        drop(self.program.process.write(text.as_bytes()).await);
        true
    }

    async fn carry_out(&mut self, outputs: Vec<Output>) -> Vec<Output> {
        let mut kept = Vec::new();
        for output in outputs {
            match output {
                Output::Write(text) if !self.write(&text).await => {
                    let why = "was sent a message its plugin doesn't list";
                    kept.extend(self.end(Failure::new(Problem::NotAllowed, why)));
                    return kept;
                }
                Output::Write(_) => {}
                Output::CloseInput => self.program.process.close_input().await,
                Output::Ended(_) => {
                    self.ended = true;
                    kept.push(output);
                }
                Output::Started(_)
                | Output::Reference(_)
                | Output::Answer { .. }
                | Output::Reasoning { .. }
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::ToolCall { .. }
                | Output::Usage(_)
                | Output::Account(_)
                | Output::Models(_) => kept.push(output),
            }
        }
        kept
    }
}

fn shows(line: &str, secret: &str) -> bool {
    secret.len() >= SHORTEST_SECRET && line.contains(secret)
}

pub trait Listener: Send + Sync {
    fn answer(&self, _text: &str) {}
    fn reasoning(&self, _text: &str, _last: bool) {}
    fn reference(&self, _id: &str) {}
    fn stopped(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub usage: Usage,
}

pub async fn answer(
    loaded: &Loaded,
    program: Program,
    task: Task,
    limit: Duration,
    listener: &dyn Listener,
) -> Result<Answer, Failure> {
    let until = Instant::now() + limit;
    let (mut running, mut outputs) = Running::start(loaded, program, Operation::Task(task)).await?;
    let mut usage = Usage::default();
    let mut size = 0usize;
    loop {
        for output in outputs {
            match output {
                Output::Ended(Outcome::Finished(text)) => return Ok(Answer { text, usage }),
                Output::Ended(Outcome::Failed(failure)) => return Err(failure),
                Output::Answer { text, .. } => listener.answer(&text),
                Output::Reasoning { text, last } => listener.reasoning(&text, last),
                Output::Reference(id) => listener.reference(&id),
                Output::Usage(counted) => usage = counted,
                Output::ToolCall { .. } => {
                    return Err(Failure::new(
                        Problem::NotAllowed,
                        "asked for a tool this task doesn't allow",
                    ));
                }
                Output::Write(_)
                | Output::CloseInput
                | Output::Started(_)
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::Account(_)
                | Output::Models(_) => {}
            }
        }
        let input = next(&mut running, until, listener).await?;
        if let Input::Line(line) = &input {
            size = size.saturating_add(line.len());
            if size > MOST_OUTPUT {
                return Err(Failure::new(Problem::Failed, "wrote too much"));
            }
        }
        outputs = running.feed(input).await;
    }
}

async fn next(running: &mut Running, until: Instant, listener: &dyn Listener) -> Result<Input, Failure> {
    loop {
        if listener.stopped() {
            running.feed(Input::Stop).await;
            return Err(Failure::new(Problem::Cancelled, "was stopped"));
        }
        if Instant::now() >= until {
            return Err(Failure::new(Problem::OutcomeUnknown, "did not answer in time"));
        }
        let look = until.min(Instant::now() + LOOK);
        if let Ok(heard) = tokio::time::timeout_at(look, running.heard()).await {
            return heard;
        }
    }
}
