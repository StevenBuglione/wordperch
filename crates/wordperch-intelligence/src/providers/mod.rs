//! Readers' own AI accounts and the programs that run them (M8 slice 6, Kotlin `server/providers/*` and
//! `shared/intelligence/{claude,codex,opencode}`): OpenRouter's JSON API and readers' keys ([`router`]), OpenCode with
//! its key relay ([`opencode`]), each reader's Claude plan ([`claude`]), the operator's ChatGPT plan through Codex
//! ([`codex`]), the policy every account shares ([`readers`]: sign-ins, QR handoffs, one task per reader) and the
//! accounts the owner and operator turned on ([`accounts`]).
//!
//! Every agent program runs only through `wordperch-agents`, in a container that passed the sandbox gate; nothing
//! here starts a host process. A credential lives only in the reader's vault or their own volume: it is never
//! logged, returned or put in a failure's detail.

use std::future::Future;
use std::pin::Pin;

pub mod accounts;
pub mod check;
pub mod claude;
pub mod codex;
pub mod formats;
pub mod hosting;
pub mod lines;
pub mod opencode;
pub mod plans;
pub mod readers;
pub mod router;
pub mod routes;
pub mod task;

pub use task::{Draft, TaskRequest, TaskResult};

/// What a provider's call to the network or an engine returns.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What went wrong, as a category (Kotlin `ProviderProblem`). A reader is told `<provider id>_<wire>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Problem {
    SignedOut,
    /// Signed in, but with an account the route does not accept.
    Account,
    Cancelled,
    /// The program, sandbox or upstream cannot run now.
    Unavailable,
    Failed,
    SignInFailed,
    SignInCodeFormat,
    /// The account must turn a setting on at the provider first.
    SignInSetting,
    /// A task, modality or model the declaration does not list.
    Unsupported,
    /// The reader's credit or key limit can't cover the task. Nothing was sent.
    Credit,
    /// Sent, but whether it ran or what it cost can't be confirmed.
    OutcomeUnknown,
    /// The allowance or credits are used up. The provider did not run the task.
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

    /// Problems that mean the provider did not run the task (`ReaderProviders.refusals`).
    pub const fn refusal(self) -> bool {
        matches!(
            self,
            Self::SignedOut | Self::Account | Self::Unsupported | Self::Credit | Self::Quota
        )
    }
}

/// A provider's failure (Kotlin `ProviderFailure`): a category, and a detail safe for an operator that never holds
/// passage text, output, a code or a credential.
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

/// A reader's account at a provider (Kotlin `AccountStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    SignedOut,
    Connected,
    OtherAccount,
}

impl AccountStatus {
    /// How `/me/ai` writes it.
    pub const fn wire(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Connected => "connected",
            Self::OtherAccount => "other_account",
        }
    }
}

/// How a sign-out went (Kotlin `Disconnection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disconnection {
    /// The provider confirmed sign-out and the reader's state is gone.
    Removed,
    /// Sign-out could not be confirmed: the state is kept, and the reader finishes at the provider.
    Unconfirmed,
}

/// One reader's sign-in in progress (Kotlin `SignIn`). Its address is the provider's own page; nothing here is a
/// secret of the reader's. `Debug` never shows a code.
pub trait SignIn: Send + Sync {
    fn authorize_url(&self) -> &str;
    /// The host the reader sees, such as `claude.ai`.
    fn domain(&self) -> &str;
    /// For a device-code sign-in, the code the reader types on the provider's page.
    fn user_code(&self) -> Option<&str> {
        None
    }
    /// What the reader pasted, checked before anything reaches the provider. A misshapen code keeps the sign-in open.
    fn prepare(&self, pasted: &str) -> Result<String, Failure>;
    /// Passes the prepared code once to the provider's own sign-in.
    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>>;
    /// For a device-code sign-in: `None` while waiting, then whether it connected.
    fn finished(&self) -> Option<bool> {
        None
    }
    fn cancel(&self);
}

/// The provider identity whose inference path a route takes (Kotlin `wordperch.study.providers.Provider`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    Claude,
    OpenRouter,
    ChatGpt,
}

impl Identity {
    /// The tasks its household path is qualified for (`InferencePath.CLAUDE`, `ROUTER_KEY`, `CODEX_PLAN`).
    pub fn qualified(self) -> &'static [&'static str] {
        match self {
            Self::Claude | Self::ChatGpt => &["explain"],
            Self::OpenRouter => &["explain", "ask", "quiz", "recap", "xray", "word"],
        }
    }
}

/// One task a provider declares, and whether its Ask also answers in prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub task: &'static str,
    pub prose: bool,
}

/// What a provider declares (Kotlin `ProviderDeclaration`), as the routes show it.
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
    /// The harness that carries the requests, as Activity names it ("OpenRouter via OpenCode", `Branding.via`).
    pub via: Option<&'static str>,
}

impl Declaration {
    /// The task names, in declared order.
    pub fn task_names(&self) -> Vec<String> {
        self.tasks.iter().map(|c| c.task.to_owned()).collect()
    }
}

/// A provider whose readers each have their own account (Kotlin `IntelligenceProvider` with `ReaderAccounts`).
pub trait AccountProvider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>>;
    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>>;
    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>>;
    /// One task for `request.reader`, with that reader's own account only.
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>>;
    /// The provider's own record of a request it already ran, read without sending anything.
    fn usage<'a>(
        &'a self,
        _reader: &'a str,
        _reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<crate::gate::Usage>, Failure>> {
        Box::pin(async { Ok(None) })
    }
}

/// The reader failure code `<provider>_<suffix>` for one of the providers this server runs, as a static string
/// (Kotlin builds it with `"${id}_..."`). Any other provider or suffix is `provider_unavailable`.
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

/// Where a sign-in step happens (Kotlin `SignInSurface`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Web,
    Phone,
    Tablet,
    Desktop,
    Tv,
}

impl Surface {
    /// `X-WordPerch-Surface`, lowercased: `phone`, `tablet` or `desktop`; anything else is the web.
    pub fn of(header: Option<&str>) -> Self {
        match header.map(str::to_lowercase).as_deref() {
            Some("phone") => Self::Phone,
            Some("tablet") => Self::Tablet,
            Some("desktop") => Self::Desktop,
            _ => Self::Web,
        }
    }
}

/// Lowercase hex of `bytes`.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The time now, in seconds.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The reader id rule every connection checks (`ReaderConnection`'s `[A-Za-z0-9_-]{1,128}`).
pub fn valid_reader(reader: &str) -> bool {
    (1..=128).contains(&reader.len())
        && reader
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
