//! The checks every model call passes before anything leaves the server, and its receipt (Kotlin `Library.runLocal`
//! and `dispatchLocal`, `Intelligence.record`, `check`, `settle`, `refuse`, `withdraw`, `report` and
//! `SpendConsents.reserve`): one AI task per call, a receipt written at the dispatch boundary after the reader's
//! limits, consent and spend bound are checked in the same transaction, and settled by how the call went.
//!
//! Only a reader's own account route is gated here ([`Choice`]); this server's own models are not ported. A
//! [`Provider`] runs the call. It calls [`Receipt::sending`] at the moment it would send, which is where the gate
//! checks and records; nothing is recorded for a call that never got that far. [`scripted`] is a provider that sends
//! nothing, for tests.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, Result};

use crate::preferences;
use crate::providers::{TaskRequest, TaskResult};
use crate::tasks::model::{Origin, Sent, StepKind, TaskKind, TaskProvider};
use crate::tasks::problems::STOPPED;
use crate::tasks::store::{Handle, Link, Start, Tasks};

pub mod scripted;

pub const DAY: i64 = 86_400;
pub const MONTH: i64 = 30 * DAY;
const RETENTION: i64 = MONTH;
pub const CURRENCY: &str = "USD";
/// `ReaderOpenCode.FREE_TERMS_REQUIRED`.
pub const FREE_TERMS_REQUIRED: &str = "openrouter_free_consent_required";
/// `ReaderOpenCode.SPEND_LIMITS_REQUIRED`.
pub const SPEND_LIMITS_REQUIRED: &str = "openrouter_spend_limits_required";
const CHARGES: [&str; 5] = ["none", "allowance", "estimate", "confirmed", "unknown"];

/// The providers that send text off the server on the reader's own key, and whether each is metered
/// (`SpendConsents.known`).
const KNOWN: [(&str, bool); 2] = [("openrouter", true), ("openai", false)];

fn metered(provider: &str) -> Option<bool> {
    KNOWN.iter().find(|(p, _)| *p == provider).map(|(_, m)| *m)
}

/// A reader's own account route (`AccountRoute`), as the gate needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The provider's id: `openrouter`, `claude`, `codex`. Its receipts' destination and provider.
    pub id: String,
    /// What a call costs if it runs: `none`, `allowance` or `unknown` until the provider reports usage.
    pub charge: String,
    /// Whether the reader pays for a call (a comparison then needs their confirmation).
    pub paid: bool,
    /// Readers' OpenCode route: Free models only, and its own missing step named.
    pub free_terms: bool,
    /// How Activity shows who answers.
    pub provider: TaskProvider,
    /// Who it sends to, for "sent to …" (`declaration.recipient`).
    pub recipient: String,
}

/// `LocalChoice` for an account: the route, the model the reader picked (#241), and the revisions of their settings
/// and the book's privacy the choice was made under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub route: Route,
    pub model: String,
    pub preferences: i64,
    pub book: i64,
    /// The capability's task: `ask`, `explain`, …
    pub task: String,
}

/// A comparison's ticket: whether its cost needs the reader's confirmation, and whether they gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub needs_confirmation: bool,
    pub confirmed: bool,
}

/// One call through the gate.
#[derive(Debug, Clone)]
pub struct Call {
    pub reader: String,
    pub book: String,
    pub task: String,
    pub choice: Choice,
    /// The operation id: the task's id and the receipt's. A fresh one when `None`.
    pub operation: Option<String>,
    /// What Activity calls it: the question, the word or the person.
    pub title: Option<String>,
    /// The receipt this call is compared with, and its ticket.
    pub compares: Option<(String, Ticket)>,
    /// The study ticket the call runs for (`ticket` in Kotlin's `dispatchLocal`). Its receipt then stays open past
    /// the call, whatever happens: the ticket settles it when its page is kept (`completed`, or `sources` when none of
    /// the set was accepted) or when its run fails. The ticket is marked sent as the receipt is written.
    pub study: Option<Arc<crate::study::operations::Ticket>>,
}

/// What a provider reports a call cost (`ReportedUsage`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_units: Option<i64>,
    pub output_units: Option<i64>,
    /// In millionths of the currency.
    pub cost: Option<i64>,
    pub currency: Option<String>,
    pub estimated: bool,
    pub reference: Option<String>,
    pub model: Option<String>,
}

/// How a provider's call ended, for its receipt (`TaskReceipt.Outcome`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Answered, with what it cost; the receipt stays open until the answer is published.
    Finished(Usage),
    /// The provider ran it and it failed.
    Rejected(Usage),
    /// Cancelled or unclear, billed as the provider's own record says.
    Reconciled(Usage),
    /// The provider said it didn't run it.
    Refused,
    /// Nothing was sent.
    Unsent,
    /// Nobody knows whether it ran.
    Unknown,
}

/// What a request sends, as the task records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub passages: i32,
    /// The model it asks for.
    pub model: String,
}

/// The receipt a provider holds while it runs a call (`TaskReceipt`).
pub trait Receipt: Send + Sync {
    /// Checks and records the call, at the moment it would be sent. Fails when it may not be.
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>>;
    /// The reader's spend bound reserved for this call, in millionths, once [`Receipt::sending`] passed.
    fn ceiling(&self) -> Option<i64>;
    /// The provider's own id for the request, kept as soon as it is known.
    fn reference(&self, id: &str);
    /// How the call ended.
    fn settle(&self, outcome: Outcome);
    /// The task the call runs as: its text, reasoning and tool calls stream onto it.
    fn task(&self) -> &Arc<Handle>;
}

/// The text a provider answered with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
}

/// A reader's AI account's runner (`AccountRoute.run`): sends `request` once the receipt allows it.
pub trait Provider: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: &'a Request,
        receipt: &'a dyn Receipt,
    ) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>>;
}

/// `UsageSummary.stoppedBy` without spend: the request limit that stops every request now.
fn stopped_by(db: &Connection, reader: &str, now: i64) -> Result<Option<&'static str>> {
    let limits = wordperch_accounts::permissions::read(db, reader)?;
    let (day, month): (i64, i64) = db.query_row(
        "SELECT COALESCE(SUM(started_at>?2),0), COUNT(*) FROM ai_operation
            WHERE principal_id=?1 AND started_at>?3 AND state<>'refused' AND resolution IS NULL",
        rusqlite::params![reader, now - DAY, now - MONTH],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(if limits.daily_requests.is_some_and(|d| day >= d) {
        Some("daily")
    } else if limits.monthly_requests.is_some_and(|m| month >= m) {
        Some("monthly")
    } else {
        None
    })
}

/// `SpendConsents.spent`: what the reader's calls through `provider` since `since` cost or may cost.
pub fn spent(db: &Connection, reader: &str, provider: &str, since: i64) -> Result<i64> {
    Ok(db.query_row(
        "SELECT COALESCE(SUM(CASE
            WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?3 THEN cost
            ELSE COALESCE(ceiling,0) END),0)
        FROM ai_operation
        WHERE principal_id=?1 AND provider=?2 AND started_at>?4 AND state<>'refused' AND resolution IS NULL AND charge<>'none'",
        rusqlite::params![reader, provider, CURRENCY, since],
        |r| r.get(0),
    )?)
}

/// `SpendConsents.first`: what the call a comparison compares with cost, or may cost.
fn first(db: &Connection, reader: &str, id: &str) -> Result<i64> {
    Ok(db
        .query_row(
            "SELECT CASE WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=? THEN cost
                WHEN charge='none' OR state='refused' OR resolution IS NOT NULL THEN 0 ELSE COALESCE(ceiling,0) END
            FROM ai_operation WHERE principal_id=? AND id=?",
            rusqlite::params![CURRENCY, reader, id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// `SpendConsents.reserve`: the reader's consent to `provider`, and for a metered one their per-call bound, reserved
/// against their daily bound. The reserved ceiling, or `None` for an unmetered provider.
pub fn reserve(
    db: &Connection,
    reader: &str,
    provider: &str,
    since: i64,
    compares: Option<&str>,
) -> Result<Option<i64>> {
    let consent: Option<(Option<i64>, Option<i64>)> = db
        .query_row(
            "SELECT per_task,daily FROM reader_spend_consent WHERE principal_id=? AND provider=?",
            [reader, provider],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (per_task, daily) = consent.ok_or(Error::Failure("remote_provider_consent_required"))?;
    if !metered(provider).ok_or(Error::Failure("ai_provider_not_found"))? {
        return Ok(None);
    }
    let per_task = per_task.ok_or(Error::Failure("remote_provider_consent_required"))?;
    let daily = daily.ok_or(Error::Failure("remote_provider_consent_required"))?;
    let ceiling = match compares {
        None => per_task,
        Some(id) => per_task - first(db, reader, id)?,
    };
    if ceiling <= 0 {
        return Err(Error::Failure("intelligence_comparison_limit"));
    }
    if spent(db, reader, provider, since)? + ceiling > daily {
        return Err(Error::Failure("intelligence_limit_spend"));
    }
    Ok(Some(ceiling))
}

/// `SpendConsents.required`: whether requests through `provider` need the reader's consent.
pub fn consent_required(provider: &str) -> bool {
    metered(provider).is_some()
}

/// `SpendConsents.quote`: what a comparison of `compares` on `provider` may cost the reader, priced before anything
/// is sent: the ceiling [`reserve`] would hold, and the average reported cost of their recent `task` requests there.
pub fn quote(
    db: &Connection,
    reader: &str,
    provider: &str,
    task: &str,
    since: i64,
    compares: &str,
) -> Result<crate::study::operations::StudyCost> {
    let ceiling = reserve(db, reader, provider, since, Some(compares))?;
    let estimate = match ceiling {
        None => None,
        Some(ceiling) => db
            .query_row(
                "SELECT CAST(ROUND(AVG(cost)) AS INTEGER) FROM ai_operation WHERE principal_id=? AND provider=? AND \
                 task=? AND charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?",
                [reader, provider, task, CURRENCY],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()?
            .flatten()
            .map(|estimate| estimate.min(ceiling)),
    };
    Ok(crate::study::operations::StudyCost {
        currency: ceiling.map(|_| CURRENCY.to_owned()),
        estimate,
        ceiling,
        free: false,
    })
}

/// `Intelligence.privacy`: the book's privacy revision, and whether it is private from AI.
pub fn privacy(db: &Connection, reader: &str, book: &str) -> Result<(i64, bool)> {
    Ok(db
        .query_row(
            "SELECT revision,private FROM ai_book_policy WHERE principal_id=? AND book_id=?",
            [reader, book],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
        )
        .optional()?
        .unwrap_or((0, false)))
}

/// `Intelligence.check` for an account: the settings and the book's privacy as they were when the choice was made,
/// and the book not private.
pub fn check(db: &Connection, reader: &str, book: &str, choice: &Choice) -> Result<()> {
    let (revision, private) = privacy(db, reader, book)?;
    if preferences::read(db, reader)?.revision != choice.preferences || revision != choice.book || private {
        return Err(Error::Failure("provider_grant_required"));
    }
    Ok(())
}

/// What [`record`] writes.
#[derive(Debug, Clone)]
pub struct Record<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub task: &'a str,
    pub model: &'a str,
    pub id: &'a str,
    pub destination: &'a str,
    pub provider: Option<&'a str>,
    pub charge: &'a str,
    pub compares: Option<&'a str>,
    pub free_terms: bool,
}

/// `Intelligence.record`: the receipt, just before the call is sent, after the reader's request limits, their
/// consent and their spend bound. Returns the reserved ceiling.
pub fn record(db: &Connection, r: &Record<'_>, now: i64) -> Result<Option<i64>> {
    if !CHARGES.contains(&r.charge) {
        return Err(Error::Internal("Failed requirement."));
    }
    if let Some(limit) = stopped_by(db, r.reader, now)? {
        return Err(Error::Failure(match limit {
            "daily" => "intelligence_limit_daily",
            _ => "intelligence_limit_monthly",
        }));
    }
    let free = if r.free_terms {
        Some(preferences::read(db, r.reader)?.settings).filter(|s| s.open_router_free_only)
    } else {
        None
    };
    let since = now - DAY;
    let ceiling = match r.provider.filter(|p| metered(p).is_some()) {
        None => None,
        Some(_) if free.as_ref().is_some_and(|f| f.open_router_free_accepted_at.is_none()) => {
            return Err(Error::Failure(FREE_TERMS_REQUIRED));
        }
        Some(_) if free.is_some() => None,
        Some(provider) if r.free_terms => match reserve(db, r.reader, provider, since, r.compares) {
            Err(Error::Failure("remote_provider_consent_required")) => {
                return Err(Error::Failure(SPEND_LIMITS_REQUIRED));
            }
            other => other?,
        },
        Some(provider) => reserve(db, r.reader, provider, since, r.compares)?,
    };
    let inserted = db.execute(
        "INSERT OR IGNORE INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at,provider,charge,ceiling,compares)
            VALUES(?,?,?,?,?,?,'started',?,?,?,?,?)",
        rusqlite::params![
            r.reader, r.id, r.book, r.task, r.model, r.destination, now, r.provider, r.charge, ceiling, r.compares
        ],
    )?;
    if inserted != 1 {
        return Err(Error::Failure("intelligence_conflict"));
    }
    db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND started_at<?",
        rusqlite::params![r.reader, now - RETENTION],
    )?;
    Ok(ceiling)
}

/// How long a started request may go without its provider's answer before the sweep marks it `unknown`.
const ABANDONED: i64 = 15 * 60;

/// `Intelligence.expireReceipts`, from the minute sweep: expired voice-bookmark turns go (the lab is retired, but a
/// database may still hold them), a request still open after 15 minutes ends `unknown` (a charge `unknown` unless it
/// had none), and ended receipts older than the retention window go.
///
/// # Errors
/// The database's.
pub fn expire_receipts(db: &Connection, now: i64) -> Result<()> {
    db.execute("DELETE FROM voice_bookmark_turn WHERE expires_at<=?", [now])?;
    db.execute(
        "
            UPDATE ai_operation SET state='unknown',finished_at=?,charge=CASE WHEN charge='none' THEN 'none' ELSE 'unknown' END
            WHERE (destination IN ('local','companion-practice','notes-sample','openai') OR provider IS NOT NULL)
                AND finished_at IS NULL AND started_at<=?
        ",
        rusqlite::params![now, now - ABANDONED],
    )?;
    db.execute(
        "DELETE FROM ai_operation WHERE started_at<? AND finished_at IS NOT NULL",
        [now - RETENTION],
    )?;
    Ok(())
}

/// `Intelligence.reference`.
pub fn reference(db: &Connection, reader: &str, id: &str, reference: &str) -> Result<()> {
    db.execute(
        "UPDATE ai_operation SET reference=? WHERE principal_id=? AND id=? AND reference IS NULL",
        rusqlite::params![wordperch_domain::kotlin::take(reference, 200), reader, id],
    )?;
    Ok(())
}

/// `Intelligence.reported`: what the provider reported; `state` and `now` end the receipt, `None` leaves it open.
pub fn report(db: &Connection, reader: &str, id: &str, end: Option<(&str, i64)>, usage: &Usage) -> Result<bool> {
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT charge,model FROM ai_operation WHERE principal_id=? AND id=?",
            [reader, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((charge, model)) = row else {
        return Ok(false);
    };
    let settled = match charge.as_str() {
        "none" | "allowance" => charge.as_str(),
        _ if usage.cost.is_none() || usage.currency.is_none() => "unknown",
        _ if usage.estimated => "estimate",
        _ => "confirmed",
    };
    let known = settled != "unknown";
    let take = |t: &Option<String>| {
        t.as_deref()
            .map(|t| wordperch_domain::kotlin::take(t, 200).into_owned())
    };
    let changed = db.execute(
        "UPDATE ai_operation SET state=COALESCE(?,state),finished_at=COALESCE(?,finished_at),charge=?,input_units=?,
            output_units=?,cost=?,currency=?,reference=?,reported_model=?
        WHERE principal_id=? AND id=? AND resolution IS NULL AND (finished_at IS NULL OR state='unknown')",
        rusqlite::params![
            end.map(|(s, _)| s),
            end.map(|(_, at)| at),
            settled,
            usage.input_units,
            usage.output_units,
            usage.cost.filter(|_| known),
            usage.currency.as_deref().filter(|_| known),
            take(&usage.reference),
            take(&usage.model).filter(|m| *m != model),
            reader,
            id
        ],
    )?;
    Ok(changed == 1)
}

/// `Intelligence.withdraw`: the receipt of a call stopped before anything was sent goes.
pub fn withdraw(db: &Connection, reader: &str, id: &str) -> Result<bool> {
    Ok(db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND id=? AND finished_at IS NULL",
        [reader, id],
    )? == 1)
}

/// `Intelligence.refuse`: the provider said it did not run the call.
pub fn refuse(db: &Connection, reader: &str, id: &str, now: i64) -> Result<bool> {
    Ok(db.execute(
        "UPDATE ai_operation SET state='refused',charge='none',finished_at=? WHERE principal_id=? AND id=? AND finished_at IS NULL",
        rusqlite::params![now, reader, id],
    )? == 1)
}

/// `Intelligence.settle`: the receipt ends in `state`.
pub fn settle(db: &Connection, reader: &str, id: &str, state: &str, now: i64) -> Result<bool> {
    Ok(db.execute(
        "UPDATE ai_operation SET state=?,finished_at=?,charge=CASE WHEN charge='none' THEN 'none' WHEN ?='unknown' THEN 'unknown' ELSE charge END
            WHERE principal_id=? AND id=? AND finished_at IS NULL",
        rusqlite::params![state, now, state, reader, id],
    )? == 1)
}

/// The receipt's state for a call that failed with `reason` (`dispatchLocal`'s `catch`).
pub fn failed_state(reason: &str, stopped: bool) -> &'static str {
    if stopped {
        return "cancelled";
    }
    match reason {
        "local_provider_unavailable" | "provider_outcome_unknown" => "unknown",
        "study_job_fenced"
        | "metadata_job_fenced"
        | "study_schedule_grant_required"
        | "provider_grant_required"
        | "curator_grant_required" => "cancelled",
        _ => "failed",
    }
}

/// `AiTaskProviders.kind`: the task kind a call for `task` runs as.
pub fn kind(task: &str, compares: bool) -> TaskKind {
    if compares {
        return TaskKind::Compare;
    }
    match task {
        "ask" => TaskKind::Ask,
        "explain" => TaskKind::Explain,
        "recap" => TaskKind::Recap,
        "quiz" => TaskKind::Quiz,
        "word" => TaskKind::Word,
        "xray" => TaskKind::Describe,
        "study_prompt" => TaskKind::StudyPrompt,
        "chapter_summary" => TaskKind::PrepareBooks,
        _ => TaskKind::Other,
    }
}

/// `AiTaskProviders.title`: what Activity calls a kind of task with no title of its own.
pub const fn title(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Ask => "Question",
        TaskKind::Explain => "Explain",
        TaskKind::Recap => "Recap",
        TaskKind::Quiz => "Quiz",
        TaskKind::Compare => "Compare with a second model",
        TaskKind::Word => "Word",
        TaskKind::Describe => "Describe",
        TaskKind::Talk => "Talk",
        TaskKind::PrepareBooks => "Chapter summaries",
        TaskKind::HomeEdition => "Home edition",
        TaskKind::StudyPrompt => "Study question",
        TaskKind::Preview => "Preview",
        TaskKind::Other => "AI task",
    }
}

/// The checks the gate makes with the reader's library before it records a call (`authorize`'s `withBook` and
/// `evidence`): may the reader still open the book, and is what the call was built from still so. The book's title,
/// for the task.
pub trait Library: Send + Sync {
    fn book_title<'a>(
        &'a self,
        reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>>;
    /// Runs in the receipt's transaction, before it is written.
    fn evidence(&self, db: &Connection) -> Result<()>;
}

/// The receipt of one call.
struct Gate<'a> {
    tasks: &'a Arc<Tasks>,
    library: &'a dyn Library,
    call: &'a Call,
    operation: String,
    handle: Arc<Handle>,
    request: Request,
    /// Whether sending passed, and the ceiling it reserved.
    reserved: Mutex<(bool, Option<i64>)>,
}

impl Gate<'_> {
    fn started(&self) -> bool {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    /// `authorize`: the book, the choice and the evidence, the comparison's confirmation, then the receipt.
    async fn authorize(&self) -> Result<()> {
        let call = self.call;
        let title = self.library.book_title(&call.reader, &call.book).await?;
        if self.handle.task().book.as_deref() == Some(call.book.as_str()) {
            self.handle.book_title(&title);
        }
        let route = &call.choice.route;
        let ceiling = self.tasks.store().write(|tx| {
            check(tx, &call.reader, &call.book, &call.choice)?;
            self.library.evidence(tx)?;
            if let Some((_, ticket)) = &call.compares
                && route.paid
                && (!ticket.needs_confirmation || !ticket.confirmed)
            {
                return Err(Error::Failure("intelligence_confirmation_required"));
            }
            let receipt = Record {
                reader: &call.reader,
                book: &call.book,
                task: &call.task,
                model: &call.choice.model,
                id: &self.operation,
                destination: &route.id,
                provider: Some(&route.id),
                charge: &route.charge,
                compares: call.compares.as_ref().map(|(id, _)| id.as_str()),
                free_terms: route.free_terms,
            };
            record(tx, &receipt, wordperch_accounts::now())
        })?;
        *self.reserved.lock().unwrap_or_else(PoisonError::into_inner) = (true, ceiling);
        if let Some(ticket) = &call.study {
            ticket.dispatch_now();
        }
        let sent = Sent {
            passages: self.request.passages,
            notes: 0,
            destination: crate::catalog::destination(&route.recipient),
        };
        self.handle.sent(sent);
        let passages = if self.request.passages == 1 {
            "1 passage".to_owned()
        } else {
            format!("{} passages", self.request.passages)
        };
        let label = format!("Sent {passages} to {}", call.choice.model);
        self.handle
            .running(StepKind::Sending, &label, Some(self.request.passages));
        self.handle.running(StepKind::Writing, "Writing", None);
        Ok(())
    }
}

impl Receipt for Gate<'_> {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(self.authorize())
    }

    fn ceiling(&self) -> Option<i64> {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner).1
    }

    fn reference(&self, id: &str) {
        let (reader, operation) = (&self.call.reader, &self.operation);
        let _ = self.tasks.store().write(|tx| reference(tx, reader, operation, id));
    }

    fn settle(&self, outcome: Outcome) {
        let (reader, id) = (self.call.reader.as_str(), self.operation.as_str());
        let now = wordperch_accounts::now();
        let _ = self.tasks.store().write(|tx| match &outcome {
            Outcome::Finished(usage) => report(tx, reader, id, None, usage),
            Outcome::Rejected(usage) | Outcome::Reconciled(usage) => {
                report(tx, reader, id, Some(("failed", now)), usage)
            }
            Outcome::Refused => refuse(tx, reader, id, now),
            Outcome::Unsent => withdraw(tx, reader, id),
            Outcome::Unknown => settle(tx, reader, id, "unknown", now),
        });
    }

    fn task(&self) -> &Arc<Handle> {
        &self.handle
    }
}

/// `runLocal` for a reader's account: one model call as one AI task (or within the task `current` runs), through
/// the gate, settled by how it went. `runs` is whether this process runs models (`intelligence-runs`); when it
/// doesn't, the call is refused with the provider's own `*_unavailable` before anything starts.
pub async fn run_local(
    tasks: &Arc<Tasks>,
    current: Option<&Arc<Handle>>,
    library: &dyn Library,
    provider: &dyn Provider,
    call: Call,
    request: Request,
    runs: bool,
) -> Result<Reply> {
    let asked = Request {
        model: call.choice.model.clone(),
        ..request.clone()
    };
    let plain = Plain {
        provider,
        reader: &call.reader,
        request: asked,
    };
    let gated = Gated {
        tasks,
        current,
        link: None,
        library,
        runs,
    };
    run_with(&gated, &call, request, &plain).await
}

/// Where a call runs: the task store, the task the caller already runs if any (or else the conversation a task of
/// its own joins), the reader's library and whether this process runs models.
#[derive(Clone, Copy)]
pub struct Gated<'a> {
    pub tasks: &'a Arc<Tasks>,
    pub current: Option<&'a Arc<Handle>>,
    pub link: Option<&'a Link>,
    pub library: &'a dyn Library,
    pub runs: bool,
}

impl std::fmt::Debug for Gated<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gated")
            .field("runs", &self.runs)
            .finish_non_exhaustive()
    }
}

/// A reader's own account as a call runs it (`AccountRoute.run`): one task with the reader's account, `receipt`
/// written just before it is sent and settled however it ends.
pub trait Account: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt,
    ) -> Pin<Box<dyn Future<Output = Result<TaskResult>> + Send + 'a>>;
}

/// [`run_local`] for one of the plugin API's tasks (`TaskRequest` in, `TaskResult` out), on the reader's `account`.
/// With `stream`, the answer's words and reasoning stream onto the task as they arrive (a conversation's prose).
pub async fn run_task(
    gated: &Gated<'_>,
    account: &dyn Account,
    call: Call,
    request: TaskRequest,
    stream: bool,
) -> Result<TaskResult> {
    let counted = Request {
        passages: i32::try_from(request.passages.len()).unwrap_or(i32::MAX),
        model: call.choice.model.clone(),
    };
    let tasked = Tasked {
        account,
        reader: &call.reader,
        request,
        stream,
    };
    run_with(gated, &call, counted, &tasked).await
}

/// What a call sends once its receipt is open.
trait Sender<T>: Sync {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;
}

/// A [`Provider`]'s text call.
struct Plain<'a> {
    provider: &'a dyn Provider,
    reader: &'a str,
    request: Request,
}

impl Sender<Reply> for Plain<'_> {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>> {
        self.provider.run(self.reader, &self.request, receipt)
    }
}

/// An [`Account`]'s task.
struct Tasked<'a> {
    account: &'a dyn Account,
    reader: &'a str,
    request: TaskRequest,
    stream: bool,
}

impl Sender<TaskResult> for Tasked<'_> {
    fn send<'a>(&'a self, receipt: &'a dyn Receipt) -> Pin<Box<dyn Future<Output = Result<TaskResult>> + Send + 'a>> {
        let mut request = self.request.clone();
        if self.stream {
            let (text, reasoning) = (Arc::clone(receipt.task()), Arc::clone(receipt.task()));
            request.on_text = Arc::new(move |delta: &str| text.text(delta));
            request.on_reasoning = Arc::new(move |delta: &str, summary: bool| reasoning.reasoning(delta, summary));
        }
        self.account.run(self.reader, request, receipt)
    }
}

/// `runLocal`: the call as a task of its own or within `current`, then settled.
async fn run_with<T: Send>(gated: &Gated<'_>, call: &Call, request: Request, sender: &dyn Sender<T>) -> Result<T> {
    let tasks = gated.tasks;
    if !gated.runs {
        return Err(Error::Failure(run_refusal(Some(&call.choice.route.id))));
    }
    if call.choice.task != call.task {
        return Err(Error::Failure("provider_grant_required"));
    }
    let operation = match &call.operation {
        Some(id) => id.clone(),
        None => wordperch_accounts::uuid()?,
    };
    if !uuid_shaped(&operation) {
        return Err(Error::Failure("invalid_question"));
    }
    let kind = kind(&call.task, call.compares.is_some());
    let background = call.task == "chapter_summary";
    let mut start = Start::new(
        (!background).then(|| call.reader.clone()),
        operation.clone(),
        kind,
        call.title.clone().unwrap_or_else(|| title(kind).to_owned()),
    );
    start.origin = if background { Origin::Background } else { Origin::Reader };
    start.book = Some(call.book.clone());
    start.provider = Some(call.choice.route.provider.clone());
    let id = operation.clone();
    let result = tasks
        .within(gated.current, gated.link, start, |handle| {
            dispatch(gated, call, operation, handle, request, sender)
        })
        .await;
    if call.study.is_none() && matches!(result, Err(Error::Failure(STOPPED))) {
        // Stop ended the call where it was: a receipt still open is settled as cancelled, as Kotlin's `finally`.
        let now = wordperch_accounts::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &id, "cancelled", now));
    }
    result
}

/// `dispatchLocal`: the provider's run, and the receipt settled by how it went.
async fn dispatch<T>(
    gated: &Gated<'_>,
    call: &Call,
    operation: String,
    handle: Arc<Handle>,
    request: Request,
    sender: &dyn Sender<T>,
) -> Result<T> {
    let (tasks, library) = (gated.tasks, gated.library);
    let gate = Gate {
        tasks,
        library,
        call,
        operation,
        handle,
        request,
        reserved: Mutex::new((false, None)),
    };
    let result = sender.send(&gate).await;
    let checked = match result {
        Ok(reply) => tasks
            .store()
            .read(|db| {
                check(db, &call.reader, &call.book, &call.choice)?;
                library.evidence(db)
            })
            .map(|()| reply),
        Err(failure) => Err(failure),
    };
    let state = match &checked {
        Ok(_) => None,
        Err(Error::Failure(reason)) => Some(failed_state(reason, gate.handle.stopped())),
        Err(_) => Some("failed"),
    };
    // A study ticket's receipt is the ticket's to settle (Kotlin's `finally` skips it for a ticket).
    let settles = gate.started() && call.study.is_none();
    if let Some(state) = state.filter(|_| settles) {
        let now = wordperch_accounts::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &gate.operation, state, now));
    }
    if checked.is_ok() && settles {
        let now = wordperch_accounts::now();
        let _ = tasks
            .store()
            .write(|tx| settle(tx, &call.reader, &gate.operation, "completed", now));
    }
    checked
}

/// `KotlinRunners.runRefusal`: the code a model call is refused with where models don't run.
pub fn run_refusal(account: Option<&str>) -> &'static str {
    match account {
        None => "local_provider_unavailable",
        Some("openrouter") => "openrouter_unavailable",
        Some("claude") => "claude_unavailable",
        Some("codex") => "codex_unavailable",
        Some(_) => "provider_unavailable",
    }
}

fn uuid_shaped(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}
