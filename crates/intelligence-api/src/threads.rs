use crate::tasks::model::Context;
use crate::tasks::model::Message;
use crate::tasks::model::ModelChoice;
use crate::tasks::model::Part;
use crate::tasks::model::Scope;
use crate::tasks::model::Thread;
use crate::tasks::store::Link;
use serde::Deserialize;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use wordperch_core::db::Db;
use wordperch_core::thrown::Start;
use wordperch_core::utf16;

#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub parts: Vec<Part>,
    pub scope: Option<Scope>,
    pub line: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewThread {
    pub mode: String,
    #[serde(default)]
    pub book: Option<String>,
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
    pub mode: Option<String>,
    pub q: Option<String>,
    pub archived: bool,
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

pub const ACCOUNT_PREFIX: &str = "account:";

pub const ANSWERED: [&str; 3] = ["ask", "explain", "words"];

pub type AccountsOf<'a, D, R> = &'a dyn Fn(&<D as Db>::Conn) -> Result<R, <D as Db>::Failure>;
pub type SharedAccounts<D, R> = Arc<dyn Fn(&<D as Db>::Conn) -> Result<R, <D as Db>::Failure> + Send + Sync>;
pub type Answerer<D> =
    Arc<dyn Fn(Question) -> Pin<Box<dyn Future<Output = Result<Answer, <D as Db>::Failure>> + Send>> + Send + Sync>;
