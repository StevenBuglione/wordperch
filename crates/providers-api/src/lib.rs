use workspace_hack as _;

pub mod accounts;
pub mod catalog;
pub mod codes;
pub mod codex;
#[cfg(feature = "contract")]
pub mod contract;
pub mod gate;
pub mod readers;
pub mod routes;
pub mod task;
pub mod terms;
pub mod turns;
pub mod why;

use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;

use wordperch_core::db::Db;
use wordperch_core::told::Told;

pub use codes::code;

pub type Text = Cow<'static, str>;
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub const READER_PAYS: &str = "program-account";
pub const PAID_BY_USE: &str = "personal-credits";
pub const OWNER_PAYS: &str = "program-shared";

pub trait Hosts<D: Db>: Sized + Send + Sync + 'static {
    type Accounts: accounts::Accounts<D, Self>;
    type AccountRoute: routes::AccountRoute<D, Self> + gate::Account<D>;
    type CodexProvider: codex::CodexProvider<D, Self>;
    type ReaderProviders: readers::ReaderProviders<D, Self>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disconnection {
    Absent,
    Removed,
    Revoked,
    Unresolved,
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

pub trait AccountProvider: Send + Sync {
    fn declaration(&self) -> &Declaration;
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>>;
    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>>;
    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>>;
    fn ends_access(&self) -> bool {
        false
    }
    fn stand_by(&self, _reader: &str) {}
    fn run(&self, request: task::TaskRequest) -> BoxFuture<'_, Result<task::TaskResult, Failure>>;
    fn usage<'a>(
        &'a self,
        _reader: &'a str,
        _reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<gate::Usage>, Failure>> {
        Box::pin(async { Ok(None) })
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
    NotAllowed,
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
            Self::NotAllowed => "not_allowed",
        }
    }

    pub const fn refusal(self) -> bool {
        matches!(
            self,
            Self::SignedOut | Self::Account | Self::Unsupported | Self::Credit | Self::Quota
        )
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: Text,
    pub label: Text,
    pub recipient: Text,
    pub payer: Text,
    pub tasks: Vec<Capability>,
    pub cost: Told,
    pub data_handling: Told,
    pub monogram: Option<Text>,
    pub via: Option<Text>,
}

impl Declaration {
    pub fn task_names(&self) -> Vec<String> {
        self.tasks.iter().map(|c| c.task.to_owned()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub task: &'static str,
    pub prose: bool,
}
