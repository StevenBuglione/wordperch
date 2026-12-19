use crate::assistant::models::Choice;
use crate::providers::routes::AccountRoute;
use crate::rules::ask::AskAnswer;
use crate::rules::ask::Draft as AskDraft;
use crate::rules::ask::Pending;
use crate::rules::ask::Prose;
use crate::rules::words::WordDraft;
use crate::tasks::model::TaskProvider;
use rusqlite::Connection;
use std::sync::Arc;
use wordperch_store::Result;

impl wordperch_intelligence_api::assistant::models::Choice<wordperch_store::Sqlite, crate::Intelligence> for Choice {
    #[inline]
    fn model(&self) -> &str {
        Choice::model(self)
    }
    #[inline]
    fn picking(self, reader: &str, picked: Option<&str>) -> Self {
        Choice::picking(self, reader, picked)
    }
    #[inline]
    fn prose(&self) -> bool {
        Choice::prose(self)
    }
    #[inline]
    fn provider(&self) -> TaskProvider {
        Choice::provider(self)
    }
    #[inline]
    fn profile(&self) -> String {
        Choice::profile(self)
    }
}

impl wordperch_intelligence_api::assistant::models::ModelsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn finish(pending: Pending, drafted: Result<AskDraft>, strict: bool) -> Result<AskAnswer> {
        crate::assistant::models::finish(pending, drafted, strict)
    }
    #[inline]
    fn looked_up(
        phase: impl FnOnce(std::result::Result<WordDraft, String>) -> std::result::Result<(), String>,
        reply: Result<WordDraft>,
    ) -> Result<()> {
        crate::assistant::models::looked_up(phase, reply)
    }
    #[inline]
    fn prose(pending: Pending, written: Result<Prose>) -> Result<AskAnswer> {
        crate::assistant::models::prose(pending, written)
    }
    #[inline]
    fn recheck(db: &Connection, reader: &str, book: &str, choice: Option<&Choice>) -> Result<()> {
        crate::assistant::models::recheck(db, reader, book, choice)
    }
    #[inline]
    fn resolve(
        db: &Connection,
        reader: &str,
        book: &str,
        task: &str,
        requested: Option<&str>,
        routes: &[Arc<AccountRoute>],
    ) -> Result<Option<Choice>> {
        crate::assistant::models::resolve(db, reader, book, task, requested, routes)
    }
}
