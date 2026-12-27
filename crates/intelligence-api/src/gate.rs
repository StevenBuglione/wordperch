use crate::Hosts;
use crate::tasks::store::Link;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use wordperch_core::db::Db;
pub use wordperch_providers_api::gate::{Account, Outcome, Receipt, Route, Usage};
pub mod ledger;

pub const DAY: i64 = 86_400;
pub const MONTH: i64 = 30 * DAY;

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
    pub book: Option<String>,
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
        Some(id) => wordperch_providers_api::code(id, "unavailable"),
    }
}

pub trait Held<D: Db, I: Hosts<D>>: Receipt<D> {
    fn task(&self) -> &Arc<I::Handle>;
}

pub trait Library<D: Db>: Send + Sync {
    fn book_title<'a>(
        &'a self,
        reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, D::Failure>> + Send + 'a>>;
    fn evidence(&self, db: &D::Conn, route: &Route) -> Result<(), D::Failure>;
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
