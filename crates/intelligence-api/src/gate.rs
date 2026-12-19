use crate::Hosts;
use crate::providers::task::{TaskRequest, TaskResult};
use crate::tasks::model::TaskProvider;
use crate::tasks::store::Link;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_core::db::Db;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_units: Option<i64>,
    pub output_units: Option<i64>,
    pub cost: Option<i64>,
    pub currency: Option<String>,
    pub estimated: bool,
    pub reference: Option<String>,
    pub model: Option<String>,
}

pub const DAY: i64 = 86_400;
pub const MONTH: i64 = 30 * DAY;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub charge: String,
    pub paid: bool,
    pub free_terms: bool,
    pub provider: TaskProvider,
    pub recipient: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub route: Route,
    pub model: String,
    pub preferences: i64,
    pub book: i64,
    pub task: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub needs_confirmation: bool,
    pub confirmed: bool,
}

#[derive(Debug, Clone)]
pub struct Call {
    pub reader: String,
    pub book: String,
    pub task: String,
    pub choice: Choice,
    pub operation: Option<String>,
    pub title: Option<String>,
    pub compares: Option<(String, Ticket)>,
    pub study: Option<Arc<dyn Dispatch>>,
}

pub trait Dispatch: std::fmt::Debug + Send + Sync {
    fn dispatch_now(&self);
}

#[must_use]
pub fn dispatching<T: Dispatch + 'static>(ticket: Option<Arc<T>>) -> Option<Arc<dyn Dispatch>> {
    ticket.map(|t| -> Arc<dyn Dispatch> { t })
}

pub fn run_refusal(account: Option<&str>) -> &'static str {
    match account {
        None => "local_provider_unavailable",
        Some("openrouter") => "openrouter_unavailable",
        Some("claude") => "claude_unavailable",
        Some("codex") => "codex_unavailable",
        Some(_) => "provider_unavailable",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finished(Usage),
    Rejected(Usage),
    Reconciled(Usage),
    Refused,
    Unsent,
    Unknown,
}

pub trait Receipt<D: Db, I: Hosts<D>>: Send + Sync {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<(), D::Failure>> + Send + '_>>;
    fn ceiling(&self) -> Option<i64>;
    fn reference(&self, id: &str);
    fn settle(&self, outcome: Outcome);
    fn task(&self) -> &Arc<I::Handle>;
}

pub trait Library<D: Db>: Send + Sync {
    fn book_title<'a>(
        &'a self,
        reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, D::Failure>> + Send + 'a>>;
    fn evidence(&self, db: &D::Conn) -> Result<(), D::Failure>;
}

pub trait Account<D: Db, I: Hosts<D>>: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt<D, I>,
    ) -> Pin<Box<dyn Future<Output = Result<TaskResult, D::Failure>> + Send + 'a>>;
}

pub struct Gated<'a, D: Db, I: Hosts<D>> {
    pub tasks: &'a Arc<I::Tasks>,
    pub current: Option<&'a Arc<I::Handle>>,
    pub link: Option<&'a Link>,
    pub library: &'a dyn Library<D>,
    pub runs: bool,
}

impl<D: Db, I: Hosts<D>> Clone for Gated<'_, D, I> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Db, I: Hosts<D>> Copy for Gated<'_, D, I> {}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Gated<'_, D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gated")
            .field("runs", &self.runs)
            .finish_non_exhaustive()
    }
}
