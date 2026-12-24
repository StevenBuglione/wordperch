use crate::assistant::models::Choice;
use crate::rules::ask::AskAnswer;
use crate::rules::ask::Draft as AskDraft;
use crate::rules::ask::Pending;
use crate::rules::ask::Prose;
use crate::rules::words::WordDraft;
use crate::tasks::model::TaskProvider;
use rusqlite::Connection;
use std::sync::Arc;
use wordperch_intelligence_api::assistant::models::{Chat, Filled, Form, Runner};
use wordperch_providers_api::Hosts;
use wordperch_store::{Result, Sqlite};

impl<P: Hosts<Sqlite>> wordperch_intelligence_api::assistant::models::Choice<Sqlite, P> for Choice<P> {
    #[inline]
    fn route(&self) -> &Arc<P::AccountRoute> {
        &self.route
    }
    #[inline]
    fn gate(&self) -> &crate::gate::Choice {
        &self.gate
    }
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

impl<P: Hosts<Sqlite>> wordperch_intelligence_api::assistant::models::ModelsCalls<Sqlite, crate::Intelligence, P>
    for crate::Intelligence
{
    type Choice = Choice<P>;

    fn run_answer<C: wordperch_intelligence_api::config::Config<Sqlite>>(
        runner: &Runner<'_, Sqlite, crate::Intelligence>,
        choice: &Choice<P>,
        task: &str,
        brief: &crate::rules::ask::Brief,
        subject: Option<&str>,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<AskDraft>> + Send {
        let local = crate::assistant::models::Runner {
            gated: runner.gated,
            reader: runner.reader,
            book: runner.book,
        };
        async move { local.answer::<C, P>(choice, task, brief, subject, operation).await }
    }
    fn run_chat<C: wordperch_intelligence_api::config::Config<Sqlite>>(
        runner: &Runner<'_, Sqlite, crate::Intelligence>,
        choice: &Choice<P>,
        chat: Chat,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<Prose>> + Send {
        let local = crate::assistant::models::Runner {
            gated: runner.gated,
            reader: runner.reader,
            book: runner.book,
        };
        async move { local.chat::<C, P>(choice, chat, operation).await }
    }
    fn run_form<C: wordperch_intelligence_api::config::Config<Sqlite>>(
        runner: &Runner<'_, Sqlite, crate::Intelligence>,
        choice: &Choice<P>,
        form: Form,
    ) -> impl Future<Output = Result<Filled>> + Send {
        let local = crate::assistant::models::Runner {
            gated: runner.gated,
            reader: runner.reader,
            book: runner.book,
        };
        async move { local.fill::<C, P>(choice, form).await }
    }
    fn run_word<C: wordperch_intelligence_api::config::Config<Sqlite>>(
        runner: &Runner<'_, Sqlite, crate::Intelligence>,
        choice: &Choice<P>,
        word: &str,
        sentence: &str,
        language: Option<&str>,
        operation: Option<&str>,
    ) -> impl Future<Output = Result<WordDraft>> + Send {
        let local = crate::assistant::models::Runner {
            gated: runner.gated,
            reader: runner.reader,
            book: runner.book,
        };
        async move { local.word::<C, P>(choice, word, sentence, language, operation).await }
    }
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
    fn recheck(db: &Connection, reader: &str, book: Option<&str>, choice: Option<&Choice<P>>) -> Result<()> {
        crate::assistant::models::recheck(db, reader, book, choice)
    }
    #[inline]
    fn resolve(
        db: &Connection,
        reader: &str,
        book: Option<&str>,
        task: &str,
        requested: Option<&str>,
        routes: &[Arc<P::AccountRoute>],
    ) -> Result<Option<Choice<P>>> {
        crate::assistant::models::resolve(db, reader, book, task, requested, routes)
    }
}
