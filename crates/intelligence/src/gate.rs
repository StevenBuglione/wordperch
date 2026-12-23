use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use wordperch_intelligence_api::providers::turns::{TURN_SECONDS, Used};
use wordperch_store::{Error, Result, Sqlite};

use crate::rules::spaces::KeyFilter;

use crate::providers::{TaskRequest, TaskResult};
use crate::tasks::model::{Origin, Sent, StepKind};
use crate::tasks::problems::{BUDGET, STOPPED};
use crate::tasks::store::{Handle, Start, Tasks};

mod ledger;
pub mod scripted;

pub use ledger::{
    Record, check, consent_required, expire_receipts, failed_state, kind, privacy, quote, record, reference, refuse,
    report, reserve, settle, spent, title, withdraw, within_limits,
};
pub use wordperch_intelligence_api::gate::run_refusal;
pub use wordperch_intelligence_api::gate::{Account, Library, Outcome, Receipt, Usage};
pub use wordperch_intelligence_api::gate::{Call, Choice, DAY, MONTH, Route, Ticket};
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
pub struct Request {
    pub passages: i32,
    pub model: String,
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
        receipt: &'a dyn Receipt<Sqlite, crate::Intelligence>,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>>;
}

struct Gate<'a, C> {
    tasks: &'a Arc<Tasks>,
    library: &'a dyn Library<Sqlite>,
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
        if let Some(book) = &call.book {
            let title = self.library.book_title(&call.reader, book).await?;
            if self.handle.task().book.as_ref() == Some(book) {
                self.handle.book_title(&title);
            }
        }
        let route = &call.choice.route;
        let ceiling = self.tasks.store().write(|tx| {
            check(tx, &call.reader, call.book.as_deref(), &call.choice)?;
            self.library.evidence(tx)?;
            if let Some((_, ticket)) = &call.compares
                && route.paid
                && (!ticket.needs_confirmation || !ticket.confirmed)
            {
                return Err(Error::Failure("intelligence_confirmation_required"));
            }
            let receipt = Record {
                reader: &call.reader,
                book: call.book.as_deref(),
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
        let passages = match self.request.passages {
            0 => "your message".to_owned(),
            1 => "1 passage".to_owned(),
            many => format!("{many} passages"),
        };
        let label = format!("Sent {passages} to {}", call.choice.model);
        let counted = Some(self.request.passages).filter(|count| *count > 0);
        self.handle.running(StepKind::Sending, &label, counted);
        self.handle.running(StepKind::Writing, "Writing", None);
        Ok(())
    }
}

impl<C: crate::Config> Receipt<Sqlite, crate::Intelligence> for Gate<'_, C> {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(self.authorize())
    }

    fn ceiling(&self) -> Option<i64> {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner).1
    }

    fn reference(&self, id: &str) {
        let (reader, operation) = (&self.call.reader, &self.operation);
        drop(self.tasks.store().write(|tx| reference(tx, reader, operation, id)));
    }

    fn settle(&self, outcome: Outcome) {
        let (reader, id) = (self.call.reader.as_str(), self.operation.as_str());
        let now = wordperch_store::now();
        drop(self.tasks.store().write(|tx| match &outcome {
            Outcome::Finished(usage) => report(tx, reader, id, None, usage),
            Outcome::Rejected(usage) | Outcome::Reconciled(usage) => {
                report(tx, reader, id, Some(("failed", now)), usage)
            }
            Outcome::Refused => refuse(tx, reader, id, now),
            Outcome::Unsent => withdraw(tx, reader, id),
            Outcome::Unknown => settle(tx, reader, id, "unknown", now),
        }));
    }

    fn task(&self) -> &Arc<Handle> {
        &self.handle
    }
}

#[derive(Clone, Copy)]
pub struct Local<'a> {
    pub tasks: &'a Arc<Tasks>,
    pub current: Option<&'a Arc<Handle>>,
    pub library: &'a dyn Library<Sqlite>,
    pub provider: &'a dyn Provider,
    pub runs: bool,
}

impl<'a> Local<'a> {
    #[inline]
    pub const fn new(
        tasks: &'a Arc<Tasks>,
        current: Option<&'a Arc<Handle>>,
        library: &'a dyn Library<Sqlite>,
        provider: &'a dyn Provider,
        runs: bool,
    ) -> Self {
        Self {
            tasks,
            current,
            library,
            provider,
            runs,
        }
    }
}

impl std::fmt::Debug for Local<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Local")
            .field("current", &self.current)
            .field("runs", &self.runs)
            .finish_non_exhaustive()
    }
}

pub async fn run_local<C: crate::Config>(local: Local<'_>, call: Call, request: Request) -> Result<Reply> {
    let Local {
        tasks,
        current,
        library,
        provider,
        runs,
    } = local;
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

pub type Gated<'a> = wordperch_intelligence_api::gate::Gated<'a, Sqlite, crate::Intelligence>;

pub async fn run_task<C: crate::Config>(
    gated: &Gated<'_>,
    account: &dyn Account<Sqlite, crate::Intelligence>,
    call: Call,
    request: TaskRequest,
    stream: bool,
) -> Result<TaskResult> {
    let counted = Request {
        passages: i32::try_from(request.passages.len()).unwrap_or(i32::MAX),
        model: call.choice.model.clone(),
    };
    let about = match (&request.about, &call.book) {
        (None, Some(book)) => {
            let title = gated.library.book_title(&call.reader, book).await.ok();
            title.map(|title| format!("Title: {title}"))
        }
        (about, _) => about.clone(),
    };
    let tasked = Tasked {
        account,
        reader: &call.reader,
        request: TaskRequest {
            about,
            book: call.book.clone(),
            ..request
        },
        stream,
    };
    run_with::<C, _>(gated, &call, counted, &tasked).await
}

trait Sender<T>: Sync {
    fn send<'a>(
        &'a self,
        receipt: &'a dyn Receipt<Sqlite, crate::Intelligence>,
    ) -> Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;
}

struct Plain<'a> {
    provider: &'a dyn Provider,
    reader: &'a str,
    request: Request,
}

impl Sender<Reply> for Plain<'_> {
    fn send<'a>(
        &'a self,
        receipt: &'a dyn Receipt<Sqlite, crate::Intelligence>,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>> {
        self.provider.run(self.reader, &self.request, receipt)
    }
}

type Filter = Option<Mutex<KeyFilter>>;

struct Streamed {
    text: Filter,
    reasoning: Filter,
}

impl Streamed {
    fn new(keyed: bool) -> Self {
        let filter = || keyed.then(Mutex::default);
        Self {
            text: filter(),
            reasoning: filter(),
        }
    }
}

fn sent(filter: &Filter, delta: &str, send: impl FnOnce(&str)) {
    let Some(filter) = filter else {
        return send(delta);
    };
    let clean = filter.lock().unwrap_or_else(PoisonError::into_inner).push(delta);
    if !clean.is_empty() {
        send(&clean);
    }
}

fn rest(filter: &Filter) -> String {
    let filter = filter.as_ref();
    filter.map_or_else(String::new, |filter| {
        filter.lock().unwrap_or_else(PoisonError::into_inner).finish()
    })
}

struct Tasked<'a> {
    account: &'a dyn Account<Sqlite, crate::Intelligence>,
    reader: &'a str,
    request: TaskRequest,
    stream: bool,
}

impl Sender<TaskResult> for Tasked<'_> {
    fn send<'a>(
        &'a self,
        receipt: &'a dyn Receipt<Sqlite, crate::Intelligence>,
    ) -> Pin<Box<dyn Future<Output = Result<TaskResult>> + Send + 'a>> {
        let mut request = self.request.clone();
        let task = receipt.task().task();
        request.turn = task.id;
        request.thread = task.thread;
        let tools = Arc::clone(receipt.task());
        request.on_tool = Arc::new(move |used: Used| {
            if used.spent {
                tools.spend();
            }
            tools.tool(used.call);
        });
        let chat = request.thread.is_some();
        let streamed = self
            .stream
            .then(|| Arc::new(Streamed::new(chat && request.book.is_some())));
        if let Some(streamed) = &streamed {
            let (text, filter) = (Arc::clone(receipt.task()), Arc::clone(streamed));
            request.on_text = Arc::new(move |delta: &str| sent(&filter.text, delta, |clean| text.text(clean)));
            let (reasoning, filter) = (Arc::clone(receipt.task()), Arc::clone(streamed));
            request.on_reasoning = Arc::new(move |delta: &str, summary: bool| {
                sent(&filter.reasoning, delta, |clean| reasoning.reasoning(clean, summary));
            });
        }
        Box::pin(async move {
            let running = self.account.run(self.reader, request, receipt);
            let result = if chat {
                within_the_turn(running).await
            } else {
                running.await
            };
            let rest = streamed.map(|streamed| rest(&streamed.text)).unwrap_or_default();
            if !rest.is_empty() {
                receipt.task().text(&rest);
            }
            result
        })
    }
}

async fn within_the_turn<T>(running: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(Duration::from_secs(TURN_SECONDS), running)
        .await
        .unwrap_or(Err(Error::Failure(BUDGET)))
}

struct Cut<'a> {
    tasks: &'a Tasks,
    reader: &'a str,
    operation: Option<String>,
}

impl Cut<'_> {
    fn settle(&mut self) {
        if let Some(operation) = self.operation.take() {
            let now = wordperch_store::now();
            drop(
                self.tasks
                    .store()
                    .write(|tx| settle(tx, self.reader, &operation, "cancelled", now)),
            );
        }
    }
}

impl Drop for Cut<'_> {
    fn drop(&mut self) {
        self.settle();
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
    start.book.clone_from(&call.book);
    start.provider = Some(call.choice.route.provider.clone());
    let mut cut = Cut {
        tasks,
        reader: &call.reader,
        operation: call.study.is_none().then(|| operation.clone()),
    };
    let result = tasks
        .within(gated.current, gated.link, start, |handle| {
            dispatch::<C, _>(gated, call, operation, handle, request, sender)
        })
        .await;
    if !matches!(result, Err(Error::Failure(STOPPED))) {
        cut.operation = None;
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
                check(db, &call.reader, call.book.as_deref(), &call.choice)?;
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
        drop(
            tasks
                .store()
                .write(|tx| settle(tx, &call.reader, &gate.operation, state, now)),
        );
    }
    if checked.is_ok() && settles {
        let now = wordperch_store::now();
        drop(
            tasks
                .store()
                .write(|tx| settle(tx, &call.reader, &gate.operation, "completed", now)),
        );
    }
    checked
}

fn uuid_shaped(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}
