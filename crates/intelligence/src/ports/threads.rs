use crate::tasks::model::ModelChoice;
use crate::tasks::model::SendResult;
use crate::tasks::model::Thread;
use crate::tasks::model::ThreadPage;
use crate::tasks::model::Threads as ThreadList;
use crate::tasks::store::Tasks;
use crate::threads::AccountsOf;
use crate::threads::Answerer;
use crate::threads::ReaderAccounts;
use crate::threads::SharedAccounts;
use crate::threads::Threads;
use rusqlite::Connection;
use std::sync::Arc;
use wordperch_intelligence_api::threads::Filter;
use wordperch_intelligence_api::threads::NewThread;
use wordperch_intelligence_api::threads::Outgoing;
use wordperch_intelligence_api::threads::Spoken;
use wordperch_intelligence_api::threads::ThreadChange;
use wordperch_store::Result;

impl wordperch_intelligence_api::threads::Threads<wordperch_store::Sqlite, crate::Intelligence> for Threads {
    #[inline]
    fn new(tasks: Arc<Tasks>) -> Self {
        Threads::new(tasks)
    }
    #[inline]
    fn tasks(&self) -> &Arc<Tasks> {
        Threads::tasks(self)
    }
    #[inline]
    fn create(
        &self,
        reader: &str,
        input: &NewThread,
        book_title: Option<&str>,
        id: &str,
        accounts: AccountsOf<'_>,
    ) -> Result<Thread> {
        Threads::create(self, reader, input, book_title, id, accounts)
    }
    #[inline]
    fn favor(&self, reader: &str, favorites: &[ModelChoice]) -> Result<()> {
        Threads::favor(self, reader, favorites)
    }
    #[inline]
    fn list(&self, db: &Connection, reader: &str, filter: &Filter, accounts: AccountsOf<'_>) -> Result<ThreadList> {
        Threads::list(self, db, reader, filter, accounts)
    }
    #[inline]
    fn page(&self, db: &Connection, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<ThreadPage> {
        Threads::page(self, db, reader, id, accounts)
    }
    #[inline]
    fn change(&self, reader: &str, id: &str, change: &ThreadChange, accounts: AccountsOf<'_>) -> Result<Thread> {
        Threads::change(self, reader, id, change, accounts)
    }
    #[inline]
    fn delete(&self, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<()> {
        Threads::delete(self, reader, id, accounts)
    }
    #[inline]
    fn stop(&self, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<Thread> {
        Threads::stop(self, reader, id, accounts)
    }
    #[inline]
    fn keep(&self, reader: &str, said: Spoken, accounts: AccountsOf<'_>) -> Result<Thread> {
        Threads::keep(self, reader, said, accounts)
    }
    #[inline]
    fn stop_task(&self, reader: &str, task: &str, accounts: AccountsOf<'_>) -> Result<bool> {
        Threads::stop_task(self, reader, task, accounts)
    }
    #[inline]
    fn send(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        input: &Outgoing,
        shared: &SharedAccounts,
        answer: Answerer,
    ) -> Result<SendResult> {
        Threads::send(self, reader, id, input, shared, answer)
    }
}

impl wordperch_intelligence_api::threads::ReaderAccounts<wordperch_store::Sqlite, crate::Intelligence>
    for ReaderAccounts
{
    #[inline]
    fn read(db: &Connection, reader: &str, ids: Vec<String>) -> Result<Self> {
        ReaderAccounts::read(db, reader, ids)
    }
}

impl wordperch_intelligence_api::threads::ThreadsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn chosen(db: &Connection, reader: &str) -> Result<Vec<(String, ModelChoice)>> {
        crate::threads::chosen(db, reader)
    }
    #[inline]
    fn recent(db: &Connection, reader: &str) -> Result<Vec<ModelChoice>> {
        crate::threads::recent(db, reader)
    }
    #[inline]
    fn messages(db: &Connection, thread: &str) -> Result<Vec<crate::tasks::model::Message>> {
        crate::threads::messages(db, thread)
    }
}
