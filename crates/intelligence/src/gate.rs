use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::Connection;
use wordperch_store::{Error, Result};

use crate::providers::{TaskRequest, TaskResult};
use crate::tasks::model::{Origin, Sent, StepKind, TaskProvider};
use crate::tasks::problems::STOPPED;
use crate::tasks::store::{Handle, Link, Start, Tasks};

mod ledger;
pub mod scripted;

pub use ledger::{
    Record, check, consent_required, expire_receipts, failed_state, kind, privacy, quote, record, reference, refuse,
    report, reserve, settle, spent, title, withdraw,
};

pub const DAY: i64 = 86_400;
pub const MONTH: i64 = 30 * DAY;
const RETENTION: i64 = MONTH;
pub const CURRENCY: &str = "USD";
pub const FREE_TERMS_REQUIRED: &str = "openrouter_free_consent_required";
pub const SPEND_LIMITS_REQUIRED: &str = "openrouter_spend_limits_required";
const CHARGES: [&str; 5] = ["none", "allowance", "estimate", "confirmed", "unknown"];

const KNOWN: [(&str, bool); 2] = [("openrouter", true), ("openai", false)];

fn metered(provider: &str) -> Option<bool> {
    KNOWN.iter().find(|(p, _)| *p == provider).map(|(_, m)| *m)
}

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
    pub study: Option<Arc<crate::study::operations::Ticket>>,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finished(Usage),
    Rejected(Usage),
    Reconciled(Usage),
    Refused,
    Unsent,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub passages: i32,
    pub model: String,
}

pub trait Receipt: Send + Sync {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>>;
    fn ceiling(&self) -> Option<i64>;
    fn reference(&self, id: &str);
    fn settle(&self, outcome: Outcome);
    fn task(&self) -> &Arc<Handle>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
}

pub trait Provider: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: &'a Request,
        receipt: &'a dyn Receipt,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>>;
}

pub trait Library: Send + Sync {
    fn book_title<'a>(
        &'a self,
        reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>>;
    fn evidence(&self, db: &Connection) -> Result<()>;
}

struct Gate<'a, C> {
    tasks: &'a Arc<Tasks>,
    library: &'a dyn Library,
    call: &'a Call,
    operation: String,
    handle: Arc<Handle>,
    request: Request,
    reserved: Mutex<(bool, Option<i64>)>,
    config: PhantomData<fn() -> C>,
}

impl<C: crate::Config> Gate<'_, C> {
    fn started(&self) -> bool {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    async fn authorize(&self) -> Result<()> {
        let call = self.call;
        let title = self.library.book_title(&call.reader, &call.book).await?;
        if self.handle.task().book.as_deref() == Some(call.book.as_str()) {
            self.handle.book_title(&title);
        }
        let route = &call.choice.route;
        let ceiling = self.tasks.store().write(|tx| {
            check(tx, &call.reader, &call.book, &call.choice)?;
            self.library.evidence(tx)?;
            if let Some((_, ticket)) = &call.compares
                && route.paid
                && (!ticket.needs_confirmation || !ticket.confirmed)
            {
                return Err(Error::Failure("intelligence_confirmation_required"));
            }
            let receipt = Record {
                reader: &call.reader,
                book: &call.book,
                task: &call.task,
                model: &call.choice.model,
                id: &self.operation,
                destination: &route.id,
                provider: Some(&route.id),
                charge: &route.charge,
                compares: call.compares.as_ref().map(|(id, _)| id.as_str()),
                free_terms: route.free_terms,
            };
            record::<C>(tx, &receipt, wordperch_store::now())
        })?;
        *self.reserved.lock().unwrap_or_else(PoisonError::into_inner) = (true, ceiling);
        if let Some(ticket) = &call.study {
            ticket.dispatch_now();
        }
        let sent = Sent {
            passages: self.request.passages,
            notes: 0,
            destination: crate::catalog::destination(&route.recipient),
        };
        self.handle.sent(sent);
        let passages = if self.request.passages == 1 {
            "1 passage".to_owned()
        } else {
            format!("{} passages", self.request.passages)
        };
        let label = format!("Sent {passages} to {}", call.choice.model);
        self.handle
            .running(StepKind::Sending, &label, Some(self.request.passages));
        self.handle.running(StepKind::Writing, "Writing", None);
        Ok(())
    }
}

impl<C: crate::Config> Receipt for Gate<'_, C> {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(self.authorize())
    }

    fn ceiling(&self) -> Option<i64> {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner).1
    }

    fn reference(&self, id: &str) {
        let (reader, operation) = (&self.call.reader, &self.operation);
        let _ = self.tasks.store().write(|tx| reference(tx, reader, operation, id));
    }

    fn settle(&self, outcome: Outcome) {
        let (reader, id) = (self.call.reader.as_str(), self.operation.as_str());
        let now = wordperch_store::now();
        let _ = self.tasks.store().write(|tx| match &outcome {
            Outcome::Finished(usage) => report(tx, reader, id, None, usage),
            Outcome::Rejected(usage) | Outcome::Reconciled(usage) => {
                report(tx, reader, id, Some(("failed", now)), usage)
            }
            Outcome::Refused => refuse(tx, reader, id, now),
            Outcome::Unsent => withdraw(tx, reader, id),
            Outcome::Unknown => settle(tx, reader, id, "unknown", now),
        });
    }

    fn task(&self) -> &Arc<Handle> {
        &self.handle
    }
}

pub async fn run_local<C: crate::Config>(
    tasks: &Arc<Tasks>,
    current: Option<&Arc<Handle>>,
    library: &dyn Library,
    provider: &dyn Provider,
    call: Call,
    request: Request,
    runs: bool,
) -> Result<Reply> {
    let asked = Request {
        model: call.choice.model.clone(),
        ..request.clone()
    };
    let plain = Plain {
        provider,
        reader: &call.reader,
        request: asked,
    };
    let gated = Gated {
        tasks,
        current,
        link: None,
        library,
        runs,
    };
    run_with::<C, _>(&gated, &call, request, &plain).await
}

#[derive(Clone, Copy)]
pub struct Gated<'a> {
    pub tasks: &'a Arc<Tasks>,
    pub current: Option<&'a Arc<Handle>>,
    pub link: Option<&'a Link>,
    pub library: &'a dyn Library,
    pub runs: bool,
}

impl std::fmt::Debug for Gated<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gated")
            .field("runs", &self.runs)
            .finish_non_exhaustive()
    }
}

pub trait Account: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt,
    ) -> Pin<Box<dyn Future<Output = Result<TaskResult>> + Send + 'a>>;
}

pub async fn run_task<C: crate::Config>(
    gated: &Gated<'_>,
    account: &dyn Account,
    call: Call,
    request: TaskRequest,
    stream: bool,
) -> Result<TaskResult> {
    let counted = Request {
        passages: i32::try_from(request.passages.len()).unwrap_or(i32::MAX),
        model: call.choice.model.clone(),
    };
    let tasked = Tasked {
        account,
        reader: &call.reader,
        request,
        stream,
    };
    run_with::<C, _>(gated, &call, counted, &tasked).await
}

trait Sender<T>: Sync {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;
}

struct Plain<'a> {
    provider: &'a dyn Provider,
    reader: &'a str,
    request: Request,
}

impl Sender<Reply> for Plain<'_> {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>> {
        self.provider.run(self.reader, &self.request, receipt)
    }
}

struct Tasked<'a> {
    account: &'a dyn Account,
    reader: &'a str,
    request: TaskRequest,
    stream: bool,
}

impl Sender<TaskResult> for Tasked<'_> {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<TaskResult>> + Send + 'a>> {
        let mut request = self.request.clone();
        if self.stream {
            let (text, reasoning) = (Arc::clone(receipt.task()), Arc::clone(receipt.task()));
            request.on_text = Arc::new(move |delta: &str| text.text(delta));
            request.on_reasoning = Arc::new(move |delta: &str, summary: bool| reasoning.reasoning(delta, summary));
        }
        self.account.run(self.reader, request, receipt)
    }
}

async fn run_with<C: crate::Config, T: Send>(
    gated: &Gated<'_>,
    call: &Call,
    request: Request,
    sender: &dyn Sender<T>,
) -> Result<T> {
    let tasks = gated.tasks;
    if !gated.runs {
        return Err(Error::Failure(run_refusal(Some(&call.choice.route.id))));
    }
    if call.choice.task != call.task {
        return Err(Error::Failure("provider_grant_required"));
    }
    let operation = match &call.operation {
        Some(id) => id.clone(),
        None => wordperch_store::uuid()?,
    };
    if !uuid_shaped(&operation) {
        return Err(Error::Failure("invalid_question"));
    }
    let kind = kind(&call.task, call.compares.is_some());
    let background = call.task == "chapter_summary";
    let mut start = Start::new(
        (!background).then(|| call.reader.clone()),
        operation.clone(),
        kind,
        call.title.clone().unwrap_or_else(|| title(kind).to_owned()),
    );
    start.origin = if background { Origin::Background } else { Origin::Reader };
    start.book = Some(call.book.clone());
    start.provider = Some(call.choice.route.provider.clone());
    let id = operation.clone();
    let result = tasks
        .within(gated.current, gated.link, start, |handle| {
            dispatch::<C, _>(gated, call, operation, handle, request, sender)
        })
        .await;
    if call.study.is_none() && matches!(result, Err(Error::Failure(STOPPED))) {
        let now = wordperch_store::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &id, "cancelled", now));
    }
    result
}

async fn dispatch<C: crate::Config, T>(
    gated: &Gated<'_>,
    call: &Call,
    operation: String,
    handle: Arc<Handle>,
    request: Request,
    sender: &dyn Sender<T>,
) -> Result<T> {
    let (tasks, library) = (gated.tasks, gated.library);
    let gate = Gate {
        tasks,
        library,
        call,
        operation,
        handle,
        request,
        reserved: Mutex::new((false, None)),
        config: PhantomData::<fn() -> C>,
    };
    let result = sender.send(&gate).await;
    let checked = match result {
        Ok(reply) => tasks
            .store()
            .read(|db| {
                check(db, &call.reader, &call.book, &call.choice)?;
                library.evidence(db)
            })
            .map(|()| reply),
        Err(failure) => Err(failure),
    };
    let state = match &checked {
        Ok(_) => None,
        Err(Error::Failure(reason)) => Some(failed_state(reason, gate.handle.stopped())),
        Err(_) => Some("failed"),
    };
    let settles = gate.started() && call.study.is_none();
    if let Some(state) = state.filter(|_| settles) {
        let now = wordperch_store::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &gate.operation, state, now));
    }
    if checked.is_ok() && settles {
        let now = wordperch_store::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &gate.operation, "completed", now));
    }
    checked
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

fn uuid_shaped(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}
