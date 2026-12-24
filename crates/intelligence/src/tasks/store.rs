use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension as _, ToSql};
use tokio::sync::broadcast;
use wordperch_core::thrown::{self, NO_MATCH};
use wordperch_core::utf16;
use wordperch_store::Store;
use wordperch_store::{Error, Result};

use super::model::{AdminTasks, Event, Origin, Part, Sent, Status, Step, Task, TaskKind, Tasks as TaskList};
use super::problems::{STOPPED, explained, outcome};
use super::wire::{Mode, text};
use crate::assistant::{decode, decode_some};
pub use wordperch_intelligence_api::tasks::store::now_ms;
pub use wordperch_intelligence_api::tasks::store::{Link, Start};

mod handle;
mod trail;

pub use handle::Handle;
use trail::Trails;
pub(crate) use trail::{Trail, short};

const MAX_STEPS: usize = 24;
pub const MAX_TRAILS: usize = 64;
pub const MAX_REASONING: usize = 20_000;
pub const MAX_CALLS: usize = 48;
const RETENTION: i64 = 30 * 24 * 3600 * 1000;
const RECENT: i64 = 7 * 24 * 3600 * 1000;
const BUFFER: usize = 512;

pub fn active_since(db: &Connection, millis: i64) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ai_task WHERE status IN ('queued','running') OR started_at>=?1 OR finished_at>=?1)",
        [millis],
        |row| row.get(0),
    )?)
}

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

type Published = (Option<String>, Event);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
pub struct Tasks {
    store: Arc<Store>,
    clock: fn() -> i64,
    live: Mutex<HashMap<String, Arc<Handle>>>,
    events: broadcast::Sender<Published>,
    trails: Mutex<Trails>,
}

#[derive(Debug)]
pub struct Subscription {
    pub snapshot: Event,
    events: broadcast::Receiver<Published>,
    reader: String,
}

impl Subscription {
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

    pub fn announce(&self, reader: &str, event: Event) {
        self.publish(Some(reader.to_owned()), event);
    }

    fn publish(&self, reader: Option<String>, event: Event) {
        drop(self.events.send((reader, event)));
    }

    pub fn running(&self, id: &str) -> Option<Arc<Handle>> {
        lock(&self.live).get(id).cloned()
    }

    pub fn trail(&self, id: &str) -> Vec<Part> {
        let trail = lock(&self.trails).remove(id);
        trail.map_or_else(Vec::new, |t| t.parts(self.now()))
    }

    pub fn start(self: &Arc<Self>, start: Start) -> Result<Arc<Handle>> {
        if start.status.ended() {
            return Err(Error::Internal("Failed requirement."));
        }
        let task = Task {
            id: start.id.clone(),
            kind: start.kind,
            status: start.status,
            origin: start.origin,
            title: utf16::take(utf16::trim(&start.title), 160).into_owned(),
            book: start.book.clone(),
            book_title: start.book_title.as_deref().map(|t| utf16::take(t, 200).into_owned()),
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
            match live.get(&start.id) {
                Some(existing) if existing.reader != start.reader => return Err(Error::Failure("operation_reused")),
                Some(existing) => return Ok(Arc::clone(existing)),
                None => {}
            }
            live.insert(start.id.clone(), Arc::clone(&handle));
        }
        if let Err(e) = self.store.write(|tx| insert(tx, &start, &handle.task())) {
            lock(&self.live).remove(&start.id);
            return Err(e);
        }
        self.publish(start.reader, Event::Changed(Box::new(handle.task())));
        Ok(handle)
    }

    pub async fn run<T>(&self, handle: &Arc<Handle>, work: impl Future<Output = Result<T>>) -> Result<T> {
        let mut stop = handle.stop_signal();
        handle.set_running(true);
        let working = async {
            tokio::select! {
                biased;
                result = work => result,
                _ = stop.wait_for(|stopped| *stopped) => Err(Error::Failure(STOPPED)),
            }
        };
        let result = handle.signal.trace().clone().scope(working).await;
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
                let reason = handle.reason(reason);
                handle.end(outcome(reason), Some(reason));
                Err(Error::Failure(reason))
            }
            Err(other) => {
                handle.signal.failed(&other.to_string());
                handle.end(Status::Failed, Some("server_error"));
                Err(other)
            }
        }
    }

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
            return work(Arc::clone(current)).await;
        }
        start.thread = link.map(|l| l.thread.clone());
        start.message = link.map(|l| l.message.clone());
        start.status = Status::Running;
        start.cancellable = true;
        start.book_title = None;
        let handle = self.start(start)?;
        self.run(&handle, work(Arc::clone(&handle))).await
    }

    pub fn list(&self, reader: &str) -> Result<TaskList> {
        let since = self.now() - RECENT;
        let all = self.read("principal_id=? AND started_at>=?", &[&reader, &since])?;
        let (running, recent): (Vec<Task>, Vec<Task>) = all.into_iter().partition(Task::running);
        Ok(TaskList {
            running: running.into_iter().map(|t| self.shown(t)).collect(),
            recent,
        })
    }

    pub fn get(&self, reader: &str, id: &str) -> Result<Option<Task>> {
        if let Some(handle) = self.running(id).filter(|h| h.reader.as_deref() == Some(reader)) {
            return Ok(Some(handle.task()));
        }
        Ok(self
            .read("principal_id=? AND id=?", &[&reader, &id])?
            .into_iter()
            .next())
    }

    pub fn cancel(&self, reader: &str, id: &str) -> Result<Task> {
        if let Some(handle) = self.running(id).filter(|h| h.reader.as_deref() == Some(reader)) {
            handle.cancel("reader");
            return Ok(handle.task());
        }
        self.get(reader, id)?.ok_or(Error::Failure("ai_task_not_found"))
    }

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

    pub fn cancel_background(&self, id: &str) -> Result<Task> {
        let handle = self
            .running(id)
            .filter(|h| h.task().origin != Origin::Reader)
            .ok_or(Error::Failure("ai_task_not_found"))?;
        handle.cancel("owner");
        Ok(handle.task())
    }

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

    fn task(&self, r: &rusqlite::Row<'_>) -> Result<Task> {
        let unread = || Error::Unhandled(NO_MATCH.to_owned());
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
            provider: decode_some(provider.as_deref(), thrown::Start::Object)?,
            steps: decode(&steps, thrown::Start::Array)?,
            started_at: r.get(10)?,
            finished_at: r.get(11)?,
            problem: r.get(12)?,
            error: None,
            refusal: None,
            cancellable,
            mode: r.get(13)?,
            sent: decode_some(sent.as_deref(), thrown::Start::Object)?,
            retryable: r.get::<_, i64>(15)? != 0,
            summary: r.get(16)?,
            message: r.get(17)?,
            stopped_by: r.get(18)?,
            queue: None,
            id,
        }))
    }
}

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

fn write(store: &Store, task: &Task) -> Result<()> {
    store.write(|tx| {
        tx.execute(
            "UPDATE ai_task SET status=?,steps=?,provider=?,finished_at=?,problem=?,book_title=?,sent=?,
                retryable=?,summary=?,stopped_by=? WHERE id=?",
            rusqlite::params![
                task.status.as_str(),
                text(&task.steps, Mode::Lean),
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

const fn signalled(kind: TaskKind) -> &'static str {
    match (kind, mode(kind)) {
        (_, Some(mode)) => mode,
        (TaskKind::PrepareBooks, None) => "prepare_books",
        (TaskKind::HomeEdition, None) => "home_edition",
        (TaskKind::Preview, None) => "preview",
        (_, None) => "other",
    }
}

pub const fn mode(kind: TaskKind) -> Option<&'static str> {
    match kind {
        TaskKind::Ask => Some("ask"),
        TaskKind::Explain => Some("explain"),
        TaskKind::Word => Some("words"),
        TaskKind::Describe => Some("xray"),
        TaskKind::Recap => Some("recap"),
        TaskKind::Quiz | TaskKind::Compare | TaskKind::StudyPrompt => Some("study"),
        TaskKind::Talk => Some("talk"),
        TaskKind::PrepareBooks | TaskKind::HomeEdition | TaskKind::Tidy | TaskKind::Preview | TaskKind::Other => None,
    }
}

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
    let joined = utf16::trim(&joined);
    if utf16::utf16_len(joined) <= max {
        joined.to_owned()
    } else {
        format!(
            "{}…",
            utf16::take(joined, max - 1).trim_end_matches(utf16::is_whitespace)
        )
    }
}
