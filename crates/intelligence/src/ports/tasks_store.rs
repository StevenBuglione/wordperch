use crate::tasks::model::AdminTasks;
use crate::tasks::model::Event;
use crate::tasks::model::Status;
use crate::tasks::model::StepKind;
use crate::tasks::model::Task;
use crate::tasks::model::TaskProvider;
use crate::tasks::model::Tasks as TaskList;
use crate::tasks::store::Handle;
use crate::tasks::store::Subscription;
use crate::tasks::store::Tasks;
use rusqlite::Connection;
use std::future::Future;
use std::sync::Arc;
use wordperch_intelligence_api::tasks::store::Link;
use wordperch_intelligence_api::tasks::store::Start;
use wordperch_store::Result;
use wordperch_store::Store;

impl wordperch_intelligence_api::tasks::store::Tasks<wordperch_store::Sqlite, crate::Intelligence> for Tasks {
    #[inline]
    fn new(store: Arc<Store>) -> Arc<Self> {
        Tasks::new(store)
    }
    #[inline]
    fn now(&self) -> i64 {
        Tasks::now(self)
    }
    #[inline]
    fn store(&self) -> &Arc<Store> {
        Tasks::store(self)
    }
    #[inline]
    fn announce(&self, reader: &str, event: Event) {
        self.announce(reader, event);
    }
    #[inline]
    fn running(&self, id: &str) -> Option<Arc<Handle>> {
        Tasks::running(self, id)
    }
    #[inline]
    fn start(self: &Arc<Self>, start: Start) -> Result<Arc<Handle>> {
        Tasks::start(self, start)
    }
    #[inline]
    fn run<T: Send>(
        &self,
        handle: &Arc<Handle>,
        work: impl Future<Output = Result<T>> + Send,
    ) -> impl std::future::Future<Output = Result<T>> + Send {
        Tasks::run(self, handle, work)
    }
    #[inline]
    fn within<T: Send, F, W>(
        self: &Arc<Self>,
        current: Option<&Arc<Handle>>,
        link: Option<&Link>,
        start: Start,
        work: W,
    ) -> impl std::future::Future<Output = Result<T>> + Send
    where
        W: FnOnce(Arc<Handle>) -> F + Send,
        F: Future<Output = Result<T>> + Send,
    {
        Tasks::within(self, current, link, start, work)
    }
    #[inline]
    fn list(&self, reader: &str) -> Result<TaskList> {
        Tasks::list(self, reader)
    }
    #[inline]
    fn get(&self, reader: &str, id: &str) -> Result<Option<Task>> {
        Tasks::get(self, reader, id)
    }
    #[inline]
    fn cancel(&self, reader: &str, id: &str) -> Result<Task> {
        Tasks::cancel(self, reader, id)
    }
    #[inline]
    fn admin(&self) -> Result<AdminTasks> {
        Tasks::admin(self)
    }
    #[inline]
    fn cancel_background(&self, id: &str) -> Result<Task> {
        Tasks::cancel_background(self, id)
    }
    #[inline]
    fn subscribe(&self, reader: &str) -> Result<Subscription> {
        Tasks::subscribe(self, reader)
    }
}

impl wordperch_intelligence_api::tasks::store::Handle<wordperch_store::Sqlite, crate::Intelligence> for Handle {
    #[inline]
    fn id(&self) -> String {
        Handle::id(self)
    }
    #[inline]
    fn stopped(&self) -> bool {
        Handle::stopped(self)
    }
    #[inline]
    fn running(&self, kind: StepKind, label: &str, count: Option<i32>) {
        Handle::running(self, kind, label, count);
    }
    #[inline]
    fn provider(&self, provider: TaskProvider) {
        Handle::provider(self, provider);
    }
    #[inline]
    fn text(&self, delta: &str) {
        Handle::text(self, delta);
    }
    #[inline]
    fn cancel(&self, by: &str) -> bool {
        Handle::cancel(self, by)
    }
    #[inline]
    fn end(&self, status: Status, problem: Option<&str>) {
        Handle::end(self, status, problem);
    }
}

impl wordperch_intelligence_api::tasks::store::Subscription<wordperch_store::Sqlite, crate::Intelligence>
    for Subscription
{
    #[inline]
    fn snapshot(&self) -> &Event {
        &self.snapshot
    }
    #[inline]
    fn next(&mut self) -> impl std::future::Future<Output = Option<Event>> + Send {
        Subscription::next(self)
    }
}

impl wordperch_intelligence_api::tasks::store::StoreCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn sweep(db: &Connection, now: i64) -> Result<usize> {
        crate::tasks::store::sweep(db, now)
    }
    #[inline]
    fn active_since(db: &Connection, millis: i64) -> Result<bool> {
        crate::tasks::store::active_since(db, millis)
    }
}
