mod answer;
mod listening;
mod pace;
mod socket;
mod starting;
mod talk;

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use wordperch_agents::process::ContainerProcess;
use wordperch_harness_api::{
    Allowance, Failure, Fault, Guard, Harness, Input, Launch, Loaded, Model, Operation, OperationKind, Outcome, Output,
    Problem, Seen, Session,
};
use wordperch_voice_api::{Line, VoiceFormat};
use zeroize::Zeroizing;

use crate::lines::{Lines, Stop};
pub use answer::{Answer, Listener, Quiet, account, answer, listed};
pub use listening::Listening;
use starting::Watch;
pub use starting::{Settling, described};
pub use talk::{Opening, Talk};
pub use wordperch_providers_api::why::{form, supply, warn_of_the_image, why};

pub const MOST_LINE: usize = 1 << 20;
const WAITING: usize = 64;
const EXIT: Duration = Duration::from_secs(5);
const SHORTEST_SECRET: usize = 12;

#[derive(Debug)]
enum Heard {
    Line(String),
    TooMuch,
    Lost(Failure),
}

pub struct Program {
    pub process: Arc<ContainerProcess>,
    pub secrets: Vec<Zeroizing<String>>,
    pub version: String,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program").finish_non_exhaustive()
    }
}

enum Pipe {
    Program(Program),
    Socket(Option<mpsc::Sender<String>>),
}

impl Pipe {
    fn shows_secret(&self, line: &str) -> bool {
        match self {
            Self::Program(program) => program.secrets.iter().any(|secret| shows(line, secret)),
            Self::Socket(_) => false,
        }
    }

    async fn write(&self, text: &str) {
        match self {
            Self::Program(program) => drop(program.process.write(text.as_bytes()).await),
            Self::Socket(None) => {}
            Self::Socket(Some(out)) => {
                for message in text.lines() {
                    drop(out.send(message.to_owned()).await);
                }
            }
        }
    }

    async fn close_input(&mut self) {
        match self {
            Self::Program(program) => program.process.close_input().await,
            Self::Socket(out) => *out = None,
        }
    }

    async fn exited(&self) -> Option<i32> {
        match self {
            Self::Program(program) => {
                let code = program.process.wait_for(EXIT).await;
                code.and_then(|code| i32::try_from(code).ok())
            }
            Self::Socket(_) => None,
        }
    }
}

pub struct Running {
    pipe: Pipe,
    session: Box<dyn Session>,
    guard: Guard,
    lines: mpsc::Receiver<Heard>,
    watch: Option<Watch>,
    last: Option<String>,
    maker: Seen,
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
        let (launch, prompt) = match &operation {
            Operation::Task(task) => (loaded.spec.task.as_ref(), task.prompt.clone()),
            Operation::Conversation(_) => (loaded.spec.conversation.as_ref(), String::new()),
            Operation::Account => (loaded.spec.account.as_ref(), String::new()),
            Operation::Models(_) => (loaded.spec.listing(), String::new()),
        };
        let Some(Launch { protocol, .. }) = launch else {
            return Err(Failure::new(Problem::Unsupported, "has no command for this"));
        };
        let maker = Seen {
            frame: None,
            plugin: loaded.id.clone(),
            version: loaded.version.clone(),
            program: program.version.clone(),
        };
        drop(program.process.stderr());
        let (send, lines) = mpsc::channel(WAITING);
        tokio::spawn(pump(Arc::clone(&program.process), send));
        let guard = Guard::new(protocol.clone(), prompt);
        let guard = match &operation {
            Operation::Task(task) => guard
                .with_tools(&task.tools.url, &task.tools.token)
                .offering(&task.tools.server, &task.tools.names),
            Operation::Conversation(talk) => guard
                .with_tools(&talk.tools.url, &talk.tools.token)
                .with_functions(talk.functions.iter().map(|tool| tool.parameters.as_str())),
            Operation::Account | Operation::Models(_) => guard,
        };
        let terminal = loaded.spec.terminal.as_ref();
        let terminal = terminal.filter(|_| matches!(operation, Operation::Conversation(_)));
        let watch = terminal.map(|terminal| Watch::new(&loaded.id, terminal));
        let (mut running, outputs) = Self::begin(
            (loaded.harness.as_ref(), maker),
            guard,
            Pipe::Program(program),
            lines,
            operation,
        )
        .await?;
        running.watch = watch;
        Ok((running, outputs))
    }

    pub async fn dialled(
        format: &VoiceFormat,
        line: Box<dyn Line>,
        operation: Operation,
    ) -> Result<(Self, Vec<Output>), Failure> {
        let maker = Seen {
            plugin: format.plugin.clone(),
            version: format.version.clone(),
            ..Seen::default()
        };
        let (heard, lines) = mpsc::channel(WAITING);
        let (out, outgoing) = mpsc::channel(WAITING);
        tokio::spawn(socket::carry(line, outgoing, heard));
        let guard = Guard::new(format.spec.protocol.clone(), String::new());
        let guard = match &operation {
            Operation::Conversation(talk) => guard
                .with_tools(&talk.tools.url, &talk.tools.token)
                .with_functions(talk.functions.iter().map(|tool| tool.parameters.as_str())),
            Operation::Account | Operation::Models(_) | Operation::Task(_) => guard,
        };
        Self::begin(
            (format.harness.as_ref(), maker),
            guard,
            Pipe::Socket(Some(out)),
            lines,
            operation,
        )
        .await
    }

    async fn begin(
        (harness, maker): (&dyn Harness, Seen),
        guard: Guard,
        pipe: Pipe,
        lines: mpsc::Receiver<Heard>,
        operation: Operation,
    ) -> Result<(Self, Vec<Output>), Failure> {
        let (session, outputs) = harness.open(operation).await.map_err(fault)?;
        let mut running = Self {
            pipe,
            session,
            guard,
            lines,
            watch: None,
            last: None,
            maker,
            ended: false,
        };
        let outputs = running.carry_out(outputs).await;
        Ok((running, outputs))
    }

    fn settles(&mut self, settling: &Arc<Settling>) {
        if let Some(watch) = &mut self.watch {
            watch.settles(settling);
        }
    }

    pub const fn delivered(&self) -> bool {
        self.guard.delivered()
    }

    pub const fn ended(&self) -> bool {
        self.ended
    }

    pub fn allowance(&self) -> Option<Allowance> {
        self.session.allowance()
    }

    pub async fn heard(&mut self) -> Result<Input, Failure> {
        loop {
            let limit = self.watch.as_ref().and_then(Watch::limit);
            let heard = match limit {
                Some(limit) => tokio::time::timeout_at(limit, self.lines.recv()).await,
                None => Ok(self.lines.recv().await),
            };
            let line = match heard {
                Ok(Some(Heard::Line(line))) => match &mut self.watch {
                    Some(watch) => watch.sees(line),
                    None => Some(line),
                },
                Ok(Some(Heard::TooMuch)) => return Err(Failure::new(Problem::Failed, "wrote too much")),
                Ok(Some(Heard::Lost(failure))) => return Err(failure),
                Ok(None) => return Ok(Input::Exited(self.pipe.exited().await)),
                Err(_) => self.watch.as_mut().and_then(Watch::lasted),
            };
            if let Some(line) = line {
                return Ok(Input::Line(line));
            }
        }
    }

    pub async fn feed(&mut self, input: Input) -> Vec<Output> {
        if self.ended {
            return Vec::new();
        }
        let exited = matches!(input, Input::Exited(_));
        if let Input::Line(line) = &input {
            self.last = Some(line.clone());
            if self.pipe.shows_secret(line) {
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
        vec![Output::Ended(Outcome::Failed(self.saw(failure)))]
    }

    pub fn saw(&self, failure: Failure) -> Failure {
        let seen = || {
            Box::new(Seen {
                frame: self.last.as_deref().map(form),
                ..self.maker.clone()
            })
        };
        Failure {
            seen: Some(failure.seen.unwrap_or_else(seen)),
            ..failure
        }
    }

    async fn write(&mut self, text: &str) -> bool {
        let Some(text) = self.guard.allowed(text) else {
            return false;
        };
        if let Some(watch) = &mut self.watch {
            if let Some(pause) = watch.pause_before(&text) {
                tokio::time::sleep(pause).await;
            }
            watch.wrote(&text);
        }
        self.pipe.write(&text).await;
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
                Output::CloseInput => self.pipe.close_input().await,
                Output::Ended(Outcome::Failed(failure)) => kept.extend(self.end(failure)),
                Output::Ended(Outcome::Finished(_)) => {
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
                | Output::Called { .. }
                | Output::Work { .. }
                | Output::UsedTool(_)
                | Output::Usage(_)
                | Output::Account(_)
                | Output::Models(_)
                | Output::Question(_) => kept.push(output),
            }
        }
        kept
    }
}

fn shows(line: &str, secret: &str) -> bool {
    secret.len() >= SHORTEST_SECRET && line.contains(secret)
}

pub async fn models(loaded: &Loaded, kept: String) -> Vec<Model> {
    if !loaded.support.operations.contains(&OperationKind::Models) {
        return Vec::new();
    }
    let Ok((_, outputs)) = loaded.harness.open(Operation::Models(Some(kept))).await else {
        return Vec::new();
    };
    let listed = outputs.into_iter().find_map(|output| {
        if let Output::Models(models) = output {
            Some(models)
        } else {
            None
        }
    });
    listed.unwrap_or_default()
}
