use crate::rules::study::StudyPage;
use crate::rules::study::StudyRequest;
use crate::study::operations::Operations;
use crate::study::operations::Ticket;
use std::sync::Arc;
use wordperch_intelligence_api::study::operations::Plan;
use wordperch_intelligence_api::study::operations::Prepared;
use wordperch_intelligence_api::study::operations::Save;
use wordperch_intelligence_api::study::operations::Status;
use wordperch_store::Result;

impl wordperch_intelligence_api::study::operations::Operations<wordperch_store::Sqlite, crate::Intelligence>
    for Operations
{
    #[inline]
    fn seal(&self, fields: &[&str]) -> String {
        Operations::seal(self, fields)
    }
    #[inline]
    fn session(&self, reader: &str, display: bool, digest: &[u8]) -> String {
        Operations::session(self, reader, display, digest)
    }
    #[inline]
    fn prepare(
        &self,
        reader: &str,
        session: &str,
        book: &str,
        request: &StudyRequest,
        plan: &Plan,
        now: i64,
    ) -> Result<Prepared> {
        Operations::prepare(self, reader, session, book, request, plan, now)
    }
    #[inline]
    fn lookup(
        &self,
        reader: &str,
        session: &str,
        id: &str,
        book: Option<&str>,
        preparation: Option<&str>,
        now: i64,
    ) -> Result<Option<Arc<Ticket>>> {
        Operations::lookup(self, reader, session, id, book, preparation, now)
    }
    #[inline]
    fn finish_quiz(&self, reader: &str, book: &str, edition: &str, page: &StudyPage, now: i64) {
        Operations::finish_quiz(self, reader, book, edition, page, now);
    }
    #[inline]
    fn invalidate(&self, reader: &str, book: Option<&str>, session: Option<&str>) -> Vec<String> {
        Operations::invalidate(self, reader, book, session)
    }
}

impl wordperch_intelligence_api::study::operations::Ticket<wordperch_store::Sqlite, crate::Intelligence> for Ticket {
    #[inline]
    fn account(&self) -> Option<&wordperch_intelligence_api::study::operations::Account> {
        self.account.as_ref()
    }
    #[inline]
    fn comparison_allowed(&self) -> bool {
        self.comparison_allowed
    }
    #[inline]
    fn book(&self) -> &str {
        &self.book
    }
    #[inline]
    fn request(&self) -> &StudyRequest {
        &self.request
    }
    #[inline]
    fn proof(&self) -> &str {
        &self.proof
    }
    #[inline]
    fn edition(&self) -> &str {
        &self.edition
    }
    #[inline]
    fn needs_confirmation(&self) -> bool {
        Ticket::needs_confirmation(self)
    }
    #[inline]
    fn confirmed(&self) -> bool {
        Ticket::confirmed(self)
    }
    #[inline]
    fn dispatched(&self) -> bool {
        Ticket::dispatched(self)
    }
    #[inline]
    fn final_grades(&self) -> Option<Vec<bool>> {
        Ticket::final_grades(self)
    }
    #[inline]
    fn ensure_live(&self, now: i64) -> Result<()> {
        Ticket::ensure_live(self, now)
    }
    #[inline]
    fn confirm(&self, token: Option<&str>, now: i64) -> Result<()> {
        Ticket::confirm(self, token, now)
    }
    #[inline]
    fn status(&self, cancel: bool) -> Status {
        Ticket::status(self, cancel)
    }
    #[inline]
    fn publish(&self, now: i64, commit: impl FnOnce() -> Result<StudyPage>) -> Result<StudyPage> {
        Ticket::publish(self, now, commit)
    }
    #[inline]
    fn completed(&self, now: i64) -> Result<StudyPage> {
        Ticket::completed(self, now)
    }
    #[inline]
    fn save(&self, input: &Save, now: i64, write: impl FnOnce(Option<&str>) -> Result<String>) -> Result<String> {
        Ticket::save(self, input, now, write)
    }
    #[inline]
    fn check_plan(&self, proof: &str, dispatch: bool, now: i64) -> Result<()> {
        Ticket::check_plan(self, proof, dispatch, now)
    }
    #[inline]
    fn acquire(&self, proof: &str, dispatch: bool, now: i64) -> Result<bool> {
        Ticket::acquire(self, proof, dispatch, now)
    }
    #[inline]
    fn wait(&self) -> impl Future<Output = Result<StudyPage>> + Send {
        Ticket::wait(self)
    }
    #[inline]
    fn fail(&self, stopped: bool) -> &'static str {
        Ticket::fail(self, stopped)
    }
    #[inline]
    fn finished(&self) -> bool {
        Ticket::finished(self)
    }
}
