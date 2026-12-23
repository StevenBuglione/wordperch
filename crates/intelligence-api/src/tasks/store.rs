use crate::Hosts;
use crate::tasks::model::AdminTasks;
use crate::tasks::model::Event;
use crate::tasks::model::Origin;
use crate::tasks::model::Status;
use crate::tasks::model::StepKind;
use crate::tasks::model::Task;
use crate::tasks::model::TaskKind;
use crate::tasks::model::TaskProvider;
use crate::tasks::model::Tasks as TaskList;
use std::future::Future;
use std::sync::Arc;
use wordperch_core::db::Db;

#[derive(Debug, Clone)]
pub struct Start {
    pub reader: Option<String>,
    pub id: String,
    pub kind: TaskKind,
    pub title: String,
    pub origin: Origin,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub provider: Option<TaskProvider>,
    pub thread: Option<String>,
    pub status: Status,
    pub cancellable: bool,
    pub message: Option<String>,
}

impl Start {
    pub fn new(reader: Option<String>, id: impl Into<String>, kind: TaskKind, title: impl Into<String>) -> Self {
        Self {
            reader,
            id: id.into(),
            kind,
            title: title.into(),
            origin: Origin::Reader,
            book: None,
            book_title: None,
            provider: None,
            thread: None,
            status: Status::Running,
            cancellable: true,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub thread: String,
    pub message: String,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub trait Tasks<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn new(store: Arc<D::Store>) -> Arc<Self>;
    fn now(&self) -> i64;
    fn store(&self) -> &Arc<D::Store>;
    fn announce(&self, reader: &str, event: Event);
    fn running(&self, id: &str) -> Option<Arc<I::Handle>>;
    fn start(self: &Arc<Self>, start: Start) -> Result<Arc<I::Handle>, D::Failure>;
    fn run<T: Send>(
        &self,
        handle: &Arc<I::Handle>,
        work: impl Future<Output = Result<T, D::Failure>> + Send,
    ) -> impl Future<Output = Result<T, D::Failure>> + Send;
    fn within<T: Send, F, W>(
        self: &Arc<Self>,
        current: Option<&Arc<I::Handle>>,
        link: Option<&Link>,
        start: Start,
        work: W,
    ) -> impl Future<Output = Result<T, D::Failure>> + Send
    where
        W: FnOnce(Arc<I::Handle>) -> F + Send,
        F: Future<Output = Result<T, D::Failure>> + Send;
    fn list(&self, reader: &str) -> Result<TaskList, D::Failure>;
    fn get(&self, reader: &str, id: &str) -> Result<Option<Task>, D::Failure>;
    fn cancel(&self, reader: &str, id: &str) -> Result<Task, D::Failure>;
    fn admin(&self) -> Result<AdminTasks, D::Failure>;
    fn cancel_background(&self, id: &str) -> Result<Task, D::Failure>;
    fn subscribe(&self, reader: &str) -> Result<I::Subscription, D::Failure>;
}

pub trait Handle<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn id(&self) -> String;
    fn stopped(&self) -> bool;
    fn running(&self, kind: StepKind, label: &str, count: Option<i32>);
    fn provider(&self, provider: TaskProvider);
    fn text(&self, delta: &str);
    fn cancel(&self, by: &str) -> bool;
    fn end(&self, status: Status, problem: Option<&str>);
}

pub trait Subscription<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn snapshot(&self) -> &Event;
    fn next(&mut self) -> impl Future<Output = Option<Event>> + Send;
}

pub trait StoreCalls<D: Db, I: Hosts<D>> {
    fn sweep(db: &D::Conn, now: i64) -> Result<usize, D::Failure>;
    fn active_since(db: &D::Conn, millis: i64) -> Result<bool, D::Failure>;
}
