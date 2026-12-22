use crate::Hosts;
use crate::rules::ask::AskAnswer;
use crate::rules::ask::Draft as AskDraft;
use crate::rules::ask::Pending;
use crate::rules::ask::Prose;
use crate::rules::words::WordDraft;
use crate::tasks::model::TaskProvider;
use std::sync::Arc;
use wordperch_core::db::Db;

pub trait Choice<D: Db, I: Hosts<D>>: Clone + Send + Sync + Sized + std::fmt::Debug + 'static {
    fn route(&self) -> &Arc<I::AccountRoute>;
    fn gate(&self) -> &crate::gate::Choice;
    fn model(&self) -> &str;
    #[must_use]
    fn picking(self, reader: &str, picked: Option<&str>) -> Self;
    fn prose(&self) -> bool;
    fn provider(&self) -> TaskProvider;
    fn profile(&self) -> String;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub question: String,
    pub earlier: Vec<crate::providers::task::Turn>,
}

pub trait ModelsCalls<D: Db, I: Hosts<D>> {
    fn run_answer<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &I::Choice,
        task: &str,
        brief: &crate::rules::ask::Brief,
        subject: Option<&str>,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<AskDraft, D::Failure>> + Send;
    fn run_prose<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &I::Choice,
        brief: &crate::rules::ask::Brief,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<Prose, D::Failure>> + Send;
    fn run_chat<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &I::Choice,
        chat: Chat,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<Prose, D::Failure>> + Send;
    fn run_word<C: crate::config::Config<D>>(
        runner: &Runner<'_, D, I>,
        choice: &I::Choice,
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
    fn recheck(db: &D::Conn, reader: &str, book: Option<&str>, choice: Option<&I::Choice>) -> Result<(), D::Failure>;
    fn resolve(
        db: &D::Conn,
        reader: &str,
        book: Option<&str>,
        task: &str,
        requested: Option<&str>,
        routes: &[Arc<I::AccountRoute>],
    ) -> Result<Option<I::Choice>, D::Failure>;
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
