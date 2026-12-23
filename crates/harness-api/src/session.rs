use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::{HarnessSpec, OwnerOnly, Supply, Terminal, VoiceName};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Account,
    Models,
    Task,
    Conversation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing a program can do"
)]
pub struct Support {
    pub revision: u32,
    pub operations: Vec<OperationKind>,
    pub tasks: Vec<String>,
    pub streaming: bool,
    pub reasoning: bool,
    pub chooses_model: bool,
    pub images: bool,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub media_type: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Tools {
    pub server: String,
    pub url: String,
    pub token: String,
    pub names: Vec<String>,
}

impl Debug for Tools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tools({})", self.server)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub instructions: String,
    pub prompt: String,
    pub images: Vec<Image>,
    pub schema: Option<String>,
    pub model: Option<String>,
    pub program_version: String,
    pub tools: Tools,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conversation {
    pub instructions: String,
    pub context: String,
    pub language: String,
    pub model: Option<String>,
    pub voice: Option<String>,
    pub offer: Option<String>,
    pub actions: Vec<String>,
    pub functions: Vec<VoiceFunction>,
    pub tools: Tools,
    pub work: String,
    pub earlier: Vec<EarlierMessage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    Reader,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlierMessage {
    pub speaker: Speaker,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoiceFunction {
    pub name: String,
    pub description: String,
    pub parameters: String,
    pub waits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Account,
    Models(Option<String>),
    Task(Task),
    Conversation(Conversation),
}

impl Operation {
    pub const fn kind(&self) -> OperationKind {
        match self {
            Self::Account => OperationKind::Account,
            Self::Models(_) => OperationKind::Models,
            Self::Task(_) => OperationKind::Task,
            Self::Conversation(_) => OperationKind::Conversation,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Line(String),
    Exited(Option<i32>),
    Audio(Vec<u8>),
    Text(String),
    Noticed(String),
    Returned { call: String, text: String },
    Interrupt,
    Stop,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub model: Option<String>,
    pub input_units: Option<u64>,
    pub output_units: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountState {
    SignedOut,
    Connected,
    OtherAccount,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub about: Option<String>,
    pub context: Option<u32>,
    pub reasoning: bool,
    pub images: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    SignedOut,
    Account,
    Cancelled,
    Unavailable,
    Failed,
    Unsupported,
    Credit,
    Quota,
    OutcomeUnknown,
    NotAllowed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub problem: Problem,
    pub detail: Option<String>,
}

impl Failure {
    pub fn new(problem: Problem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: Some(detail.into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkState {
    Started,
    Finished,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finished(String),
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Write(String),
    CloseInput,
    Started(Option<String>),
    Reference(String),
    Answer {
        answer: u32,
        text: String,
        last: bool,
    },
    Reasoning {
        text: String,
        last: bool,
    },
    Heard {
        turn: u32,
        text: String,
        last: bool,
    },
    Audio {
        answer: u32,
        pcm: Vec<u8>,
    },
    Proposed {
        action: String,
        turn: u32,
    },
    Called {
        answer: u32,
        call: String,
        name: String,
        arguments: String,
    },
    Work {
        id: String,
        state: WorkState,
    },
    UsedTool(String),
    Usage(Usage),
    Account(AccountState),
    Models(Vec<Model>),
    Question(bool),
    Ended(Outcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("The harness plugin stopped working")]
    Stopped,
    #[error("The harness plugin took too long")]
    TooSlow,
    #[error("The harness plugin or its program sent too much at once")]
    TooMuch,
    #[error("The session has ended")]
    Ended,
    #[error("The harness plugin can't be loaded")]
    Unloaded,
}

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, Fault>> + Send + 'a>>;

pub type Opened = (Box<dyn Session>, Vec<Output>);

pub trait Session: Send + Debug {
    fn handle(&mut self, input: Input) -> Pending<'_, Vec<Output>>;
    fn is_open(&self) -> bool;
}

pub trait Harness: Send + Sync + Debug {
    fn support(&self) -> Pending<'_, Support>;
    fn open(&self, operation: Operation) -> Pending<'_, Opened>;
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub id: String,
    pub name: String,
    pub spec: HarnessSpec,
    pub support: Support,
    pub harness: Arc<dyn Harness>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplied {
    pub id: String,
    pub plugin: String,
    pub sha256: String,
    pub reviewed: bool,
    pub sends: String,
    pub recipient: String,
    pub kept: String,
    pub reader_pays: bool,
    pub lists_models: bool,
    pub voice: Option<Voiced>,
    pub supply: Supply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voiced {
    pub voices: Vec<VoiceName>,
    pub terminal: Option<Terminal>,
    pub owner_only: Option<OwnerOnly>,
}

pub trait Harnesses: Send + Sync + Debug {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>>;

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        Vec::new()
    }

    fn connected(&self) -> Option<Vec<String>> {
        None
    }
}
