use crate::Hosts;
use crate::gate::Usage;
use crate::rules::ask::AskAnswer;
use crate::rules::ask::Draft as AskDraft;
use crate::rules::ask::Pending;
use crate::rules::ask::Prose;
use crate::rules::history::History;
use crate::rules::words::WordDraft;
use crate::tasks::model::TaskProvider;
use serde_json::Value;
use std::sync::Arc;
use wordperch_core::db::Db;
use wordperch_providers_api::task::Written;

pub trait Choice<D: Db, P: wordperch_providers_api::Hosts<D>>:
    Clone + Send + Sync + Sized + std::fmt::Debug + 'static
{
    fn route(&self) -> &Arc<P::AccountRoute>;
    fn gate(&self) -> &crate::gate::Choice;
    fn model(&self) -> &str;
    #[must_use]
    fn picking(self, reader: &str, picked: Option<&str>) -> Self;
    fn prose(&self) -> bool;
    fn provider(&self) -> TaskProvider;
    fn profile(&self) -> String;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chat {
    pub title: String,
    pub question: String,
    pub history: History,
    pub about: Option<String>,
    pub several: bool,
    pub known: Option<String>,
    pub notes: Option<String>,
    pub passages: Vec<String>,
    pub aloud: Option<wordperch_providers_api::task::Aloud>,
    pub drawing: Option<wordperch_providers_api::task::Drawing>,
}

pub const TIDY: &str = "tidy";
pub const PLACE: &str = "place_book";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub task: &'static str,
    pub title: String,
    pub written: Written,
    pub passages: Vec<String>,
    pub operation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub answer: Value,
    pub usage: Usage,
}

pub trait ModelsCalls<D: Db, I: Hosts<D>, P: wordperch_providers_api::Hosts<D>> {
    type Choice: Choice<D, P>;

    fn run_answer<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &Self::Choice,
        task: &str,
        brief: &crate::rules::ask::Brief,
        subject: Option<&str>,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<AskDraft, D::Failure>> + Send;
    fn run_chat<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &Self::Choice,
        chat: Chat,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<Prose, D::Failure>> + Send;
    fn run_form<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &Self::Choice,
        form: Form,
    ) -> impl Future<Output = Result<Filled, D::Failure>> + Send;
    fn run_word<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &Self::Choice,
        word: &str,
        sentence: &str,
        language: Option<&str>,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<WordDraft, D::Failure>> + Send;
    fn finish(pending: Pending, drafted: Result<AskDraft, D::Failure>, strict: bool) -> Result<AskAnswer, D::Failure>;
    fn looked_up(
        phase: impl FnOnce(Result<WordDraft, String>) -> Result<(), String>,
        reply: Result<WordDraft, D::Failure>,
    ) -> Result<(), D::Failure>;
    fn prose(pending: Pending, written: Result<Prose, D::Failure>) -> Result<AskAnswer, D::Failure>;
    fn recheck(db: &D::Conn, reader: &str, book: Option<&str>, choice: Option<&Self::Choice>)
    -> Result<(), D::Failure>;
    fn resolve(
        db: &D::Conn,
        reader: &str,
        book: Option<&str>,
        task: &str,
        requested: Option<&str>,
        routes: &[Arc<P::AccountRoute>],
    ) -> Result<Option<Self::Choice>, D::Failure>;
}

pub struct Runner<'a, D: Db, I: Hosts<D>> {
    pub gated: crate::gate::Gated<'a, D, I>,
    pub reader: &'a str,
    pub book: Option<&'a str>,
}

impl<D: Db, I: Hosts<D>> Clone for Runner<'_, D, I> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Db, I: Hosts<D>> Copy for Runner<'_, D, I> {}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Runner<'_, D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner")
            .field("reader", &self.reader)
            .field("book", &self.book)
            .finish_non_exhaustive()
    }
}
