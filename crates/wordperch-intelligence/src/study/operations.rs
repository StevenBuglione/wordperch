//! `StudyOperations`: the short-lived tickets a prepared study request runs on. A ticket holds the request, the proof
//! of what it was prepared from and its result; nothing supplied at run time replaces them. Tickets live in this
//! process only, at most 512 at once and 64 per reader, for two minutes; seals use a key drawn when it starts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tokio::sync::watch;
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::study::{StudyPage, StudyRequest};

use crate::tasks::wire::{Mode, Obj, Wire};

/// `staleStudy()`.
pub const STALE: &str = "intelligence_conflict";

/// How long a prepared ticket lives, in seconds.
pub const LIFETIME: i64 = 120;

fn stale<T>() -> Result<T> {
    Err(Error::Failure(STALE))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `StudyCost`: what a comparison on the reader's own account may cost them (#67).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudyCost {
    pub currency: Option<String>,
    pub estimate: Option<i64>,
    pub ceiling: Option<i64>,
    pub free: bool,
}

impl Wire for StudyCost {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .opt("currency", self.currency.as_deref())
            .opt("estimate", self.estimate)
            .opt("ceiling", self.ceiling)
            .def("free", self.free, !self.free)
            .done()
    }
}

/// The reader's own account a request is sent to, as a prepared request names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The route, its model and the revisions it was chosen under.
    pub choice: crate::gate::Choice,
    /// Who pays (`connections.payer`): `personal-credits`, `chatgpt-plan`, …
    pub payer: String,
}

/// `StudyPlan` as a ticket keeps it: never the work itself, which the caller holds for this request only.
#[derive(Debug, Clone)]
pub struct Plan {
    pub preview: StudyPage,
    pub edition: String,
    pub proof: String,
    pub account: Option<Account>,
    pub dispatch: bool,
    pub comparison_allowed: bool,
    pub cost: Option<StudyCost>,
}

/// `PreparedStudy`, written with every field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub operation_id: String,
    pub preparation_id: String,
    pub expires_at: i64,
    pub task: String,
    pub recipient: String,
    pub model: Option<String>,
    pub destination: String,
    pub billing: String,
    pub through_chapter: Option<i32>,
    pub excerpts: usize,
    pub preview: Option<StudyPage>,
    pub model_id: Option<String>,
    pub supports_saving: bool,
    pub comparison_allowed: bool,
    pub compare_to: Option<String>,
    pub cost: Option<StudyCost>,
    pub confirmation: Option<String>,
}

impl Wire for Prepared {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("operationId", self.operation_id.as_str())
            .put("preparationId", self.preparation_id.as_str())
            .put("expiresAt", self.expires_at)
            .put("task", self.task.as_str())
            .put("recipient", self.recipient.as_str())
            .opt("model", self.model.as_deref())
            .put("destination", self.destination.as_str())
            .put("billing", self.billing.as_str())
            .opt("throughChapter", self.through_chapter)
            .def("excerpts", self.excerpts, self.excerpts == 0)
            .def("includesNoteBody", false, true)
            .def("needs", Value::Array(Vec::new()), true)
            .nested("preview", self.preview.as_ref(), mode)
            .opt("modelId", self.model_id.as_deref())
            .def("supportsSaving", self.supports_saving, !self.supports_saving)
            .opt("cachedModel", None::<Value>)
            .def("comparisonAllowed", self.comparison_allowed, !self.comparison_allowed)
            .opt("compareTo", self.compare_to.as_deref())
            .nested("cost", self.cost.as_ref(), mode)
            .opt("confirmation", self.confirmation.as_deref())
            .done()
    }
}

/// `StudyOperation`: a ticket's state, by its operation id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub operation: String,
    pub status: &'static str,
}

impl Wire for Status {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("operation", self.operation.as_str())
            .put("status", self.status)
            .done()
    }
}

/// `StudySave`: which block of a finished result to keep, and how.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Save {
    pub operation_id: String,
    pub block: i32,
    pub format: String,
}

/// `StudyRun`: the two ids a prepared request runs by, and a paid comparison's confirmation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Run {
    pub operation_id: String,
    pub preparation_id: String,
    #[serde(default)]
    pub confirmation: Option<String>,
}

/// The process's tickets (`StudyOperations`).
#[derive(Debug)]
pub struct Operations {
    key: [u8; 32],
    entries: Mutex<HashMap<(String, String), Arc<Ticket>>>,
}

impl Operations {
    /// Tickets sealed with a key drawn now.
    pub fn new() -> Result<Self> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|_| Error::Internal("no randomness for the study key"))?;
        Ok(Self {
            key,
            entries: Mutex::new(HashMap::new()),
        })
    }

    /// `seal(fields)`: base64url without padding of HMAC-SHA256 over the fields as a JSON array.
    pub fn seal(&self, fields: &[&str]) -> String {
        let signed = serde_json::to_string(fields).unwrap_or_default();
        wordperch_crypto::tokens::study_seal(&self.key, &signed)
    }

    /// The seal of a reader's session (`Grant.studySession()`): `reader` or `display`, and the session's verifier.
    pub fn session(&self, reader: &str, display: bool, digest: &[u8]) -> String {
        use base64::Engine as _;
        let verifier = base64::engine::general_purpose::STANDARD.encode(digest);
        self.seal(&[reader, if display { "display" } else { "reader" }, &verifier])
    }

    fn prune(entries: &mut HashMap<(String, String), Arc<Ticket>>, now: i64) {
        entries.retain(|_, ticket| {
            let live = ticket.expires > now;
            if !live {
                ticket.expire();
            }
            live
        });
    }

    /// `prepare`: the ticket for `request`, made now or the one already made for the same request and proof.
    pub fn prepare(
        &self,
        reader: &str,
        session: &str,
        book: &str,
        request: &StudyRequest,
        plan: &Plan,
        now: i64,
    ) -> Result<Prepared> {
        let mut entries = lock(&self.entries);
        Self::prune(&mut entries, now);
        let id = request.operation_id.clone().ok_or(Error::Failure("invalid_question"))?;
        let key = (reader.to_owned(), id.clone());
        if let Some(previous) = entries.get(&key) {
            previous.matches(session, Some(book), None)?;
            if *request != previous.request || plan.proof != previous.proof {
                return stale();
            }
            return previous.describe(plan, now);
        }
        if entries.len() >= 512 || entries.keys().filter(|(r, _)| r == reader).count() >= 64 {
            return Err(Error::Failure("local_provider_busy"));
        }
        let original = match request.compare_to.as_ref().filter(|_| plan.dispatch) {
            Some(first) => Some(
                entries
                    .get(&(reader.to_owned(), first.clone()))
                    .cloned()
                    .ok_or(Error::Failure(STALE))?,
            ),
            None => None,
        };
        let ticket = Arc::new(Ticket::new(
            session,
            book,
            request,
            plan,
            now + LIFETIME,
            original.clone(),
        )?);
        if let Some(original) = &original {
            original.claim_comparison(&id, now)?;
        }
        let prepared = ticket.describe(plan, now)?;
        entries.insert(key, ticket);
        Ok(prepared)
    }

    /// `lookup`: the reader's ticket, if it was made in this session (and for `book`, from `preparation`).
    pub fn lookup(
        &self,
        reader: &str,
        session: &str,
        id: &str,
        book: Option<&str>,
        preparation: Option<&str>,
        now: i64,
    ) -> Result<Option<Arc<Ticket>>> {
        let mut entries = lock(&self.entries);
        Self::prune(&mut entries, now);
        let Some(ticket) = entries.get(&(reader.to_owned(), id.to_owned())).cloned() else {
            return Ok(None);
        };
        ticket.matches(session, book, preparation)?;
        Ok(Some(ticket))
    }

    /// `finishQuiz`: a finished round's grades stay on its tickets until they expire, so Back shows them.
    pub fn finish_quiz(&self, reader: &str, book: &str, edition: &str, page: &StudyPage, now: i64) {
        let Some(round) = &page.session else { return };
        if page.questions.is_empty() || page.results.len() != page.questions.len() {
            return;
        }
        let mut entries = lock(&self.entries);
        Self::prune(&mut entries, now);
        for ((r, _), ticket) in entries.iter() {
            if r == reader && ticket.book == book && ticket.edition == edition {
                ticket.finish_quiz(round, &page.results);
            }
        }
    }

    /// `invalidate`: the reader's tickets (for `book`, or made in `session`) end now; their operation ids.
    pub fn invalidate(&self, reader: &str, book: Option<&str>, session: Option<&str>) -> Vec<String> {
        let mut removed = Vec::new();
        lock(&self.entries).retain(|(r, id), ticket| {
            let matches =
                r == reader && book.is_none_or(|b| b == ticket.book) && session.is_none_or(|s| s == ticket.session);
            if matches {
                ticket.expire();
                removed.push(id.clone());
            }
            !matches
        });
        removed
    }
}

/// What a ticket's run left: its page, or why it has none.
type Outcome = Option<std::result::Result<StudyPage, ()>>;

#[derive(Debug)]
struct State {
    status: &'static str,
    confirmed: bool,
    compared_by: Option<String>,
    dispatched: bool,
    quiz_session: Option<String>,
    final_grades: Option<Vec<bool>>,
    invalidated: bool,
    saves: HashMap<Save, String>,
}

/// One prepared request (`StudyOperations.Ticket`).
#[derive(Debug)]
pub struct Ticket {
    session: String,
    pub book: String,
    pub request: StudyRequest,
    pub expires: i64,
    original: Option<Arc<Ticket>>,
    pub proof: String,
    pub comparison_allowed: bool,
    pub account: Option<Account>,
    pub edition: String,
    dispatch: bool,
    cost: Option<StudyCost>,
    preparation: String,
    confirmation: Option<String>,
    state: Mutex<State>,
    result: watch::Sender<Outcome>,
}

impl Ticket {
    fn new(
        session: &str,
        book: &str,
        request: &StudyRequest,
        plan: &Plan,
        expires: i64,
        original: Option<Arc<Ticket>>,
    ) -> Result<Self> {
        let paid = plan.account.as_ref().is_some_and(|a| a.choice.route.paid);
        let confirmation = if request.compare_to.is_some() && plan.dispatch && paid {
            Some(wordperch_accounts::uuid()?)
        } else {
            None
        };
        Ok(Self {
            session: session.to_owned(),
            book: book.to_owned(),
            request: request.clone(),
            expires,
            original,
            proof: plan.proof.clone(),
            comparison_allowed: plan.comparison_allowed,
            account: plan.account.clone(),
            edition: plan.edition.clone(),
            dispatch: plan.dispatch,
            cost: plan.cost.clone(),
            preparation: wordperch_accounts::uuid()?,
            confirmation,
            state: Mutex::new(State {
                status: "prepared",
                confirmed: false,
                compared_by: None,
                dispatched: false,
                quiz_session: None,
                final_grades: None,
                invalidated: false,
                saves: HashMap::new(),
            }),
            result: watch::channel(None).0,
        })
    }

    fn operation(&self) -> String {
        self.request.operation_id.clone().unwrap_or_default()
    }

    /// `match`: the session that made it, and the book and preparation when named.
    fn matches(&self, session: &str, book: Option<&str>, preparation: Option<&str>) -> Result<()> {
        if session != self.session
            || book.is_some_and(|b| b != self.book)
            || preparation.is_some_and(|p| p != self.preparation)
        {
            return stale();
        }
        Ok(())
    }

    /// Whether this ticket's comparison needs the reader's confirmation of its cost.
    pub fn needs_confirmation(&self) -> bool {
        self.confirmation.is_some()
    }

    /// Whether the reader confirmed a paid comparison's cost.
    pub fn confirmed(&self) -> bool {
        lock(&self.state).confirmed
    }

    /// Whether the run sent anything to a model.
    pub fn dispatched(&self) -> bool {
        lock(&self.state).dispatched
    }

    /// Marks the run as sent: its receipt is settled with the result.
    pub fn dispatch_now(&self) {
        lock(&self.state).dispatched = true;
    }

    /// A finished quiz's grades, while the ticket lives.
    pub fn final_grades(&self) -> Option<Vec<bool>> {
        lock(&self.state).final_grades.clone()
    }

    fn live(&self, state: &State, now: i64) -> Result<()> {
        if state.invalidated || now >= self.expires || state.status == "cancelled" || state.status == "failed" {
            return stale();
        }
        Ok(())
    }

    /// `ensureLive`.
    pub fn ensure_live(&self, now: i64) -> Result<()> {
        self.live(&lock(&self.state), now)
    }

    /// `confirm(token)`: a wrong token ends the preparation; none leaves a paid comparison unconfirmed.
    pub fn confirm(&self, token: Option<&str>, now: i64) -> Result<()> {
        let mut state = lock(&self.state);
        self.live(&state, now)?;
        let Some(token) = token else { return Ok(()) };
        let right = self
            .confirmation
            .as_deref()
            .is_some_and(|c| wordperch_crypto::tokens::same(c.as_bytes(), token.as_bytes()));
        if !right {
            self.cancel(&mut state);
            return stale();
        }
        state.confirmed = true;
        Ok(())
    }

    fn claim_comparison(&self, id: &str, now: i64) -> Result<()> {
        let mut state = lock(&self.state);
        self.live(&state, now)?;
        if state.compared_by.as_deref().is_some_and(|c| c != id) {
            return Err(Error::Failure("intelligence_comparison_used"));
        }
        state.compared_by = Some(id.to_owned());
        Ok(())
    }

    fn release_comparison(&self, id: &str) {
        let mut state = lock(&self.state);
        if state.compared_by.as_deref() == Some(id) {
            state.compared_by = None;
        }
    }

    fn released(&self, state: &State) {
        if !state.dispatched
            && let Some(original) = &self.original
        {
            original.release_comparison(&self.operation());
        }
    }

    fn finish_quiz(&self, round: &str, grades: &[bool]) {
        let mut state = lock(&self.state);
        if state.quiz_session.as_deref() == Some(round) && !state.invalidated {
            state.final_grades = Some(grades.to_vec());
        }
    }

    /// `describe(plan)`: what the reader is shown before it runs.
    fn describe(&self, plan: &Plan, now: i64) -> Result<Prepared> {
        self.ensure_live(now)?;
        if plan.dispatch && !self.dispatch {
            return stale();
        }
        let dispatch = plan.dispatch;
        let preview = &plan.preview;
        let mode = self.request.mode.clone();
        let mut prepared = Prepared {
            operation_id: self.operation(),
            preparation_id: self.preparation.clone(),
            expires_at: self.expires,
            supports_saving: mode == "explain" || mode == "recap",
            task: mode,
            recipient: "WordPerch".into(),
            model: None,
            destination: "source".into(),
            billing: "none".into(),
            through_chapter: preview.up_to,
            excerpts: if dispatch {
                self.request.excerpt_count(preview)
            } else {
                0
            },
            preview: (dispatch && preview.preparing).then(|| preview.clone()),
            model_id: None,
            comparison_allowed: self.comparison_allowed && plan.comparison_allowed,
            compare_to: self.request.compare_to.clone(),
            cost: None,
            confirmation: None,
        };
        if let Some(account) = self.account.as_ref().filter(|_| dispatch) {
            let route = &account.choice.route;
            prepared.recipient.clone_from(&route.provider.label);
            prepared.destination.clone_from(&route.recipient);
            prepared.billing.clone_from(&account.payer);
            prepared.model = Some(account.choice.model.clone());
            prepared.model_id = Some(route.provider.id.clone());
            prepared.cost = if route.provider.free {
                Some(StudyCost {
                    free: true,
                    ..StudyCost::default()
                })
            } else {
                self.cost.clone()
            };
            prepared.confirmation.clone_from(&self.confirmation);
        }
        Ok(prepared)
    }

    fn cancel(&self, state: &mut State) {
        if state.status == "prepared" || state.status == "running" {
            state.status = "cancelled";
            self.result.send_replace(Some(Err(())));
            self.released(state);
        }
    }

    /// `status(cancel)`.
    pub fn status(&self, cancel: bool) -> Status {
        let mut state = lock(&self.state);
        if cancel {
            self.cancel(&mut state);
        }
        Status {
            operation: self.operation(),
            status: state.status,
        }
    }

    fn expire(&self) {
        let mut state = lock(&self.state);
        state.invalidated = true;
        state.final_grades = None;
        self.cancel(&mut state);
    }

    /// `publish(commit)`: the running request's page, committed and kept as its result.
    pub fn publish(&self, now: i64, commit: impl FnOnce() -> Result<StudyPage>) -> Result<StudyPage> {
        let mut state = lock(&self.state);
        self.live(&state, now)?;
        if state.status != "running" {
            return stale();
        }
        let page = commit()?;
        if page.mode == "quiz" {
            state.quiz_session.clone_from(&page.session);
        }
        state.status = "completed";
        self.result.send_replace(Some(Ok(page.clone())));
        Ok(page)
    }

    /// `completed()`: the finished result, or stale when there is none yet.
    pub fn completed(&self, now: i64) -> Result<StudyPage> {
        self.ensure_live(now)?;
        match &*self.result.borrow() {
            Some(Ok(page)) => Ok(page.clone()),
            _ => stale(),
        }
    }

    /// `save(input, write)`: a block of the finished result kept once; a replay gets the note it made.
    pub fn save(&self, input: &Save, now: i64, write: impl FnOnce(Option<&str>) -> Result<String>) -> Result<String> {
        let mut state = lock(&self.state);
        self.live(&state, now)?;
        if state.status != "completed" {
            return stale();
        }
        let note = write(state.saves.get(input).map(String::as_str))?;
        state.saves.insert(input.clone(), note.clone());
        Ok(note)
    }

    /// `checkPlan(plan)`: a prepared ticket runs only what it was prepared from.
    pub fn check_plan(&self, proof: &str, dispatch: bool, now: i64) -> Result<()> {
        let state = lock(&self.state);
        self.live(&state, now)?;
        if state.status == "prepared" && (self.proof != proof || !self.dispatch && dispatch) {
            return stale();
        }
        Ok(())
    }

    /// `acquire`: whether this request runs the ticket, rather than waiting for the one that does.
    pub fn acquire(&self, proof: &str, dispatch: bool, now: i64) -> Result<bool> {
        let mut state = lock(&self.state);
        self.live(&state, now)?;
        if state.status != "prepared" {
            return Ok(false);
        }
        if self.proof != proof || !self.dispatch && dispatch {
            return stale();
        }
        state.status = "running";
        Ok(true)
    }

    /// The result another request is making: its page, or stale when it fails.
    pub async fn wait(&self) -> Result<StudyPage> {
        let mut result = self.result.subscribe();
        let outcome = result
            .wait_for(Option::is_some)
            .await
            .map_err(|_| Error::Failure(STALE))?;
        match &*outcome {
            Some(Ok(page)) => Ok(page.clone()),
            _ => stale(),
        }
    }

    /// The run failed: a running ticket ends `failed` (`cancelled` when it was stopped). The state it ended in.
    pub fn fail(&self, stopped: bool) -> &'static str {
        let mut state = lock(&self.state);
        if state.status == "running" {
            state.status = if stopped { "cancelled" } else { "failed" };
        }
        if self.result.borrow().is_none() {
            self.result.send_replace(Some(Err(())));
        }
        self.released(&state);
        state.status
    }

    /// Whether the run already left its result.
    pub fn finished(&self) -> bool {
        self.result.borrow().is_some()
    }
}
