use std::sync::{Arc, Mutex, PoisonError};
use std::pin::Pin;
use std::marker::PhantomData;
use std::future::Future;
use crate::tasks::model::TaskProvider;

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
