use crate::Hosts;
use crate::spaces::Fence;
use crate::tasks::model::Context;
use crate::tasks::model::Message;
use crate::tasks::model::ModelChoice;
use crate::tasks::model::Part;
use crate::tasks::model::Scope;
use crate::tasks::model::SendResult;
use crate::tasks::model::Thread;
use crate::tasks::model::ThreadPage;
use crate::tasks::model::Threads as ThreadList;
use crate::tasks::store::Link;
use serde::Deserialize;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub parts: Vec<Part>,
    pub scope: Option<Scope>,
    pub line: Option<String>,
    pub depends: Vec<crate::spaces::Mark>,
    pub drew_on: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewThread {
    pub mode: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadChange {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
    #[serde(default)]
    pub archived: Option<bool>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
    #[serde(default)]
    pub project: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Outgoing {
    pub text: String,
    pub operation_id: String,
    #[serde(default)]
    pub context: Vec<Context>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub book: Option<String>,
    pub project: Option<String>,
    pub mode: Option<String>,
    pub q: Option<String>,
    pub archived: bool,
    pub fences: Option<Vec<Fence>>,
}

#[derive(Debug, Clone)]
pub struct Question {
    pub thread: Thread,
    pub message: Message,
    pub earlier: Vec<Message>,
    pub choice: ModelChoice,
    pub operation: String,
    pub link: Link,
}

#[derive(Debug, Clone)]
pub struct Spoken {
    pub thread: Option<String>,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub choice: Option<ModelChoice>,
    pub message: Message,
    pub answers: Option<String>,
    pub depends: Vec<crate::spaces::Mark>,
}

pub use wordperch_providers_api::routes::ACCOUNT_PREFIX;

pub const ANSWERED: [&str; 3] = ["ask", "explain", "words"];

pub type AccountsOf<'a, D, R> = &'a dyn Fn(&<D as Db>::Conn) -> Result<R, <D as Db>::Failure>;
pub type SharedAccounts<D, R> = Arc<dyn Fn(&<D as Db>::Conn) -> Result<R, <D as Db>::Failure> + Send + Sync>;
pub type Answerer<D> =
    Arc<dyn Fn(Question) -> Pin<Box<dyn Future<Output = Result<Answer, <D as Db>::Failure>> + Send>> + Send + Sync>;

pub trait Threads<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn new(tasks: Arc<I::Tasks>) -> Self;
    fn tasks(&self) -> &Arc<I::Tasks>;
    fn create(
        &self,
        reader: &str,
        input: &NewThread,
        book_title: Option<&str>,
        id: &str,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<Thread, D::Failure>;
    fn favor(&self, reader: &str, favorites: &[ModelChoice]) -> Result<(), D::Failure>;
    fn list(
        &self,
        db: &D::Conn,
        reader: &str,
        filter: &Filter,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<ThreadList, D::Failure>;
    fn page(
        &self,
        db: &D::Conn,
        reader: &str,
        id: &str,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<ThreadPage, D::Failure>;
    fn change(
        &self,
        reader: &str,
        id: &str,
        change: &ThreadChange,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<Thread, D::Failure>;
    fn delete(&self, reader: &str, id: &str, accounts: AccountsOf<'_, D, I::ReaderAccounts>) -> Result<(), D::Failure>;
    fn stop(
        &self,
        reader: &str,
        id: &str,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<Thread, D::Failure>;
    fn keep(
        &self,
        reader: &str,
        said: Spoken,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<Thread, D::Failure>;
    fn stop_task(
        &self,
        reader: &str,
        task: &str,
        accounts: AccountsOf<'_, D, I::ReaderAccounts>,
    ) -> Result<bool, D::Failure>;
    fn send(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        input: &Outgoing,
        shared: &SharedAccounts<D, I::ReaderAccounts>,
        answer: Answerer<D>,
    ) -> Result<SendResult, D::Failure>;
}

pub trait ReaderAccounts<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn read(db: &D::Conn, reader: &str, ids: Vec<String>) -> Result<Self, D::Failure>;
}

pub trait ThreadsCalls<D: Db, I: Hosts<D>> {
    fn chosen(db: &D::Conn, reader: &str) -> Result<Vec<(String, ModelChoice)>, D::Failure>;
    fn recent(db: &D::Conn, reader: &str) -> Result<Vec<ModelChoice>, D::Failure>;
    fn messages(db: &D::Conn, thread: &str) -> Result<Vec<Message>, D::Failure>;
}
