use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::{HarnessSpec, Launch, OwnerOnly, Supply, Terminal, Thinking, VoiceName};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowance {
    pub used: u8,
    pub resets_at: Option<i64>,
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
    pub seen: Option<Box<Seen>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub frame: Option<String>,
    pub plugin: String,
    pub version: String,
    pub program: String,
}

impl Failure {
    pub fn new(problem: Problem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: Some(detail.into()),
            seen: None,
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

impl Output {
    pub fn question(&self) -> Option<u32> {
        let Self::Heard { turn, text, last: true } = self else {
            return None;
        };
        spoken(text).then_some(*turn)
    }
}

#[derive(Debug, Default)]
pub struct Questions(Option<u32>);

impl Questions {
    pub fn ends(&mut self, turn: u32) -> bool {
        let ends = self.0.is_none_or(|before| turn > before);
        if ends {
            self.0 = Some(turn);
        }
        ends
    }

    pub fn asks(&mut self, output: &Output) -> bool {
        output.question().is_some_and(|turn| self.ends(turn))
    }
}

fn spoken(text: &str) -> bool {
    let mut inside = 0_u32;
    text.chars().any(|letter| {
        match letter {
            '[' | '(' => inside += 1,
            ']' | ')' => inside = inside.saturating_sub(1),
            _ => {}
        }
        inside == 0 && letter.is_alphanumeric()
    })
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
    fn allowance(&self) -> Option<Allowance> {
        None
    }
}

pub trait Harness: Send + Sync + Debug {
    fn support(&self) -> Pending<'_, Support>;
    fn open(&self, operation: Operation) -> Pending<'_, Opened>;
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub id: String,
    pub name: String,
    pub version: String,
    pub spec: HarnessSpec,
    pub support: Support,
    pub harness: Arc<dyn Harness>,
}

impl Loaded {
    pub fn thinking(&self, kind: OperationKind) -> Thinking {
        let reasons = self.support.reasoning;
        let declared = |launch: &Option<Launch>| launch.as_ref().and_then(|launch| launch.thinking);
        match kind {
            OperationKind::Task => Thinking::shown(declared(&self.spec.task), reasons),
            OperationKind::Conversation => declared(&self.spec.conversation)
                .filter(|_| reasons)
                .unwrap_or_default(),
            OperationKind::Account | OperationKind::Models => Thinking::Steps,
        }
    }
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
    pub tool_result_bytes: Option<u32>,
    pub voice: Option<Voiced>,
    pub supply: Supply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voiced {
    pub voices: Vec<VoiceName>,
    pub terminal: Option<Terminal>,
    pub owner_only: Option<OwnerOnly>,
    pub opens: bool,
    pub thinking: Thinking,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(turn: u32, text: &str, last: bool) -> Output {
        Output::Heard {
            turn,
            text: text.to_owned(),
            last,
        }
    }

    #[test]
    fn words_that_arrive_late_never_end_the_next_question() {
        let mut questions = Questions::default();
        assert!(questions.ends(0) && questions.ends(1));
        assert!(!questions.ends(1) && !questions.ends(0));
        assert!(questions.ends(2));
    }

    #[test]
    fn only_a_question_the_reader_said_counts_and_only_once() {
        let mut questions = Questions::default();
        let own = Output::Answer {
            answer: 1,
            text: "Mara climbs the tower.".to_owned(),
            last: true,
        };
        for quiet in [
            own,
            Output::Started(None),
            heard(1, "", true),
            heard(1, " … ", true),
            heard(1, "[noise] (coughs)", true),
            heard(1, "Who is", false),
        ] {
            assert!(!questions.asks(&quiet), "{quiet:?}");
        }
        assert!(
            questions.asks(&heard(1, "[laughs] Who is Mara?", true)),
            "its words came late"
        );
        assert!(
            !questions.asks(&heard(1, "Who is Mara, then?", true)),
            "the same question again"
        );
        assert!(questions.asks(&heard(2, "玛拉是谁？", true)));
    }
}
