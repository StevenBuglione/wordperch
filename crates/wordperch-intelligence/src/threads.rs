//! Saved AI conversations (Kotlin `AiThreadStore`, #211), answered as tasks in [`Tasks`].
//!
//! A conversation is one row of `ai_thread` and its messages in `ai_message`. While an answer is being written the
//! conversation is *writing*: one answer at a time, kept in memory, so a restart forgets it (its task is swept as
//! `server_restarted`). Every change is announced on the reader's task stream as a `thread` or `message` event.
//!
//! A conversation remembers the account and model it answers with. One whose account the reader no longer has shows
//! the reader's default for its mode instead ([`Threads::resolved`]); with no accounts at all, none.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension as _, ToSql};
use serde::Deserialize;
use tokio::sync::watch;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

use crate::assistant::KOTLIN_ANSWERS;
use crate::preferences;
use crate::tasks::model::Event;
use crate::tasks::model::{
    Context, Message, ModelChoice, Part, Role, Scope, SendResult, Thread, ThreadPage, Threads as ThreadList,
};
use crate::tasks::problems::{STOPPED, words};
use crate::tasks::store::{Link, Tasks};
use crate::tasks::wire::{Mode, text};

/// The modes a conversation's message is answered in (`ANSWERED`).
pub const ANSWERED: [&str; 3] = ["ask", "explain", "words"];
/// Every mode a conversation may have (`MODES`).
pub const MODES: [&str; 8] = ["ask", "explain", "words", "xray", "recap", "study", "notes", "talk"];
/// A new conversation's title until its first question names it.
pub const UNTITLED: &str = "New conversation";
/// Problems a retry may fix, on an answer's problem part (`AiThreadStore.RETRYABLE`).
const RETRYABLE: [&str; 9] = [
    "local_provider_busy",
    "local_provider_unavailable",
    "provider_unavailable",
    "upstream_unavailable",
    "openrouter_free_busy",
    "server_restarted",
    "server_error",
    "provider_outcome_unknown",
    "ai_answer_empty",
];

/// `AccountRoute.PREFIX`: the choice id of a reader's own AI account.
pub const ACCOUNT_PREFIX: &str = "account:";

/// `modeLabel`: X-Ray, or the mode with a capital.
pub fn mode_label(mode: &str) -> String {
    if mode == "xray" {
        return "X-Ray".into();
    }
    let mut chars = mode.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// `ReaderAccounts`: the reader's own AI accounts, by choice id, and their default model in Settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReaderAccounts {
    pub ids: Vec<String>,
    pub settings_default: Option<String>,
}

impl ReaderAccounts {
    /// `Library.aiAccounts`: `ids`, the reader's routes, with their default model from their settings.
    pub fn read(db: &Connection, reader: &str, ids: Vec<String>) -> Result<Self> {
        let settings_default = Some(preferences::read(db, reader)?.settings.default_model);
        Ok(Self { ids, settings_default })
    }
}

/// Where the reader's accounts come from: called only when a conversation's choice needs checking.
pub type AccountsOf<'a> = &'a dyn Fn(&Connection) -> Result<ReaderAccounts>;
/// The same, kept for an answer written in the background.
pub type SharedAccounts = Arc<dyn Fn(&Connection) -> Result<ReaderAccounts> + Send + Sync>;

/// `NewAiThread`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewThread {
    pub mode: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
}

/// `AiThreadChange`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadChange {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
    #[serde(default)]
    pub archived: Option<bool>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
}

/// `AiSend`: the reader's message to a conversation.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Outgoing {
    pub text: String,
    pub operation_id: String,
    #[serde(default)]
    pub context: Vec<Context>,
    #[serde(default)]
    pub choice: Option<ModelChoice>,
}

/// `GET …/threads`' filters.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub book: Option<String>,
    pub mode: Option<String>,
    pub q: Option<String>,
    pub archived: bool,
}

/// `AiAnswer`: what an answerer wrote, how far it read, and the line the list shows.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub parts: Vec<Part>,
    pub scope: Option<Scope>,
    pub line: Option<String>,
}

/// What an answer is asked for (`AiAnswerer`'s parameters).
#[derive(Debug, Clone)]
pub struct Question {
    /// The conversation, with the choice the answer uses.
    pub thread: Thread,
    pub message: Message,
    pub earlier: Vec<Message>,
    pub choice: ModelChoice,
    /// The operation id: the answer's task id.
    pub operation: String,
    /// The conversation and message a task started for this answer joins ([`Tasks::within`]).
    pub link: Link,
}

/// `AiAnswerer`: writes the answer to a question, as AI tasks of its own. A failure becomes a problem part.
pub type Answerer = Arc<dyn Fn(Question) -> Pin<Box<dyn Future<Output = Result<Answer>> + Send>> + Send + Sync>;

/// The answer being written in one conversation (`Writing`).
#[derive(Debug)]
struct Writing {
    task: String,
    stop: watch::Sender<bool>,
}

/// `AiThreadStore`.
#[derive(Debug)]
pub struct Threads {
    tasks: Arc<Tasks>,
    writing: Mutex<HashMap<String, Writing>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `usable`: a choice worth keeping. A blank account is none; one that isn't an account route, or too long, is
/// refused.
fn usable(choice: Option<&ModelChoice>) -> Result<Option<ModelChoice>> {
    let Some(choice) = choice.filter(|c| !kotlin::is_blank(&c.account)) else {
        return Ok(None);
    };
    if !choice.account.starts_with(ACCOUNT_PREFIX)
        || kotlin::utf16_len(&choice.account) > 200
        || choice.model.as_deref().map_or(0, kotlin::utf16_len) > 200
    {
        return Err(Error::Failure("invalid_ai_thread"));
    }
    Ok(Some(choice.clone()))
}

/// `cleanTitle`: the first line, without control characters, at most 80 characters.
fn clean_title(text: &str) -> Result<String> {
    let first = kotlin::lines(kotlin::trim(text)).into_iter().next().unwrap_or_default();
    let line: String = first.chars().filter(|c| !kotlin::is_iso_control(*c)).collect();
    let line = kotlin::trim(&line);
    if line.is_empty() {
        return Err(Error::Failure("invalid_ai_thread"));
    }
    if kotlin::utf16_len(line) <= 80 {
        Ok(line.to_owned())
    } else {
        Ok(format!(
            "{}…",
            kotlin::take(line, 79).trim_end_matches(kotlin::is_whitespace)
        ))
    }
}

fn choice_text(choice: &ModelChoice) -> String {
    text(choice, Mode::Lean)
}

impl Threads {
    pub fn new(tasks: Arc<Tasks>) -> Self {
        Self {
            tasks,
            writing: Mutex::new(HashMap::new()),
        }
    }

    pub fn tasks(&self) -> &Arc<Tasks> {
        &self.tasks
    }

    /// The task writing the answer in conversation `id`, if one is.
    fn live(&self, id: &str) -> Option<String> {
        lock(&self.writing).get(id).map(|w| w.task.clone())
    }

    /// `resolved`: each conversation whose account the reader no longer has, with their default for its mode.
    fn resolved(db: &Connection, reader: &str, threads: Vec<Thread>, accounts: AccountsOf<'_>) -> Result<Vec<Thread>> {
        if threads.is_empty() {
            return Ok(threads);
        }
        let mine = accounts(db)?;
        let known = |choice: &Option<ModelChoice>| choice.as_ref().is_some_and(|c| mine.ids.contains(&c.account));
        if threads.iter().all(|t| known(&t.choice)) {
            return Ok(threads);
        }
        let picked = chosen(db, reader)?;
        let fallback = mine
            .settings_default
            .clone()
            .filter(|d| mine.ids.contains(d))
            .or_else(|| mine.ids.first().cloned())
            .map(ModelChoice::account);
        let default = |mode: &str| {
            picked
                .iter()
                .find(|(m, _)| m == mode)
                .map(|(_, c)| c.clone())
                .filter(|c| mine.ids.contains(&c.account))
                .or_else(|| fallback.clone())
        };
        Ok(threads
            .into_iter()
            .map(|t| {
                if known(&t.choice) {
                    t
                } else {
                    Thread {
                        choice: default(&t.mode),
                        ..t
                    }
                }
            })
            .collect())
    }

    /// `create`: a new conversation in `input.mode`, about a book the caller checked the reader may open.
    pub fn create(
        &self,
        reader: &str,
        input: &NewThread,
        book_title: Option<&str>,
        id: &str,
        accounts: AccountsOf<'_>,
    ) -> Result<Thread> {
        if !MODES.contains(&input.mode.as_str()) {
            return Err(Error::Failure("invalid_ai_thread"));
        }
        if input
            .book
            .as_deref()
            .is_some_and(|b| !(1..=128).contains(&kotlin::utf16_len(b)))
        {
            return Err(Error::Failure("invalid_ai_thread"));
        }
        let title = match &input.title {
            Some(title) => clean_title(title)?,
            None => UNTITLED.to_owned(),
        };
        let at = self.tasks.now();
        let choice = usable(input.choice.as_ref())?.as_ref().map(choice_text);
        self.tasks.store().write(|tx| {
            tx.execute(
                "INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,choice,created_at,updated_at)
                    VALUES(?,?,?,?,?,?,?,?,?)",
                rusqlite::params![
                    id,
                    reader,
                    title,
                    input.mode,
                    input.book,
                    book_title.map(|t| kotlin::take(t, 200).into_owned()),
                    choice,
                    at,
                    at
                ],
            )?;
            Ok::<_, Error>(())
        })?;
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        Ok(thread)
    }

    /// `favor`: the models the reader starred, at most 24, each once and each a usable choice.
    pub fn favor(&self, reader: &str, favorites: &[ModelChoice]) -> Result<()> {
        let refused = Err(Error::Failure("invalid_preferences"));
        if favorites.len() > 24 || favorites.iter().enumerate().any(|(i, f)| favorites[..i].contains(f)) {
            return refused;
        }
        // In order, as Kotlin's `any`: an account that isn't offered is `invalid_ai_thread`, a blank one isn't usable.
        for favorite in favorites {
            if usable(Some(favorite))?.as_ref() != Some(favorite) {
                return refused;
            }
        }
        self.tasks
            .store()
            .write(|tx| preferences::favor_chat_models(tx, reader, favorites))
    }

    /// `list`: the reader's conversations that match, pinned first, then the latest.
    pub fn list(&self, db: &Connection, reader: &str, filter: &Filter, accounts: AccountsOf<'_>) -> Result<ThreadList> {
        let mut clause = String::from("t.principal_id=? AND t.archived=?");
        let archived = i64::from(filter.archived);
        let mut args: Vec<&dyn ToSql> = vec![&reader, &archived];
        if let Some(book) = &filter.book {
            clause.push_str(" AND t.book_id=?");
            args.push(book);
        }
        if let Some(mode) = &filter.mode {
            clause.push_str(" AND t.mode=?");
            args.push(mode);
        }
        let like = filter
            .q
            .as_deref()
            .map(kotlin::trim)
            .filter(|q| !q.is_empty())
            .map(|q| {
                format!(
                    "%{}%",
                    kotlin::take(q, 100)
                        .replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                )
            });
        if let Some(like) = &like {
            clause.push_str(
                " AND (t.title LIKE ? ESCAPE '\\' OR EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id
                AND m.text LIKE ? ESCAPE '\\'))",
            );
            args.push(like);
            args.push(like);
        }
        clause.push_str(" ORDER BY t.pinned DESC, t.updated_at DESC LIMIT 200");
        let threads = self.read(db, &clause, &args)?;
        Ok(ThreadList {
            threads: Self::resolved(db, reader, threads, accounts)?,
        })
    }

    /// `page`: a conversation and its messages.
    pub fn page(&self, db: &Connection, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<ThreadPage> {
        let thread = self.thread(db, reader, id, accounts)?;
        Ok(ThreadPage {
            thread,
            messages: messages(db, id)?,
        })
    }

    /// `change`: renames, pins, archives or changes the model of one of the reader's conversations.
    pub fn change(&self, reader: &str, id: &str, change: &ThreadChange, accounts: AccountsOf<'_>) -> Result<Thread> {
        self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.store().write(|tx| {
            let set = |column: &str, value: &dyn ToSql| {
                tx.execute(
                    &format!("UPDATE ai_thread SET {column}=? WHERE id=?"),
                    rusqlite::params![value, id],
                )
            };
            if let Some(title) = &change.title {
                set("title", &clean_title(title)?)?;
            }
            if let Some(pinned) = change.pinned {
                set("pinned", &i64::from(pinned))?;
            }
            if let Some(archived) = change.archived {
                set("archived", &i64::from(archived))?;
            }
            if let Some(choice) = &change.choice {
                set("choice", &usable(Some(choice))?.as_ref().map(choice_text))?;
            }
            Ok::<_, Error>(())
        })?;
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        Ok(thread)
    }

    /// `delete`: the conversation and its messages; an answer being written stops.
    pub fn delete(&self, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<()> {
        self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        if let Some(writing) = lock(&self.writing).remove(id) {
            writing.stop.send_replace(true);
        }
        self.tasks.store().write(|tx| {
            tx.execute("DELETE FROM ai_thread WHERE id=? AND principal_id=?", [id, reader])?;
            Ok(())
        })
    }

    /// `stop`: Stop on the answer being written, if one is; the conversation.
    pub fn stop(&self, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<Thread> {
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        let writing = lock(&self.writing).get(id).map(|w| (w.task.clone(), w.stop.clone()));
        let Some((task, stop)) = writing else {
            return Ok(thread);
        };
        if let Some(handle) = self
            .tasks
            .running(&task)
            .filter(|h| h.reader.as_deref() == Some(reader))
        {
            handle.cancel("reader");
        }
        stop.send_replace(true);
        Ok(thread)
    }

    /// `stopTask`: Stop on a task that writes one of the reader's answers. False when none does.
    pub fn stop_task(&self, reader: &str, task: &str, accounts: AccountsOf<'_>) -> Result<bool> {
        let id = lock(&self.writing)
            .iter()
            .find(|(_, w)| w.task == task)
            .map(|(id, _)| id.clone());
        let Some(id) = id else {
            return Ok(false);
        };
        let mine = self
            .tasks
            .store()
            .read(|db| match self.thread(db, reader, &id, accounts) {
                Ok(_) => Ok(true),
                Err(Error::Failure(_)) => Ok(false),
                Err(other) => Err(other),
            })?;
        if !mine {
            return Ok(false);
        }
        self.stop(reader, &id, accounts)?;
        Ok(true)
    }

    /// `thread`: one of the reader's conversations, or `ai_thread_not_found`.
    pub fn thread(&self, db: &Connection, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<Thread> {
        let found = self.read(db, "t.principal_id=? AND t.id=?", &[&reader, &id])?;
        let thread = Self::resolved(db, reader, found, accounts)?;
        thread.into_iter().next().ok_or(Error::Failure("ai_thread_not_found"))
    }

    fn read(&self, db: &Connection, clause: &str, args: &[&dyn ToSql]) -> Result<Vec<Thread>> {
        let mut statement = db.prepare(&format!(
            "SELECT t.id,t.title,t.mode,t.book_id,t.book_title,t.pinned,t.archived,t.choice,t.created_at,
            t.updated_at,t.last_line,(SELECT count(*) FROM ai_message m WHERE m.thread_id=t.id) FROM ai_thread t WHERE {clause}"
        ))?;
        let mut rows = statement.query(args)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let mode: String = r.get(2)?;
            let line: Option<String> = r.get(10)?;
            let choice: Option<String> = r.get(7)?;
            let writing = self.live(&id);
            let suffix = match (&writing, &line) {
                (Some(_), _) => " · writing".to_owned(),
                (None, Some(line)) => format!(" · {line}"),
                (None, None) => String::new(),
            };
            out.push(Thread {
                title: r.get(1)?,
                preview: Some(format!("{}{suffix}", mode_label(&mode))),
                book: r.get(3)?,
                book_title: r.get(4)?,
                pinned: r.get::<_, i64>(5)? != 0,
                archived: r.get::<_, i64>(6)? != 0,
                choice: choice
                    .map(|c| serde_json::from_str(&c))
                    .transpose()
                    .map_err(|_| Error::Failure(KOTLIN_ANSWERS))?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
                live_task: writing,
                messages: r.get(11)?,
                mode,
                id,
            });
        }
        Ok(out)
    }
}

/// `chosen`: the latest choice per mode, in the order the modes were last used.
pub fn chosen(db: &Connection, reader: &str) -> Result<Vec<(String, ModelChoice)>> {
    let mut statement = db.prepare(
        "SELECT mode, choice FROM ai_thread WHERE principal_id=? AND choice IS NOT NULL ORDER BY updated_at DESC",
    )?;
    let mut rows = statement.query([reader])?;
    let mut out: Vec<(String, ModelChoice)> = Vec::new();
    while let Some(r) = rows.next()? {
        let mode: String = r.get(0)?;
        if out.iter().any(|(m, _)| *m == mode) {
            continue;
        }
        if let Ok(choice) = serde_json::from_str::<ModelChoice>(&r.get::<_, String>(1)?) {
            out.push((mode, choice));
        }
    }
    Ok(out)
}

/// `recent`: the choices of the reader's last 40 conversations with one, each once.
pub fn recent(db: &Connection, reader: &str) -> Result<Vec<ModelChoice>> {
    let mut statement = db.prepare(
        "SELECT choice FROM ai_thread WHERE principal_id=? AND choice IS NOT NULL ORDER BY updated_at DESC LIMIT 40",
    )?;
    let mut rows = statement.query([reader])?;
    let mut out: Vec<ModelChoice> = Vec::new();
    while let Some(r) = rows.next()? {
        if let Ok(choice) = serde_json::from_str::<ModelChoice>(&r.get::<_, String>(0)?)
            && !out.contains(&choice)
        {
            out.push(choice);
        }
    }
    Ok(out)
}

/// `messages`: a conversation's first 500 messages, in order. A message Kotlin can't read is left to Kotlin.
pub fn messages(db: &Connection, thread: &str) -> Result<Vec<Message>> {
    let unread = |_| Error::Failure(KOTLIN_ANSWERS);
    let mut statement = db.prepare(
        "SELECT id,role,parts,task_id,provider,sent,elapsed_ms,scope,created_at,context FROM ai_message
            WHERE thread_id=? ORDER BY seq LIMIT 500",
    )?;
    let mut rows = statement.query([thread])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let json = |i: usize| r.get::<_, Option<String>>(i);
        out.push(Message {
            id: r.get(0)?,
            thread: thread.to_owned(),
            role: if r.get::<_, String>(1)? == "reader" {
                Role::Reader
            } else {
                Role::Assistant
            },
            parts: serde_json::from_str(&r.get::<_, String>(2)?).map_err(unread)?,
            task: r.get(3)?,
            provider: json(4)?.map(|p| serde_json::from_str(&p)).transpose().map_err(unread)?,
            sent: json(5)?.map(|s| serde_json::from_str(&s)).transpose().map_err(unread)?,
            elapsed_ms: r.get(6)?,
            scope: json(7)?.map(|s| serde_json::from_str(&s)).transpose().map_err(unread)?,
            created_at: r.get(8)?,
            context: json(9)?
                .map(|c| serde_json::from_str(&c))
                .transpose()
                .map_err(unread)?
                .unwrap_or_default(),
        });
    }
    Ok(out)
}

/// `insert`: a message, after the conversation's last.
pub fn insert(db: &Connection, reader: &str, message: &Message) -> Result<()> {
    let searchable: Vec<String> = message.parts.iter().map(Part::searchable).collect();
    db.execute(
        "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,task_id,provider,sent,elapsed_ms,
            scope,created_at,seq,context) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,(SELECT coalesce(max(seq),0)+1 FROM ai_message WHERE thread_id=?),?)",
        rusqlite::params![
            message.id,
            message.thread,
            reader,
            message.role.as_str(),
            text(&message.parts, Mode::Lean),
            kotlin::take(&searchable.join("\n"), 20_000),
            message.task,
            message.provider.as_ref().map(|p| text(p, Mode::Lean)),
            message.sent.as_ref().map(|s| text(s, Mode::Lean)),
            message.elapsed_ms,
            message.scope.as_ref().map(|s| text(s, Mode::Lean)),
            message.created_at,
            message.thread,
            (!message.context.is_empty()).then(|| text(&message.context, Mode::Lean)),
        ],
    )?;
    Ok(())
}

/// The operation id a send names: a UUID.
fn uuid_shaped(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Threads {
    /// `send`: saves the reader's message and starts its answer in the background, as the task named by the
    /// operation id. A retry with the same operation id is the same send; one answer is written at a time.
    pub fn send(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        input: &Outgoing,
        shared: &SharedAccounts,
        answer: Answerer,
    ) -> Result<SendResult> {
        let accounts: AccountsOf<'_> = shared.as_ref();
        let question = question_of(input)?;
        let (before, earlier) = self.tasks.store().read(|db| {
            let before = self.thread(db, reader, id, accounts)?;
            Ok::<_, Error>((before, messages(db, id)?))
        })?;
        if let Some(saved) = earlier.iter().find(|m| m.id == input.operation_id) {
            return Ok(SendResult {
                message: saved.clone(),
                thread: before,
                task: input.operation_id.clone(),
            });
        }
        if !ANSWERED.contains(&before.mode.as_str()) {
            return Err(Error::Failure("ai_thread_mode_unsupported"));
        }
        if input.context.len() > 8 {
            return Err(Error::Failure("invalid_question"));
        }
        let message = Message {
            id: input.operation_id.clone(),
            thread: id.to_owned(),
            role: Role::Reader,
            parts: vec![Part::Text { text: question.clone() }],
            context: input.context.clone(),
            task: None,
            provider: None,
            sent: None,
            elapsed_ms: None,
            scope: None,
            created_at: self.tasks.now(),
        };
        let choice = usable(input.choice.as_ref())?
            .or_else(|| before.choice.clone())
            .ok_or(Error::Failure("ai_model_required"))?;
        let stop = self.claim(id, &input.operation_id)?;
        let first = earlier.is_empty() && before.title == UNTITLED;
        let saved = self.tasks.store().write(|tx| {
            insert(tx, reader, &message)?;
            tx.execute(
                "UPDATE ai_thread SET updated_at=?, choice=?, title=CASE WHEN ? THEN ? ELSE title END WHERE id=?",
                rusqlite::params![
                    message.created_at,
                    choice_text(&choice),
                    first,
                    clean_title(&question).ok(),
                    id
                ],
            )?;
            Ok::<_, Error>(())
        });
        if let Err(failed) = saved {
            lock(&self.writing).remove(id);
            return Err(failed);
        }
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Message(Box::new(message.clone())));
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        let asked = Question {
            thread: Thread {
                choice: Some(choice.clone()),
                ..before
            },
            message: message.clone(),
            earlier,
            choice,
            operation: input.operation_id.clone(),
            link: Link {
                thread: id.to_owned(),
                message: message.id.clone(),
            },
        };
        self.spawn_answer(reader, id, asked, &stop, (shared.clone(), answer));
        Ok(SendResult {
            message,
            thread,
            task: input.operation_id.clone(),
        })
    }

    /// Marks the conversation as being answered by `task`; one answer at a time.
    fn claim(&self, id: &str, task: &str) -> Result<watch::Sender<bool>> {
        let mut writing = lock(&self.writing);
        if writing.contains_key(id) {
            return Err(Error::Failure("ai_thread_busy"));
        }
        let stop = watch::channel(false).0;
        writing.insert(
            id.to_owned(),
            Writing {
                task: task.to_owned(),
                stop: stop.clone(),
            },
        );
        Ok(stop)
    }

    /// The answer, written in the background; Stop or a deleted conversation ends it with the stopped problem.
    fn spawn_answer(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        asked: Question,
        stop: &watch::Sender<bool>,
        (accounts, answer): (SharedAccounts, Answerer),
    ) {
        let (threads, reader, id) = (self.clone(), reader.to_owned(), id.to_owned());
        let mut stopped = stop.subscribe();
        let operation = asked.operation.clone();
        let started = std::time::Instant::now();
        tokio::spawn(async move {
            let reply = tokio::select! {
                biased;
                _ = stopped.wait_for(|s| *s) => Err(Error::Failure(STOPPED)),
                reply = answer(asked) => reply,
            };
            let reply = reply.unwrap_or_else(|failure| problem_answer(&failure));
            let elapsed = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
            let finish = threads.clone();
            let _ =
                tokio::task::spawn_blocking(move || finish.finish(&reader, &id, &operation, reply, elapsed, &accounts))
                    .await;
        });
    }

    /// `finish`: the answer, after the task's reasoning and tool calls, saved if the conversation still exists.
    fn finish(&self, reader: &str, id: &str, operation: &str, reply: Answer, elapsed: i64, accounts: &SharedAccounts) {
        let task = self.tasks.get(reader, operation).ok().flatten();
        let mut parts = self.tasks.trail(operation);
        let line = reply.line.clone().or_else(|| {
            reply.parts.iter().find_map(|p| match p {
                Part::Text { text } => Some(text.clone()),
                Part::Problem { message, .. } => Some(message.clone()),
                _ => None,
            })
        });
        parts.extend(reply.parts);
        let answer = Message {
            id: wordperch_accounts::uuid().unwrap_or_else(|_| operation.to_owned()),
            thread: id.to_owned(),
            role: Role::Assistant,
            parts,
            context: Vec::new(),
            task: task.as_ref().map(|t| t.id.clone()),
            provider: task.as_ref().and_then(|t| t.provider.clone()),
            sent: task.as_ref().and_then(|t| t.sent.clone()),
            elapsed_ms: Some(elapsed),
            scope: reply.scope,
            created_at: self.tasks.now(),
        };
        let first_line = line.map(|l| kotlin::take(kotlin::lines(&l)[0], 160).into_owned());
        let saved = self.tasks.store().write(|tx| {
            let exists = tx
                .query_row("SELECT 1 FROM ai_thread WHERE id=?", [id], |_| Ok(()))
                .optional()?
                .is_some();
            if exists {
                insert(tx, reader, &answer)?;
                tx.execute(
                    "UPDATE ai_thread SET updated_at=?, last_line=? WHERE id=?",
                    rusqlite::params![answer.created_at, first_line, id],
                )?;
            }
            Ok::<_, Error>(exists)
        });
        lock(&self.writing).remove(id);
        if !matches!(saved, Ok(true)) {
            return;
        }
        self.tasks.announce(reader, Event::Message(Box::new(answer)));
        if let Ok(thread) = self
            .tasks
            .store()
            .read(|db| self.thread(db, reader, id, accounts.as_ref()))
        {
            self.tasks.announce(reader, Event::Thread(Box::new(thread)));
        }
    }
}

/// An answer that failed, as the problem part the conversation shows.
fn problem_answer(failure: &Error) -> Answer {
    let (code, retryable) = match failure {
        Error::Failure(code) => (*code, RETRYABLE.contains(code)),
        _ => ("server_error", true),
    };
    Answer {
        parts: vec![Part::Problem {
            code: code.to_owned(),
            message: words(code).to_owned(),
            retryable,
        }],
        scope: None,
        line: None,
    }
}

/// The reader's question, trimmed, if it may be sent.
fn question_of(input: &Outgoing) -> Result<String> {
    let question = kotlin::trim(&input.text).to_owned();
    if question.is_empty()
        || kotlin::utf16_len(&question) > 2000
        || question.chars().any(|c| kotlin::is_iso_control(c) && c != '\n')
        || !uuid_shaped(&input.operation_id)
    {
        return Err(Error::Failure("invalid_question"));
    }
    Ok(question)
}
