use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, Row, ToSql};
use tokio::sync::watch;
use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::spaces::LATER_TITLE;
use wordperch_store::{Error, Result};

use self::names::{Among, Names};
use crate::assistant::{decode, decode_some};
use crate::preferences;
use crate::projects;
use crate::spaces;
use crate::tasks::model::Event;
use crate::tasks::model::{Message, ModelChoice, Part, Role, Thread, ThreadPage, Threads as ThreadList};
use crate::tasks::problems::{BUDGET, EMPTY};
use crate::tasks::store::Tasks;
use crate::tasks::wire::{Mode, text};
use wordperch_intelligence_api::projects::MOVABLE;
pub use wordperch_intelligence_api::rules::titles::UNTITLED;
use wordperch_intelligence_api::spaces::{Fence, Space};
pub use wordperch_intelligence_api::threads::ACCOUNT_PREFIX;
pub use wordperch_intelligence_api::threads::ANSWERED;
pub use wordperch_intelligence_api::threads::Answer;
pub use wordperch_intelligence_api::threads::{Filter, NewThread, Outgoing, Question, Spoken, ThreadChange};
mod keep;
mod list;
pub(crate) mod names;
mod preview;
mod send;

pub const MODES: [&str; 8] = ["ask", "explain", "words", "xray", "recap", "study", "notes", "talk"];
const COLUMNS: usize = 15;
const RETRYABLE: [&str; 11] = [
    "provider_not_allowed",
    "local_provider_busy",
    "local_provider_unavailable",
    "provider_unavailable",
    "upstream_unavailable",
    "openrouter_free_busy",
    "server_restarted",
    "server_error",
    "provider_outcome_unknown",
    EMPTY,
    BUDGET,
];

pub fn mode_label(mode: &str) -> String {
    if mode == "xray" {
        return "X-Ray".into();
    }
    let mut chars = mode.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReaderAccounts {
    pub ids: Vec<String>,
    pub settings_default: Option<String>,
}

impl ReaderAccounts {
    pub fn read(db: &Connection, reader: &str, ids: Vec<String>) -> Result<Self> {
        let settings_default = Some(preferences::read(db, reader)?.settings.default_model);
        Ok(Self { ids, settings_default })
    }
}

pub type AccountsOf<'a> = wordperch_intelligence_api::threads::AccountsOf<'a, wordperch_store::Sqlite, ReaderAccounts>;
pub type SharedAccounts = wordperch_intelligence_api::threads::SharedAccounts<wordperch_store::Sqlite, ReaderAccounts>;
pub type Answerer = wordperch_intelligence_api::threads::Answerer<wordperch_store::Sqlite>;

struct Raw {
    reader: String,
    thread: Thread,
    books: Vec<String>,
}

#[derive(Debug)]
struct Writing {
    task: String,
    stop: watch::Sender<bool>,
}

#[derive(Debug)]
pub struct Threads {
    tasks: Arc<Tasks>,
    writing: Mutex<HashMap<String, Writing>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn usable(choice: Option<&ModelChoice>) -> Result<Option<ModelChoice>> {
    let Some(choice) = choice.filter(|c| !utf16::is_blank(&c.account)) else {
        return Ok(None);
    };
    if !choice.account.starts_with(ACCOUNT_PREFIX)
        || utf16::utf16_len(&choice.account) > 200
        || choice.model.as_deref().map_or(0, utf16::utf16_len) > 200
    {
        return Err(Error::Failure("invalid_ai_thread"));
    }
    Ok(Some(choice.clone()))
}

fn clean_title(text: &str) -> Result<String> {
    let first = utf16::lines(utf16::trim(text)).into_iter().next().unwrap_or_default();
    let line: String = first.chars().filter(|c| !utf16::is_iso_control(*c)).collect();
    let line = utf16::trim(&line);
    if line.is_empty() {
        return Err(Error::Failure("invalid_ai_thread"));
    }
    if utf16::utf16_len(line) <= 80 {
        Ok(line.to_owned())
    } else {
        Ok(format!(
            "{}…",
            utf16::take(line, 79).trim_end_matches(utf16::is_whitespace)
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

    fn live(&self, id: &str) -> Option<String> {
        lock(&self.writing).get(id).map(|w| w.task.clone())
    }

    fn resolved(db: &Connection, reader: &str, threads: Vec<Thread>, accounts: AccountsOf<'_>) -> Result<Vec<Thread>> {
        if threads.is_empty() {
            return Ok(threads);
        }
        let mine = accounts(db)?;
        if threads.iter().all(|t| t.choice.is_some()) {
            return Ok(threads);
        }
        let mut used = chosen(db, reader)?.into_iter().map(|(_, choice)| choice);
        let known = |choice: &ModelChoice| mine.ids.contains(&choice.account);
        let picked = mine.settings_default.clone().filter(|d| d.starts_with(ACCOUNT_PREFIX));
        let default = if let Some(picked) = picked {
            used.next().filter(known).or(Some(ModelChoice::account(picked)))
        } else {
            used.find(known)
                .or_else(|| mine.ids.first().cloned().map(ModelChoice::account))
        };
        Ok(threads
            .into_iter()
            .map(|t| Thread {
                choice: t.choice.or_else(|| default.clone()),
                ..t
            })
            .collect())
    }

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
            .is_some_and(|b| !(1..=128).contains(&utf16::utf16_len(b)))
            || input.project.is_some() && !MOVABLE.contains(&input.mode.as_str())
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
                    book_title.map(|t| utf16::take(t, 200).into_owned()),
                    choice,
                    at,
                    at
                ],
            )?;
            if let Some(project) = &input.project {
                projects::place(tx, reader, id, Some(project), at)?;
            }
            Ok::<_, Error>(())
        })?;
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        Ok(thread)
    }

    pub fn favor(&self, reader: &str, favorites: &[ModelChoice]) -> Result<()> {
        let refused = Err(Error::Failure("invalid_preferences"));
        if favorites.len() > 24
            || favorites
                .iter()
                .enumerate()
                .any(|(i, f)| favorites.iter().take(i).any(|g| g == f))
        {
            return refused;
        }
        for favorite in favorites {
            if usable(Some(favorite))?.as_ref() != Some(favorite) {
                return refused;
            }
        }
        self.tasks
            .store()
            .write(|tx| preferences::favor_chat_models(tx, reader, favorites))
    }

    pub fn page(&self, db: &Connection, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<ThreadPage> {
        let thread = self.thread(db, reader, id, accounts)?;
        Ok(ThreadPage {
            thread,
            messages: messages(db, id)?,
        })
    }

    pub fn change(&self, reader: &str, id: &str, change: &ThreadChange, accounts: AccountsOf<'_>) -> Result<Thread> {
        let before = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        if change.project.is_some() && before.live_task.is_some() {
            return Err(Error::Failure("ai_thread_busy"));
        }
        self.tasks.store().write(|tx| {
            let set = |column: &str, value: &dyn ToSql| {
                tx.execute(
                    &format!("UPDATE ai_thread SET {column}=? WHERE id=?"),
                    rusqlite::params![value, id],
                )
            };
            if let Some(title) = &change.title {
                set("title", &names::chosen_by_reader(&clean_title(title)?))?;
                spaces::retitled(tx, id)?;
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
            if let Some(project) = &change.project {
                let project = Some(project.as_str()).filter(|project| !project.is_empty());
                projects::place(tx, reader, id, project, self.tasks.now())?;
            }
            Ok::<_, Error>(())
        })?;
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        if before.project != thread.project {
            for space in [Space::of(&before), Space::of(&thread)].into_iter().flatten() {
                self.tasks.announce(reader, Event::Space(space));
            }
        }
        Ok(thread)
    }

    pub fn delete(&self, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<()> {
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        if let Some(writing) = lock(&self.writing).remove(id) {
            writing.stop.send_replace(true);
        }
        self.tasks.store().write(|tx| {
            tx.execute("DELETE FROM ai_thread WHERE id=? AND principal_id=?", [id, reader])?;
            Ok::<_, Error>(())
        })?;
        if let Some(space) = Space::of(&thread) {
            self.tasks.announce(reader, Event::Space(space));
        }
        Ok(())
    }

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
                Err(Error::Failure(_) | Error::Unhandled(_)) => Ok(false),
                Err(other) => Err(other),
            })?;
        if !mine {
            return Ok(false);
        }
        self.stop(reader, &id, accounts)?;
        Ok(true)
    }

    pub fn thread(&self, db: &Connection, reader: &str, id: &str, accounts: AccountsOf<'_>) -> Result<Thread> {
        let found = self.read(db, "t.principal_id=? AND t.id=?", &[&reader, &id])?;
        let thread = Self::resolved(db, reader, found, accounts)?;
        thread.into_iter().next().ok_or(Error::Failure("ai_thread_not_found"))
    }

    fn read(&self, db: &Connection, clause: &str, args: &[&dyn ToSql]) -> Result<Vec<Thread>> {
        let found = self.rows(db, ("", ""), clause, args, |_| Ok(true))?;
        Self::dressed(db, found, None)
    }

    fn dressed(db: &Connection, found: Vec<(Raw, bool)>, fences: Option<&[Fence]>) -> Result<Vec<Thread>> {
        let Some((first, _)) = found.first() else {
            return Ok(Vec::new());
        };
        let among = if found.len() == 1 {
            Among::Beside(&first.thread.id)
        } else {
            Among::Every
        };
        let names = Names::read(db, &first.reader, among)?;
        let mut threads = Vec::with_capacity(found.len());
        for (Raw { mut thread, books, .. }, titled) in found {
            let near = |fences: &[Fence]| -> Vec<Fence> {
                let near = fences.iter().filter(|fence| books.contains(&fence.book));
                near.cloned().collect()
            };
            let at = fences.map(near);
            let at = at.as_deref();
            let title = if titled { names.shown(db, &thread.id, at)? } else { None };
            thread.later = title.is_none();
            thread.title = title.unwrap_or_else(|| LATER_TITLE.to_owned());
            let line = if thread.later || thread.live_task.is_some() {
                None
            } else {
                preview::line(db, &thread.id, at)?
            };
            thread.preview = Some(summary(&thread.mode, thread.live_task.is_some(), line.as_deref()));
            threads.push(thread);
        }
        Ok(threads)
    }

    fn rows<T>(
        &self,
        db: &Connection,
        (before, columns): (&str, &str),
        clause: &str,
        args: &[&dyn ToSql],
        extra: impl Fn(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<(Raw, T)>> {
        let mut statement = db.prepare(&format!(
            "{before}SELECT t.id,t.title,t.mode,t.book_id,t.book_title,t.pinned,t.archived,t.choice,t.created_at,
            t.updated_at,t.principal_id,(SELECT count(*) FROM ai_message m WHERE m.thread_id=t.id),t.project_id,
            (SELECT j.name FROM ai_project j WHERE j.id=t.project_id),
            (SELECT group_concat(x.book_id,char(10)) FROM ai_chat_book x WHERE x.thread_id=t.id){columns}
            FROM ai_thread t WHERE {clause}"
        ))?;
        let mut rows = statement.query(args)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let choice: Option<String> = r.get(7)?;
            let writing = self.live(&id);
            let thread = Thread {
                title: r.get(1)?,
                preview: None,
                book: r.get(3)?,
                book_title: r.get(4)?,
                project: r.get(12)?,
                project_name: r.get(13)?,
                pinned: r.get::<_, i64>(5)? != 0,
                archived: r.get::<_, i64>(6)? != 0,
                choice: decode_some(choice.as_deref(), Start::Object)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
                live_task: writing,
                messages: r.get(11)?,
                later: false,
                found: None,
                mode: r.get(2)?,
                id,
            };
            let others: Option<String> = r.get(14)?;
            let mut books: Vec<String> = others.iter().flat_map(|all| all.lines()).map(str::to_owned).collect();
            books.extend(thread.book.clone());
            let reader = r.get(10)?;
            out.push((Raw { reader, thread, books }, extra(r)?));
        }
        Ok(out)
    }
}

fn summary(mode: &str, writing: bool, line: Option<&str>) -> String {
    let mode = mode_label(mode);
    match (writing, line) {
        (true, _) => format!("{mode} · writing"),
        (false, Some(line)) => format!("{mode} · {line}"),
        (false, None) => mode,
    }
}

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

pub fn messages(db: &Connection, thread: &str) -> Result<Vec<Message>> {
    messages_where(db, thread, |_| true)
}

pub fn messages_where(db: &Connection, thread: &str, wanted: impl Fn(&str) -> bool) -> Result<Vec<Message>> {
    let mut statement = db.prepare(
        "SELECT id,role,parts,task_id,provider,sent,elapsed_ms,scope,created_at,context FROM ai_message
            WHERE thread_id=? ORDER BY seq LIMIT 500",
    )?;
    let mut rows = statement.query([thread])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let json = |i: usize| r.get::<_, Option<String>>(i);
        let id: String = r.get(0)?;
        if !wanted(&id) {
            continue;
        }
        out.push(Message {
            id,
            thread: thread.to_owned(),
            role: if r.get::<_, String>(1)? == "reader" {
                Role::Reader
            } else {
                Role::Assistant
            },
            parts: decode(&r.get::<_, String>(2)?, Start::Array)?,
            task: r.get(3)?,
            provider: decode_some(json(4)?.as_deref(), Start::Object)?,
            sent: decode_some(json(5)?.as_deref(), Start::Object)?,
            elapsed_ms: r.get(6)?,
            scope: decode_some(json(7)?.as_deref(), Start::Object)?,
            created_at: r.get(8)?,
            context: decode_some(json(9)?.as_deref(), Start::Array)?.unwrap_or_default(),
        });
    }
    Ok(out)
}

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
            utf16::take(&searchable.join("\n"), 20_000),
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

fn uuid_shaped(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}
