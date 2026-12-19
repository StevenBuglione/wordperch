use crate::Hosts;
use crate::rules::ask::AskAnswer;
use crate::rules::ask::Draft as AskDraft;
use crate::rules::ask::Pending;
use crate::rules::ask::Prose;
use crate::rules::words::WordDraft;
use crate::tasks::model::TaskProvider;
use std::sync::Arc;
use wordperch_core::db::Db;

pub trait Choice<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn model(&self) -> &str;
    fn picking(self, reader: &str, picked: Option<&str>) -> Self;
    fn prose(&self) -> bool;
    fn provider(&self) -> TaskProvider;
    fn profile(&self) -> String;
}

pub trait ModelsCalls<D: Db, I: Hosts<D>> {
    fn finish(pending: Pending, drafted: Result<AskDraft, D::Failure>, strict: bool) -> Result<AskAnswer, D::Failure>;
    fn looked_up(
        phase: impl FnOnce(Result<WordDraft, String>) -> Result<(), String>,
        reply: Result<WordDraft, D::Failure>,
    ) -> Result<(), D::Failure>;
    fn prose(pending: Pending, written: Result<Prose, D::Failure>) -> Result<AskAnswer, D::Failure>;
    fn recheck(db: &D::Conn, reader: &str, book: &str, choice: Option<&I::Choice>) -> Result<(), D::Failure>;
    fn resolve(
        db: &D::Conn,
        reader: &str,
        book: &str,
        task: &str,
        requested: Option<&str>,
        routes: &[Arc<I::AccountRoute>],
    ) -> Result<Option<I::Choice>, D::Failure>;
}
