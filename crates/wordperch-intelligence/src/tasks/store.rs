//! Every AI task this database records, running or recent (Kotlin `AiTaskStore`, #212): one stream of steps,
//! status and streamed text per reader, and Stop.
//!
//! A running task lives in memory as a [`Handle`], which writes each change to its `ai_task` row and publishes it.
//! The rows outlive the process: a task still running when the server stopped is failed with `server_restarted` by
//! [`sweep`] at the next start. Events go to every subscriber of the task's reader; a subscriber that falls behind
//! loses the oldest, never blocks a task.
//!
//! A handle's methods write to the database as they are called, as Kotlin's do; they are short writes, made from
//! whatever thread the caller runs on.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use rusqlite::{Connection, OptionalExtension as _, ToSql};
use tokio::sync::{broadcast, watch};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_store::Store;

use super::model::{
    AdminTasks, Event, Origin, Part, Queue, ReasoningSource, ReasoningState, Sent, Status, Step, StepKind, Task,
    TaskKind, TaskProvider, Tasks as TaskList, ToolCall, ToolState,
};
use super::problems::{BUSY, RETRYABLE, STOPPED, explained, outcome};
use super::wire::{Mode, text};
use crate::assistant::KOTLIN_ANSWERS;

const MAX_STEPS: usize = 24;
/// How many finished tasks' reasoning and tool calls are kept for their answer (`MAX_TRAILS`).
pub const MAX_TRAILS: usize = 64;
pub const MAX_REASONING: usize = 20_000;
pub const MAX_CALLS: usize = 24;
const RETENTION: i64 = 30 * 24 * 3600 * 1000;
const RECENT: i64 = 7 * 24 * 3600 * 1000;
/// Events kept for subscribers that fall behind (the shared flow's buffer).
const BUFFER: usize = 512;

/// The time in epoch milliseconds, as `clock.millis()`.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// At start-up, before anything runs: every task left queued or running is failed with `server_restarted`. Returns
/// how many were. A database without the table yet (before Kotlin migrated it) has none.
pub fn sweep(db: &Connection, now: i64) -> Result<usize> {
    let table: Option<i64> = db
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='ai_task'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if table.is_none() {
        return Ok(0);
    }
    Ok(db.execute(
        "UPDATE ai_task SET status='failed',problem='server_restarted',finished_at=? WHERE status IN ('queued','running')",
        [now],
    )?)
}

/// An event and the reader it is for (`None` for background work, which no reader sees).
type Published = (Option<String>, Event);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The reasoning and tool calls of one task, kept for its answer (`AiTaskStore.Trail`).
#[derive(Debug, Default)]
struct Trail {
    reasoning: String,
    reasoning_units: usize,
    source: Option<ReasoningSource>,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    calls: Vec<ToolCall>,
}

impl Trail {
    fn thought(&mut self, delta: &str, from: ReasoningSource, at: i64) {
        self.started_at.get_or_insert(at);
        if from == ReasoningSource::Summary {
            self.source = Some(from);
        }
        if self.reasoning_units < MAX_REASONING {
            let kept = kotlin::take(delta, MAX_REASONING - self.reasoning_units);
            self.reasoning_units += kotlin::utf16_len(&kept);
            self.reasoning.push_str(&kept);
        }
    }

    fn answered(&mut self, at: i64) {
        if self.started_at.is_some() && self.ended_at.is_none() {
            self.ended_at = Some(at);
        }
    }

    fn call(&mut self, call: ToolCall) {
        if let Some(known) = self.calls.iter_mut().find(|c| c.call_id == call.call_id) {
            *known = call;
        } else if self.calls.len() < MAX_CALLS {
            self.calls.push(call);
        }
    }

    fn parts(&self, at: i64) -> Vec<Part> {
        let mut parts = Vec::new();
        if let Some(started) = self.started_at
            && !kotlin::is_blank(&self.reasoning)
        {
            let seconds = ((self.ended_at.unwrap_or(at) - started + 500) / 1000).max(1);
            parts.push(Part::Reasoning {
                text: kotlin::trim(&self.reasoning).to_owned(),
                seconds: Some(i32::try_from(seconds).unwrap_or(i32::MAX)),
                state: ReasoningState::Done,
                source: self.source.unwrap_or_default(),
                started_at: Some(started),
            });
        }
        parts.extend(self.calls.iter().map(|call| {
            let mut call = call.clone();
            if call.state == ToolState::Running {
                call.state = ToolState::Failed;
            }
            Part::ToolCall(call)
        }));
        parts
    }
}

/// The last [`MAX_TRAILS`] trails, oldest first.
#[derive(Debug, Default)]
struct Trails(Vec<(String, Trail)>);

impl Trails {
    fn get_or_insert(&mut self, id: &str) -> &mut Trail {
        if let Some(at) = self.0.iter().position(|(k, _)| k == id) {
            return &mut self.0[at].1;
        }
        self.0.push((id.to_owned(), Trail::default()));
        if self.0.len() > MAX_TRAILS {
            self.0.remove(0);
        }
        let last = self.0.len() - 1;
        &mut self.0[last].1
    }

    fn get(&mut self, id: &str) -> Option<&mut Trail> {
        self.0.iter_mut().find(|(k, _)| k == id).map(|(_, t)| t)
    }

    fn remove(&mut self, id: &str) -> Option<Trail> {
        let at = self.0.iter().position(|(k, _)| k == id)?;
        Some(self.0.remove(at).1)
    }
}

/// What starts a task (`AiTaskStore.start`'s parameters).
#[derive(Debug, Clone)]
pub struct Start {
    /// The reader it is for, or `None` for background work.
    pub reader: Option<String>,
    pub id: String,
    pub kind: TaskKind,
    pub title: String,
    pub origin: Origin,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub provider: Option<TaskProvider>,
    pub thread: Option<String>,
    pub status: Status,
    pub cancellable: bool,
    pub message: Option<String>,
}

impl Start {
    /// A reader's task, running and cancellable, with nothing else set.
    pub fn new(reader: Option<String>, id: impl Into<String>, kind: TaskKind, title: impl Into<String>) -> Self {
        Self {
            reader,
            id: id.into(),
            kind,
            title: title.into(),
            origin: Origin::Reader,
            book: None,
            book_title: None,
            provider: None,
            thread: None,
            status: Status::Running,
            cancellable: true,
            message: None,
        }
    }
}

/// The conversation a task answers (`AiTaskStore.Link`): a task started within its answer joins them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub thread: String,
    pub message: String,
}

/// `AiTaskStore`: the live tasks, their events and trails, over the database.
#[derive(Debug)]
pub struct Tasks {
    store: Arc<Store>,
    clock: fn() -> i64,
    live: Mutex<HashMap<String, Arc<Handle>>>,
    events: broadcast::Sender<Published>,
    trails: Mutex<Trails>,
}

/// A reader's subscription to the task stream: the snapshot of their running tasks, then their events.
#[derive(Debug)]
pub struct Subscription {
    pub snapshot: Event,
    events: broadcast::Receiver<Published>,
    reader: String,
}

impl Subscription {
    /// The reader's next event, or `None` once the store is gone. Events lost while the subscriber lagged are
    /// skipped, as the stream drops the oldest.
    pub async fn next(&mut self) -> Option<Event> {
        loop {
            match self.events.recv().await {
                Ok((Some(reader), event)) if reader == self.reader => return Some(event),
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    }
}

impl Tasks {
    pub fn new(store: Arc<Store>) -> Arc<Self> {
        Self::with_clock(store, now_ms)
    }

    pub fn with_clock(store: Arc<Store>, clock: fn() -> i64) -> Arc<Self> {
        Arc::new(Self {
            store,
            clock,
            live: Mutex::new(HashMap::new()),
            events: broadcast::channel(BUFFER).0,
            trails: Mutex::new(Trails::default()),
        })
    }

    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// Publishes `event` to `reader`'s stream: a conversation's thread or message (`announce`).
    pub fn announce(&self, reader: &str, event: Event) {
        self.publish(Some(reader.to_owned()), event);
    }

    fn publish(&self, reader: Option<String>, event: Event) {
        let _ = self.events.send((reader, event));
    }

    /// The live task `id`, if it runs here (`running`).
    pub fn running(&self, id: &str) -> Option<Arc<Handle>> {
        lock(&self.live).get(id).cloned()
    }

    /// The finished task's reasoning and tool calls, as parts of its answer; forgotten once read (`trail`).
    pub fn trail(&self, id: &str) -> Vec<Part> {
        let trail = lock(&self.trails).remove(id);
        trail.map_or_else(Vec::new, |t| t.parts(self.now()))
    }

    /// `start`: records the task and returns its handle. The same `id` started again by the same reader while it
    /// runs is the same task; by anyone else, `operation_reused`.
    pub fn start(self: &Arc<Self>, start: Start) -> Result<Arc<Handle>> {
        if start.status.ended() {
            return Err(Error::Internal("Failed requirement."));
        }
        let task = Task {
            id: start.id.clone(),
            kind: start.kind,
            status: start.status,
            origin: start.origin,
            title: kotlin::take(kotlin::trim(&start.title), 160).into_owned(),
            book: start.book.clone(),
            book_title: start.book_title.as_deref().map(|t| kotlin::take(t, 200).into_owned()),
            thread: start.thread.clone(),
            message: start.message.clone(),
            provider: start.provider.clone(),
            steps: Vec::new(),
            started_at: self.now(),
            finished_at: None,
            problem: None,
            error: None,
            refusal: None,
            stopped_by: None,
            cancellable: start.cancellable,
            mode: mode(start.kind).map(str::to_owned),
            queue: None,
            sent: None,
            retryable: false,
            summary: None,
        };
        let handle = Arc::new(Handle::new(
            Arc::downgrade(self),
            start.reader.clone(),
            task,
            start.cancellable,
        ));
        {
            let mut live = lock(&self.live);
            if let Some(existing) = live.get(&start.id) {
                if existing.reader != start.reader {
                    return Err(Error::Failure("operation_reused"));
                }
                return Ok(existing.clone());
            }
            live.insert(start.id.clone(), handle.clone());
        }
        if let Err(e) = self.store.write(|tx| insert(tx, &start, &handle.task())) {
            lock(&self.live).remove(&start.id);
            return Err(e);
        }
        self.publish(start.reader, Event::Changed(Box::new(handle.task())));
        Ok(handle)
    }

    /// `run`: runs `work` as the task's work and ends the task by how it went: done, stopped (when Stop was asked
    /// for, or the work was stopped), refused or failed with the failure's code (`outcome`), or failed with
    /// `server_error` for anything else. Stop ends the work at its next await.
    pub async fn run<T>(&self, handle: &Arc<Handle>, work: impl Future<Output = Result<T>>) -> Result<T> {
        let mut stop = handle.stop_signal();
        handle.set_running(true);
        let result = tokio::select! {
            biased;
            result = work => result,
            _ = stop.wait_for(|stopped| *stopped) => Err(Error::Failure(STOPPED)),
        };
        handle.set_running(false);
        match result {
            Ok(value) => {
                handle.end(Status::Done, None);
                Ok(value)
            }
            Err(Error::Failure(reason)) => {
                if handle.stopped() {
                    handle.end(Status::Stopped, None);
                    return Err(Error::Failure(STOPPED));
                }
                handle.end(outcome(reason), Some(reason));
                Err(Error::Failure(reason))
            }
            Err(other) => {
                handle.end(Status::Failed, Some("server_error"));
                Err(other)
            }
        }
    }

    /// `within`: `work` inside the task the caller already runs (taking `provider` on it), or as a task of its own,
    /// joined to the conversation `link` answers.
    pub async fn within<T, F, W>(
        self: &Arc<Self>,
        current: Option<&Arc<Handle>>,
        link: Option<&Link>,
        mut start: Start,
        work: W,
    ) -> Result<T>
    where
        W: FnOnce(Arc<Handle>) -> F,
        F: Future<Output = Result<T>>,
    {
        if let Some(current) = current {
            if let Some(provider) = start.provider {
                current.provider(provider);
            }
            return work(current.clone()).await;
        }
        start.thread = link.map(|l| l.thread.clone());
        start.message = link.map(|l| l.message.clone());
        start.status = Status::Running;
        start.cancellable = true;
        start.book_title = None;
        let handle = self.start(start)?;
        self.run(&handle, work(handle.clone())).await
    }

    /// `list`: the reader's tasks of the last week, the running ones as they are now.
    pub fn list(&self, reader: &str) -> Result<TaskList> {
        let since = self.now() - RECENT;
        let all = self.read("principal_id=? AND started_at>=?", &[&reader, &since])?;
        let (running, recent): (Vec<Task>, Vec<Task>) = all.into_iter().partition(Task::running);
        Ok(TaskList {
            running: running.into_iter().map(|t| self.shown(t)).collect(),
            recent,
        })
    }

    /// `get`: one of the reader's tasks, live or recorded.
    pub fn get(&self, reader: &str, id: &str) -> Result<Option<Task>> {
        if let Some(handle) = self.running(id).filter(|h| h.reader.as_deref() == Some(reader)) {
            return Ok(Some(handle.task()));
        }
        Ok(self
            .read("principal_id=? AND id=?", &[&reader, &id])?
            .into_iter()
            .next())
    }

    /// `cancel`: Stop on one of the reader's tasks; the task as it is then.
    pub fn cancel(&self, reader: &str, id: &str) -> Result<Task> {
        if let Some(handle) = self.running(id).filter(|h| h.reader.as_deref() == Some(reader)) {
            handle.cancel("reader");
            return Ok(handle.task());
        }
        self.get(reader, id)?.ok_or(Error::Failure("ai_task_not_found"))
    }

    /// `admin`: background work of the last week, and how many readers' tasks run now.
    pub fn admin(&self) -> Result<AdminTasks> {
        let since = self.now() - RECENT;
        let background = self.read("origin<>'reader' AND started_at>=?", &[&since])?;
        let readers = lock(&self.live)
            .values()
            .filter(|h| {
                let task = h.task();
                h.reader.is_some() && task.origin == Origin::Reader && !task.status.ended()
            })
            .count();
        let (running, recent): (Vec<Task>, Vec<Task>) = background.into_iter().partition(Task::running);
        Ok(AdminTasks {
            running: running.into_iter().map(|t| self.shown(t)).collect(),
            recent,
            readers_running: i32::try_from(readers).unwrap_or(i32::MAX),
        })
    }

    /// `cancelBackground`: the owner's Stop on background work that runs here.
    pub fn cancel_background(&self, id: &str) -> Result<Task> {
        let handle = self
            .running(id)
            .filter(|h| h.task().origin != Origin::Reader)
            .ok_or(Error::Failure("ai_task_not_found"))?;
        handle.cancel("owner");
        Ok(handle.task())
    }

    /// `events`: subscribes first, then reads the snapshot, so no change between the two is lost.
    pub fn subscribe(&self, reader: &str) -> Result<Subscription> {
        let events = self.events.subscribe();
        let snapshot = Event::Snapshot(self.list(reader)?.running);
        Ok(Subscription {
            snapshot,
            events,
            reader: reader.to_owned(),
        })
    }

    fn shown(&self, task: Task) -> Task {
        self.running(&task.id).map_or(task, |h| h.task())
    }

    fn read(&self, filter: &str, args: &[&dyn ToSql]) -> Result<Vec<Task>> {
        self.store.read(|db| {
            let mut statement = db.prepare(&format!(
                "SELECT id,kind,status,origin,title,book_id,book_title,thread_id,provider,steps,started_at,finished_at,\
                 problem,mode,sent,retryable,summary,message_id,stopped_by FROM ai_task WHERE {filter} \
                 ORDER BY started_at DESC,rowid DESC LIMIT 50"
            ))?;
            let mut rows = statement.query(args)?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                out.push(self.task(r)?);
            }
            Ok(out)
        })
    }

    /// One row as Kotlin's `task(r)` reads it. A row Kotlin can't read (an unknown status, JSON that doesn't decode)
    /// is left to Kotlin.
    fn task(&self, r: &rusqlite::Row<'_>) -> Result<Task> {
        let unread = || Error::Failure(KOTLIN_ANSWERS);
        let id: String = r.get(0)?;
        let status = Status::parse(&r.get::<_, String>(2)?).ok_or_else(unread)?;
        let provider: Option<String> = r.get(8)?;
        let steps: String = r.get(9)?;
        let sent: Option<String> = r.get(14)?;
        let cancellable = !status.ended() && self.running(&id).is_some_and(|h| h.cancellable());
        Ok(explained(Task {
            kind: TaskKind::parse(&r.get::<_, String>(1)?).unwrap_or(TaskKind::Other),
            status,
            origin: Origin::parse(&r.get::<_, String>(3)?).ok_or_else(unread)?,
            title: r.get(4)?,
            book: r.get(5)?,
            book_title: r.get(6)?,
            thread: r.get(7)?,
            provider: provider
                .map(|p| serde_json::from_str(&p))
                .transpose()
                .map_err(|_| unread())?,
            steps: serde_json::from_str(&steps).map_err(|_| unread())?,
            started_at: r.get(10)?,
            finished_at: r.get(11)?,
            problem: r.get(12)?,
            error: None,
            refusal: None,
            cancellable,
            mode: r.get(13)?,
            sent: sent
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(|_| unread())?,
            retryable: r.get::<_, i64>(15)? != 0,
            summary: r.get(16)?,
            message: r.get(17)?,
            stopped_by: r.get(18)?,
            queue: None,
            id,
        }))
    }
}

/// `INSERT … ON CONFLICT(id) DO UPDATE`: a task started again under its id starts afresh. The id must not be another
/// reader's; finished tasks past their retention go.
fn insert(tx: &Connection, start: &Start, task: &Task) -> Result<()> {
    let owner: Option<Option<String>> = tx
        .query_row("SELECT principal_id FROM ai_task WHERE id=?", [&start.id], |r| r.get(0))
        .optional()?;
    if owner.is_some_and(|o| o != start.reader) {
        return Err(Error::Failure("operation_reused"));
    }
    let provider = start.provider.as_ref().map(|p| text(p, Mode::Lean));
    tx.execute(
        "INSERT INTO ai_task(id,principal_id,kind,status,origin,title,book_id,book_title,thread_id,
            provider,steps,started_at,finished_at,problem,mode,message_id) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,NULL,NULL,?,?)
            ON CONFLICT(id) DO UPDATE SET status=excluded.status,steps=excluded.steps,started_at=excluded.started_at,
                finished_at=NULL,problem=NULL,provider=excluded.provider,sent=NULL,retryable=0,summary=NULL",
        rusqlite::params![
            start.id,
            start.reader,
            start.kind.as_str(),
            start.status.as_str(),
            start.origin.as_str(),
            task.title,
            start.book,
            task.book_title,
            start.thread,
            provider,
            "[]",
            task.started_at,
            task.mode,
            start.message,
        ],
    )?;
    tx.execute(
        "DELETE FROM ai_task WHERE finished_at IS NOT NULL AND finished_at<?",
        [task.started_at - RETENTION],
    )?;
    Ok(())
}

/// `UPDATE ai_task SET …`: a live task's row, as it is now.
fn write(store: &Store, task: &Task) -> Result<()> {
    store.write(|tx| {
        tx.execute(
            "UPDATE ai_task SET status=?,steps=?,provider=?,finished_at=?,problem=?,book_title=?,sent=?,
                retryable=?,summary=?,stopped_by=? WHERE id=?",
            rusqlite::params![
                task.status.as_str(),
                super::wire::text(&task.steps, Mode::Lean),
                task.provider.as_ref().map(|p| text(p, Mode::Lean)),
                task.finished_at,
                task.problem,
                task.book_title,
                task.sent.as_ref().map(|s| text(s, Mode::Lean)),
                task.retryable,
                task.summary,
                task.stopped_by,
                task.id,
            ],
        )?;
        Ok(())
    })
}

/// `AiTaskProviders.mode`: the conversation mode a kind of task answers in.
pub const fn mode(kind: TaskKind) -> Option<&'static str> {
    match kind {
        TaskKind::Ask => Some("ask"),
        TaskKind::Explain => Some("explain"),
        TaskKind::Word => Some("words"),
        TaskKind::Describe => Some("xray"),
        TaskKind::Recap => Some("recap"),
        TaskKind::Quiz | TaskKind::Compare | TaskKind::StudyPrompt => Some("study"),
        TaskKind::Talk => Some("talk"),
        _ => None,
    }
}

/// `PAST`: the past tense of a step label's first word.
const PAST: [(&str, &str); 16] = [
    ("Listening", "Listened"),
    ("Answering", "Answered"),
    ("Summarizing", "Summarized"),
    ("Writing", "Wrote"),
    ("Waiting", "Waited"),
    ("Reading", "Read"),
    ("Finding", "Found"),
    ("Checking", "Checked"),
    ("Sending", "Sent"),
    ("Saving", "Saved"),
    ("Speaking", "Spoke"),
    ("Thinking", "Thought"),
    ("Searching", "Searched"),
    ("Preparing", "Prepared"),
    ("Describing", "Described"),
    ("Looking", "Looked"),
];

/// `past`: what a finished step says it did.
pub fn past(label: &str) -> String {
    if label == "Writing" {
        return "Wrote the answer".into();
    }
    let first = label.split(' ').next().unwrap_or(label);
    PAST.iter().find(|(present, _)| *present == first).map_or_else(
        || label.to_owned(),
        |(_, past)| format!("{past}{}", &label[first.len()..]),
    )
}

fn done(step: &Step, at: i64) -> Step {
    Step {
        ended_at: Some(at),
        done_label: Some(step.done_label.clone().unwrap_or_else(|| past(&step.label))),
        ..step.clone()
    }
}

/// `summary`: "Read 3 passages and 1 note", or nothing when nothing was read.
pub fn summary(sent: &Sent) -> Option<String> {
    let count = |n: i32, one: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {one}s")
        }
    };
    let parts: Vec<String> = [(sent.passages, "passage"), (sent.notes, "note")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, one)| count(n, one))
        .collect();
    (!parts.is_empty()).then(|| format!("Read {}", parts.join(" and ")))
}

/// `oneLine`: runs of whitespace (Java's `\\s`, ASCII only) as one space, trimmed, at most `max` characters with an
/// ellipsis.
pub fn one_line(text: &str, max: usize) -> String {
    let mut joined = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !space {
                joined.push(' ');
            }
            space = true;
        } else {
            space = false;
            joined.push(c);
        }
    }
    let joined = kotlin::trim(&joined);
    if kotlin::utf16_len(joined) <= max {
        joined.to_owned()
    } else {
        format!(
            "{}…",
            kotlin::take(joined, max - 1).trim_end_matches(kotlin::is_whitespace)
        )
    }
}

/// The mutable part of a live task.
#[derive(Debug)]
struct State {
    task: Task,
    stopped: bool,
    cancellable: bool,
    stopped_by: Option<String>,
    /// Whether [`Tasks::run`] runs its work now: Stop then ends the work, not the task itself.
    running: bool,
}

/// One live task (`AiTaskStore.Handle`).
#[derive(Debug)]
pub struct Handle {
    tasks: Weak<Tasks>,
    /// The reader it is for, or `None` for background work.
    pub reader: Option<String>,
    state: Mutex<State>,
    stop: watch::Sender<bool>,
}

impl Handle {
    fn new(tasks: Weak<Tasks>, reader: Option<String>, task: Task, cancellable: bool) -> Self {
        Self {
            tasks,
            reader,
            state: Mutex::new(State {
                task,
                stopped: false,
                cancellable,
                stopped_by: None,
                running: false,
            }),
            stop: watch::channel(false).0,
        }
    }

    pub fn id(&self) -> String {
        lock(&self.state).task.id.clone()
    }

    /// The task as it is now.
    pub fn task(&self) -> Task {
        lock(&self.state).task.clone()
    }

    /// Whether Stop was asked for.
    pub fn stopped(&self) -> bool {
        lock(&self.state).stopped
    }

    pub fn cancellable(&self) -> bool {
        lock(&self.state).cancellable
    }

    /// Whether Stop may end this task: a task past the point of no return turns it off.
    pub fn set_cancellable(&self, cancellable: bool) {
        lock(&self.state).cancellable = cancellable;
    }

    /// Whether work runs for the task now, so Stop signals it ([`Handle::stop_signal`]) rather than ending the task
    /// at once: [`Tasks::run`] sets it around its work, and a caller that runs its own loop (Talk) sets it itself, as
    /// Kotlin's `Handle.job`.
    pub fn set_running(&self, running: bool) {
        lock(&self.state).running = running;
    }

    /// A signal that turns true when Stop is asked for.
    pub fn stop_signal(&self) -> watch::Receiver<bool> {
        self.stop.subscribe()
    }

    fn publish(&self, event: Event) {
        if let Some(tasks) = self.tasks.upgrade() {
            tasks.publish(self.reader.clone(), event);
        }
    }

    fn now(&self) -> i64 {
        self.tasks.upgrade().map_or_else(now_ms, |t| t.now())
    }

    /// `update`: applies `change` and writes the task, explained, with whether Stop may still end it. `None` when
    /// `change` changes nothing.
    fn update(&self, change: impl FnOnce(&Task, i64) -> Option<Task>) -> Option<Task> {
        let now = self.now();
        let mut state = lock(&self.state);
        let mut next = change(&state.task, now)?;
        next.cancellable = !next.status.ended() && state.cancellable;
        next.error = None;
        next.refusal = None;
        let shown = explained(next);
        state.task = shown.clone();
        drop(state);
        if let Some(tasks) = self.tasks.upgrade() {
            // A write that fails leaves the row as it was; the task goes on, as Kotlin's would throw into its work.
            let _ = write(tasks.store(), &shown);
        }
        Some(shown)
    }

    /// `step`: the task's next step; the open ones before it are done. The same open step again is no change.
    pub fn step(&self, kind: StepKind, label: &str, count: Option<i32>) {
        let changed = self.update(|current, at| {
            if let Some(last) = current.steps.last()
                && last.kind == kind
                && last.label == label
                && last.ended_at.is_none()
            {
                return None;
            }
            let mut steps: Vec<Step> = current
                .steps
                .iter()
                .map(|s| if s.ended_at.is_none() { done(s, at) } else { s.clone() })
                .collect();
            steps.push(Step {
                kind,
                label: kotlin::take(label, 120).into_owned(),
                at,
                ended_at: None,
                done_label: None,
                count,
            });
            let skip = steps.len().saturating_sub(MAX_STEPS);
            Some(Task {
                steps: steps.split_off(skip),
                ..current.clone()
            })
        });
        if let Some(task) = changed
            && let Some(step) = task.steps.last()
        {
            self.publish(Event::Step {
                id: task.id.clone(),
                step: step.clone(),
            });
        }
    }

    /// `queued`: the task waits, and says why.
    pub fn queued(&self, label: &str, queue: Queue) {
        if self.task().status.ended() {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                status: Status::Queued,
                queue: Some(queue),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
        self.step(StepKind::Waiting, label, None);
    }

    /// `running`: the task runs, at the step `kind` and `label`.
    pub fn running(&self, kind: StepKind, label: &str, count: Option<i32>) {
        let status = self.task().status;
        if status != Status::Running
            && !status.ended()
            && let Some(task) = self.update(|t, _| {
                Some(Task {
                    status: Status::Running,
                    queue: None,
                    ..t.clone()
                })
            })
        {
            self.publish(Event::Changed(Box::new(task)));
        }
        self.step(kind, label, count);
    }

    /// `sent`: what the request sent.
    pub fn sent(&self, sent: Sent) {
        let task = self.task();
        if task.sent.as_ref() == Some(&sent) || task.status.ended() {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                sent: Some(sent),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    /// `bookTitle`.
    pub fn book_title(&self, title: &str) {
        if self.task().book_title.as_deref() == Some(title) {
            return;
        }
        let kept = kotlin::take(title, 200).into_owned();
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                book_title: Some(kept),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    /// `provider`: who answers.
    pub fn provider(&self, provider: TaskProvider) {
        if self.task().provider.as_ref() == Some(&provider) {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                provider: Some(provider),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    /// `text`: words of the answer as they arrive; streamed, not stored.
    pub fn text(&self, delta: &str) {
        let task = self.task();
        if delta.is_empty() || task.status.ended() {
            return;
        }
        if let Some(tasks) = self.tasks.upgrade() {
            let now = tasks.now();
            if let Some(trail) = lock(&tasks.trails).get(&task.id) {
                trail.answered(now);
            }
        }
        self.publish(Event::Text {
            id: task.id,
            delta: delta.to_owned(),
        });
    }

    /// `reasoning`: the model's thinking, or its summary of it.
    pub fn reasoning(&self, delta: &str, summary: bool) {
        let task = self.task();
        if delta.is_empty() || task.status.ended() {
            return;
        }
        let source = if summary {
            ReasoningSource::Summary
        } else {
            ReasoningSource::Raw
        };
        if let Some(tasks) = self.tasks.upgrade() {
            let now = tasks.now();
            lock(&tasks.trails).get_or_insert(&task.id).thought(delta, source, now);
        }
        self.publish(Event::Reasoning {
            id: task.id,
            delta: delta.to_owned(),
            source,
        });
    }

    /// `tool`: a tool the model used, its words on one line.
    pub fn tool(&self, call: ToolCall) {
        let task = self.task();
        if task.status.ended() {
            return;
        }
        let shown = ToolCall {
            label: one_line(&call.label, 120),
            input: one_line(&call.input, 160),
            result: call.result.as_deref().map(|r| one_line(r, 160)),
            ..call
        };
        if let Some(tasks) = self.tasks.upgrade() {
            lock(&tasks.trails).get_or_insert(&task.id).call(shown.clone());
        }
        self.publish(Event::Tool {
            id: task.id,
            call: shown,
        });
    }

    /// `cancel`: Stop, by the reader or the owner. False when the task ended or can't be stopped now.
    pub fn cancel(&self, by: &str) -> bool {
        let running = {
            let mut state = lock(&self.state);
            if state.task.status.ended() || !state.cancellable {
                return false;
            }
            state.stopped_by = Some(by.to_owned());
            state.stopped = true;
            state.running
        };
        if running {
            self.stop.send_replace(true);
        } else {
            self.end(Status::Stopped, None);
        }
        true
    }

    /// `end`: the task ended with `status`, and `problem` for a failure or refusal.
    pub fn end(&self, status: Status, problem: Option<&str>) {
        if !status.ended() {
            return;
        }
        let stopped_by = lock(&self.state).stopped_by.clone();
        let ended = self.update(|current, at| {
            if current.status.ended() {
                return None;
            }
            let problem = problem.map(|p| kotlin::take(p, 80).into_owned());
            let retryable = (status == Status::Failed && problem.as_deref().is_some_and(|p| RETRYABLE.contains(&p)))
                || (status == Status::Refused && problem.as_deref().is_some_and(|p| BUSY.contains(&p)));
            let steps = current
                .steps
                .iter()
                .map(|s| match (s.ended_at, status) {
                    (Some(_), _) => s.clone(),
                    (None, Status::Done) => done(s, at),
                    (None, _) => Step {
                        ended_at: Some(at),
                        ..s.clone()
                    },
                })
                .collect();
            Some(Task {
                status,
                problem,
                finished_at: Some(at),
                cancellable: false,
                queue: None,
                stopped_by: (status == Status::Stopped).then(|| stopped_by.unwrap_or_else(|| "reader".into())),
                steps,
                retryable,
                summary: current.sent.as_ref().and_then(summary),
                ..current.clone()
            })
        });
        let Some(ended) = ended else {
            return;
        };
        if let Some(tasks) = self.tasks.upgrade() {
            let mut live = lock(&tasks.live);
            if live.get(&ended.id).is_some_and(|h| std::ptr::eq(h.as_ref(), self)) {
                live.remove(&ended.id);
            }
        }
        self.publish(Event::Changed(Box::new(ended)));
    }
}
