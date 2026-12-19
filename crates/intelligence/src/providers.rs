use std::future::Future;
use std::pin::Pin;

pub mod accounts;
pub mod check;
pub mod claude;
pub mod codex;
pub mod formats;
pub mod hosting;
pub mod keys;
pub mod lines;
pub mod opencode;
pub mod plans;
pub mod readers;
pub mod router;
pub mod routes;
pub mod task;

pub use task::{Draft, TaskRequest, TaskResult};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Problem {
    SignedOut,
    Account,
    Cancelled,
    Unavailable,
    Failed,
    SignInFailed,
    SignInCodeFormat,
    SignInSetting,
    Unsupported,
    Credit,
    OutcomeUnknown,
    Quota,
}

impl Problem {
    pub const fn wire(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Account => "account",
            Self::Cancelled => "cancelled",
            Self::Unavailable => "unavailable",
            Self::Failed => "failed",
            Self::SignInFailed => "sign_in_failed",
            Self::SignInCodeFormat => "sign_in_code_format",
            Self::SignInSetting => "sign_in_setting",
            Self::Unsupported => "unsupported",
            Self::Credit => "credit",
            Self::OutcomeUnknown => "outcome_unknown",
            Self::Quota => "quota",
        }
    }

    pub const fn refusal(self) -> bool {
        matches!(
            self,
            Self::SignedOut | Self::Account | Self::Unsupported | Self::Credit | Self::Quota
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub problem: Problem,
    pub detail: Option<String>,
}

impl Failure {
    pub const fn new(problem: Problem) -> Self {
        Self { problem, detail: None }
    }

    pub fn with(problem: Problem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: Some(detail.into()),
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "{}: {detail}", self.problem.wire()),
            None => f.write_str(self.problem.wire()),
        }
    }
}

impl std::error::Error for Failure {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    SignedOut,
    Connected,
    OtherAccount,
}

impl AccountStatus {
    pub const fn wire(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Connected => "connected",
            Self::OtherAccount => "other_account",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disconnection {
    Removed,
    Unconfirmed,
}

pub trait SignIn: Send + Sync {
    fn authorize_url(&self) -> &str;
    fn domain(&self) -> &str;
    fn user_code(&self) -> Option<&str> {
        None
    }
    fn prepare(&self, pasted: &str) -> Result<String, Failure>;
    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>>;
    fn finished(&self) -> Option<bool> {
        None
    }
    fn cancel(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    Claude,
    OpenRouter,
    ChatGpt,
}

impl Identity {
    pub fn qualified(self) -> &'static [&'static str] {
        match self {
            Self::Claude | Self::ChatGpt => &["explain"],
            Self::OpenRouter => &["explain", "ask", "quiz", "recap", "xray", "word"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub task: &'static str,
    pub prose: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: &'static str,
    pub label: &'static str,
    pub recipient: &'static str,
    pub payer: &'static str,
    pub tasks: Vec<Capability>,
    pub cost: &'static str,
    pub data_handling: &'static str,
    pub monogram: Option<&'static str>,
    pub via: Option<&'static str>,
}

impl Declaration {
    pub fn task_names(&self) -> Vec<String> {
        self.tasks.iter().map(|c| c.task.to_owned()).collect()
    }
}

pub trait AccountProvider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>>;
    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>>;
    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>>;
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>>;
    fn usage<'a>(
        &'a self,
        _reader: &'a str,
        _reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<crate::gate::Usage>, Failure>> {
        Box::pin(async { Ok(None) })
    }
}

pub fn code(provider: &str, suffix: &str) -> &'static str {
    macro_rules! table {
        ($($suffix:literal),* $(,)?) => {
            match (provider, suffix) {
                $(("claude", $suffix) => concat!("claude_", $suffix),
                  ("openrouter", $suffix) => concat!("openrouter_", $suffix),
                  ("codex", $suffix) => concat!("codex_", $suffix),)*
                _ => "provider_unavailable",
            }
        };
    }
    table!(
        "signed_out",
        "account",
        "cancelled",
        "unavailable",
        "failed",
        "sign_in_failed",
        "sign_in_code_format",
        "sign_in_setting",
        "unsupported",
        "credit",
        "outcome_unknown",
        "quota",
        "busy",
        "sign_in_busy",
        "sign_in_on_tv",
        "sign_in_invalid",
        "handoff_invalid",
        "handoff_other_reader",
        "operator_only",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Web,
    Phone,
    Tablet,
    Desktop,
    Tv,
}

impl Surface {
    pub fn of(header: Option<&str>) -> Self {
        match header.map(str::to_lowercase).as_deref() {
            Some("phone") => Self::Phone,
            Some("tablet") => Self::Tablet,
            Some("desktop") => Self::Desktop,
            _ => Self::Web,
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub fn valid_reader(reader: &str) -> bool {
    (1..=128).contains(&reader.len())
        && reader
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
