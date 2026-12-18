//! What each agent tool does in the reader's library (Kotlin `Mcp.call` and `Library.agent*`), and the spoiler fence
//! on book text: a passage only from what the reader has read gap-free from the start (`confirmedReach`), at most 2,000
//! characters a call and 12,000 a book a day for each token, summed from `agent_activity`; quotes for a change found
//! only in that same text; nothing from a book the reader keeps private from AI.
//!
//! A reader-facing failure is the tool's error with its explanation, as Kotlin catches `ReaderFailure`; the library not
//! answering is `library_unavailable`.

use std::collections::HashSet;
use std::sync::Arc;

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value, json};
use wordperch_accounts::{Error, now};
use wordperch_domain::kotlin;
use wordperch_library::catalog::{query, states, sync};
use wordperch_library::events::private_book;
use wordperch_library::shelves::JavaDouble;
use wordperch_library::{bookmarks, notes};
use wordperch_mcp::json::Json;
use wordperch_mcp::rpc::{self, Arguments, Bad, Call};
use wordperch_mcp::tokens::{self, AgentAccess};
use wordperch_mcp::tools::{AGENT_BOOK_CHARS, AGENT_PASSAGE_CHARS, CARDS, MAX_CARD, explain};
use wordperch_mcp::turn::{ToolEvent, TurnGrant};
use wordperch_reading::{evidence, position};

use super::super::Api;
use super::super::account::Stop;
use super::super::book::{in_edition, with_book, with_book_titled};
use super::super::browse;
use super::super::catalog::{Reader, scheduled, with_upstream};
use super::super::detail::book_detail;

/// Why a tool stopped.
enum Fail {
    Stop(Stop),
    Bad(Bad),
}

impl From<Stop> for Fail {
    fn from(stop: Stop) -> Self {
        Self::Stop(stop)
    }
}

impl From<Bad> for Fail {
    fn from(bad: Bad) -> Self {
        Self::Bad(bad)
    }
}

impl From<Error> for Fail {
    fn from(error: Error) -> Self {
        Self::Stop(Stop::Fail(error))
    }
}

fn failure(code: &'static str) -> Fail {
    Fail::Stop(Stop::Fail(Error::Failure(code)))
}

/// One tool call of a reader's agent: its result, or the `Stop` that ends the request (`Unanswered` for a tool with
/// no work here).
pub(super) async fn agent(api: &Arc<Api>, access: &AgentAccess, call: &Call) -> Result<String, Stop> {
    match run(api, access, call).await {
        Ok(result) => Ok(result),
        Err(Fail::Bad(Bad::Arguments(text))) => Ok(rpc::tool_error(&text, None)),
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => Ok(rpc::refused(code)),
        Err(Fail::Stop(Stop::Library(_))) => Ok(rpc::library_unavailable()),
        Err(Fail::Stop(stop)) => Err(stop),
    }
}

async fn run(api: &Arc<Api>, access: &AgentAccess, call: &Call) -> Result<String, Fail> {
    let args = Arguments::new(&call.arguments, &call.tool)?;
    let structured = match call.tool.name {
        "search_library" => search(api, access, &args).await?,
        "list_notes" => notes_of(api, access, &args, true).await?,
        "list_highlights" => notes_of(api, access, &args, false).await?,
        "get_note" => note(api, access, &args).await?,
        "get_passage" => passage(api, access, &args).await?,
        "get_study_cards" => cards(api, access, &args).await?,
        "create_note" => create_note(api, access, &args).await?,
        "add_bookmark" => bookmark(api, access, &args).await?,
        "get_book" => to_json(&agent_book(api, access, &args).await?)?,
        "get_reading_position" => to_json(&agent_book(api, access, &args).await?.position())?,
        _ => return Err(Fail::Stop(Stop::Unanswered)),
    };
    Ok(rpc::result(&structured))
}

fn to_json<T: Serialize>(value: &T) -> Result<String, Fail> {
    serde_json::to_string(value).map_err(|_| Fail::Stop(Stop::Fail(Error::Internal("an answer that won't serialize"))))
}

/// A section of a book for an agent (`AgentSection`): its characters, and how many from the start the reader read.
#[derive(Serialize)]
struct AgentSection {
    section: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<i32>,
    characters: i32,
    read: i32,
}

/// A book as an agent sees it (`AgentBook`): what the reader's book page shows, with how far each section was read.
/// What isn't known is left out (`Mcp.json`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentBook {
    id: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    library: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<JavaDouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i32>,
    status: &'static str,
    progress_percent: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapters: Option<i32>,
    private_from_ai: bool,
    sections: Vec<AgentSection>,
}

/// Where the reader is in a book, and how far their confirmed reading reaches (`AgentPosition`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentPosition<'a> {
    book_id: &'a str,
    title: &'a str,
    status: &'static str,
    progress_percent: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapters: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    read_through_section: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    read_through_chapter: Option<i32>,
    read_all: bool,
}

impl AgentBook {
    /// `agentPosition`: the last section the reader's confirmed reading reaches into is what an agent may quote up to.
    fn position(&self) -> AgentPosition<'_> {
        let reached = self.sections.iter().rev().find(|s| s.read > 0);
        AgentPosition {
            book_id: &self.id,
            title: &self.title,
            status: self.status,
            progress_percent: self.progress_percent,
            chapter: self.chapter,
            chapters: self.chapters,
            read_through_section: reached.map(|s| s.section),
            read_through_chapter: reached.and_then(|s| s.chapter),
            read_all: !self.sections.is_empty() && self.sections.iter().all(|s| s.read >= s.characters),
        }
    }
}

/// `get_book` (`agentBook`): the reader's book page, then how far they read each section, numbered as
/// `get_passage` reads them. Nothing is read for a book the reader keeps private from AI.
async fn agent_book(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<AgentBook, Fail> {
    let id = args.required("book_id", 200)?;
    let reader = scheduled(api, &access.principal).await?;
    let detail = book_detail(api, &reader, &id, false).await?;
    let (p, c, b, edition) = (
        access.principal.clone(),
        reader.connection.clone(),
        id.clone(),
        detail.book.edition_id.clone(),
    );
    let (reach, hrefs, state, hidden) = api
        .db(move |store| {
            store.read(|db| {
                let reach = edition
                    .as_deref()
                    .map(|e| evidence::confirmed_reach(db, &p, e))
                    .transpose()?;
                let hrefs = match edition.as_deref() {
                    Some(e) => position::section_hrefs(db, e)?,
                    None => Vec::new(),
                };
                let state = states::reading_states(db, &p, &c)?.remove(&b);
                Ok((reach, hrefs, state, private_book(db, &p, &b)?))
            })
        })
        .await?;
    let sections = detail
        .sections
        .iter()
        .map(|s| AgentSection {
            section: hrefs
                .iter()
                .position(|h| *h == s.href)
                .map_or(s.index, |i| i32::try_from(i).unwrap_or(i32::MAX)),
            chapter: s.chapter,
            characters: s.length,
            read: if hidden {
                0
            } else {
                reach.as_ref().map_or(0, |r| r.prefix(&s.href))
            },
        })
        .collect();
    let (about, series, book) = (detail.about, detail.series, detail.book);
    Ok(AgentBook {
        id,
        author: book.author,
        library: book.library,
        series: series.as_ref().map(|s| s.name.clone()),
        number: series.and_then(|s| s.number),
        description: about.as_ref().and_then(|a| a.summary.clone()),
        genres: about.as_ref().map_or_else(Vec::new, |a| a.genres.clone()),
        year: about.and_then(|a| a.year),
        status: state.as_ref().map_or("unread", |s| s.status),
        progress_percent: state.map_or(book.progress_percent, |s| s.percent),
        chapter: book.chapter,
        chapters: book.chapters,
        private_from_ai: hidden,
        sections,
        title: book.title,
    })
}

/// `search_library`: books matching a query, or the shelf by date added; at most 30.
async fn search(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let query = args
        .string("query", 100)?
        .map_or_else(String::new, |q| kotlin::trim(&q).to_owned());
    let status = args.string("status", 20)?;
    if let Some(status) = status
        .as_deref()
        .filter(|s| !["reading", "unread", "finished"].contains(s))
    {
        return Err(Bad::Arguments(format!("Unknown status: {status}")).into());
    }
    let reader = scheduled(api, &access.principal).await?;
    let books = if query.is_empty() {
        browse::app_shelf(api, &reader, status.as_deref().unwrap_or("all"), None)
            .await?
            .0
    } else {
        let found = browse::app_search(api, &reader, query).await?;
        found
            .into_iter()
            .filter(|b| status.as_deref().is_none_or(|s| b.status == s))
            .collect()
    };
    let listed: Vec<String> = books.iter().take(30).map(browse::ShelfBook::agent).collect();
    Ok(format!(r#"{{"books":[{}]}}"#, listed.join(",")))
}

/// A note as an agent reads it (`AgentNote`): no title or chapter when there is none.
fn agent_note(note: &notes::Note, title: Option<String>) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), note.id.clone().into());
    out.insert("bookId".into(), note.book_id.clone().into());
    if let Some(title) = title {
        out.insert("bookTitle".into(), title.into());
    }
    if let Some(chapter) = note.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("quote".into(), note.quote.clone().into());
    out.insert("note".into(), note.body.clone().into());
    out.insert("createdAt".into(), note.created_at.into());
    out.insert("updatedAt".into(), note.updated_at.into());
    Value::Object(out)
}

/// `visibleBooks`: which of `ids` the reader may still see, by the catalogue once it is ready and lists the book;
/// otherwise the library itself is asked (`withBook`), where any refusal of the reader's is a no.
async fn visible(api: &Arc<Api>, reader: &Reader, ids: Vec<String>) -> Result<HashSet<String>, Stop> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let upstream = with_upstream(api, reader).await?;
    let view = upstream.view(&reader.connection);
    let (p, c, asked) = (reader.grant.id.clone(), reader.connection.clone(), ids.clone());
    let decided: Vec<Option<bool>> = api
        .db(move |store| {
            store.read(|db| {
                if !sync::ready(db, &p, &c)? {
                    return Ok(vec![None; asked.len()]);
                }
                let mut listed = Vec::new();
                for id in &asked {
                    if query::book(db, &c, id)?.is_some() {
                        listed.push(id.clone());
                    }
                }
                let seen: HashSet<String> = view.visible_books(db, &listed)?.into_iter().collect();
                Ok(asked
                    .iter()
                    .map(|id| listed.contains(id).then(|| seen.contains(id)))
                    .collect())
            })
        })
        .await?;
    let mut out = HashSet::new();
    for (id, known) in ids.into_iter().zip(decided) {
        let sees = match known {
            Some(sees) => sees,
            None => match with_book(api, reader, &id).await {
                Ok(()) => true,
                Err(Stop::Fail(Error::Failure(_))) => false,
                Err(other) => return Err(other),
            },
        };
        if sees {
            out.insert(id);
        }
    }
    Ok(out)
}

/// The catalogue's title of each book, in order (`catalog.book(id)?.title`).
async fn titles(api: &Arc<Api>, reader: &Reader, books: Vec<String>) -> Result<Vec<Option<String>>, Stop> {
    let c = reader.connection.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                books
                    .iter()
                    .map(|b| Ok(query::book(db, &c, b)?.map(|l| l.title)))
                    .collect()
            })
        })
        .await?)
}

/// The reader's newest notes first (`ReaderNoteStore.recent` from the start).
fn recent(db: &Connection, principal: &str, limit: i32) -> rusqlite::Result<Vec<notes::Note>> {
    db.prepare(
        "SELECT id, book_id, chapter, quote, body, created_at, updated_at FROM reader_note WHERE principal_id=?
         AND (updated_at < ? OR (updated_at = ? AND id > ?)) ORDER BY updated_at DESC, id LIMIT ?",
    )?
    .query_map(params![principal, i64::MAX, i64::MAX, "", limit], |r| {
        Ok(notes::Note {
            id: r.get(0)?,
            book_id: r.get(1)?,
            href: String::new(),
            start: 0,
            end: 0,
            quote: r.get(3)?,
            body: r.get(4)?,
            chapter: r.get(2)?,
            created_at: r.get(5)?,
            updated_at: r.get(6)?,
            placement: None,
            revision: 1,
        })
    })?
    .collect()
}

/// `list_notes` (`words`) and `list_highlights`: in one book in reading order, or newest first across the books the
/// reader may still see; none from a book kept private from AI.
async fn notes_of(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>, words: bool) -> Result<String, Fail> {
    let book = args.string("book_id", 200)?.filter(|b| !kotlin::is_blank(b));
    let limit = args.int("limit", 1, 100)?.unwrap_or(30);
    let reader = scheduled(api, &access.principal).await?;
    if let Some(book) = &book {
        with_book(api, &reader, book).await?;
    }
    let p = access.principal.clone();
    let rows = api
        .db(move |store| {
            store.read(|db| {
                let rows = match &book {
                    Some(book) => notes::for_book(db, &p, book)?,
                    None => recent(db, &p, (limit * 4).min(400))?,
                };
                let mut kept = Vec::new();
                for note in rows {
                    if (!words || !kotlin::is_blank(&note.body)) && !private_book(db, &p, &note.book_id)? {
                        kept.push(note);
                    }
                }
                Ok(kept)
            })
        })
        .await?;
    let seen = visible(api, &reader, distinct(rows.iter().map(|n| &n.book_id))).await?;
    let shown: Vec<notes::Note> = rows
        .into_iter()
        .filter(|n| seen.contains(&n.book_id))
        .take(usize::try_from(limit).unwrap_or(0))
        .collect();
    let named = titles(api, &reader, shown.iter().map(|n| n.book_id.clone()).collect()).await?;
    let listed: Vec<Value> = shown.iter().zip(named).map(|(n, t)| agent_note(n, t)).collect();
    let key = if words { "notes" } else { "highlights" };
    Ok(json!({ key: listed }).to_string())
}

fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

/// `get_note`: one of the reader's notes, in a book they may see and don't keep private from AI.
async fn note(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let id = args.required("note_id", 64)?;
    let reader = scheduled(api, &access.principal).await?;
    let p = access.principal.clone();
    let found = api
        .db(move |store| {
            store.read(|db| match notes::one(db, &p, &id)? {
                Some((note, _)) if !private_book(db, &p, &note.book_id)? => Ok(Some(note)),
                _ => Ok(None),
            })
        })
        .await?;
    let note = found.ok_or_else(|| failure("note_not_found"))?;
    if !visible(api, &reader, vec![note.book_id.clone()])
        .await?
        .contains(&note.book_id)
    {
        return Err(failure("note_not_found"));
    }
    let title = titles(api, &reader, vec![note.book_id.clone()]).await?.pop().flatten();
    Ok(agent_note(&note, title).to_string())
}

/// `get_study_cards`: the reader's study cards, soonest due first.
async fn cards(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let due = args.flag("due_only")?.unwrap_or(false);
    let limit = args.int("limit", 1, 100)?.unwrap_or(30);
    let reader = scheduled(api, &access.principal).await?;
    let now = now();
    let p = access.principal.clone();
    let rows = api
        .db(move |store| store.read(|db| study_cards(db, &p, due, limit, now)))
        .await?;
    let seen = visible(api, &reader, distinct(rows.iter().map(|c| &c.1))).await?;
    let shown: Vec<StudyCard> = rows
        .into_iter()
        .filter(|c| seen.contains(&c.1))
        .take(usize::try_from(limit).unwrap_or(0))
        .collect();
    let named = titles(api, &reader, shown.iter().map(|c| c.1.clone()).collect()).await?;
    let listed: Vec<Value> = shown
        .into_iter()
        .zip(named)
        .map(|((note, book, chapter, quote, body, streak, due_at), title)| {
            let mut out = Map::new();
            out.insert("noteId".into(), note.into());
            out.insert("bookId".into(), book.into());
            if let Some(title) = title {
                out.insert("bookTitle".into(), title.into());
            }
            if let Some(chapter) = chapter {
                out.insert("chapter".into(), chapter.into());
            }
            out.insert("quote".into(), quote.into());
            out.insert("note".into(), body.into());
            out.insert("streak".into(), streak.into());
            out.insert("dueAt".into(), due_at.into());
            out.insert("due".into(), (due_at <= now).into());
            Value::Object(out)
        })
        .collect();
    Ok(json!({ "cards": listed }).to_string())
}

/// A study card's row: note, book, chapter, quote, words, streak and when it is due.
type StudyCard = (String, String, Option<i32>, String, String, i32, i64);

fn study_cards(
    db: &Connection,
    principal: &str,
    due: bool,
    limit: i32,
    now: i64,
) -> wordperch_accounts::Result<Vec<StudyCard>> {
    let rows: Vec<StudyCard> = db
        .prepare(
            "SELECT n.id, n.book_id, n.chapter, n.quote, n.body, c.streak, c.due_at FROM ai_card_review c
             JOIN reader_note n ON n.id=c.note_id AND n.principal_id=c.principal_id
             WHERE c.principal_id=? AND (? = 0 OR c.due_at<=?) ORDER BY c.due_at, n.id LIMIT ?",
        )?
        .query_map(params![principal, i32::from(due), now, (limit * 4).min(400)], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut kept = Vec::new();
    for row in rows {
        if !private_book(db, principal, &row.1)? {
            kept.push(row);
        }
    }
    Ok(kept)
}

/// `get_passage`, the fence itself (`agentPassage`).
async fn passage(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let section = args
        .int("section", 0, 100_000)?
        .ok_or_else(|| Bad::Arguments("section is required.".into()))?;
    let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
    let length = args.int("length", 1, AGENT_PASSAGE_CHARS)?.unwrap_or(1000);
    let reader = scheduled(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    let ask = Ask {
        section,
        offset,
        length,
    };
    Ok(in_edition(api, &reader, move |db, principal, now| {
        quote(db, principal, &access, &book, &title, ask, now)
    })
    .await?)
}

#[derive(Clone, Copy)]
struct Ask {
    section: i32,
    offset: i32,
    length: i32,
}

fn quote(
    db: &Connection,
    principal: &str,
    access: &AgentAccess,
    book: &str,
    title: &str,
    ask: Ask,
    now: i64,
) -> wordperch_accounts::Result<String> {
    if private_book(db, principal, book)? {
        return Err(Error::Failure("book_private_from_ai"));
    }
    let edition = notes::edition_for(db, principal, book)?.ok_or(Error::Failure("passage_not_read"))?;
    let hrefs = position::section_hrefs(db, &edition)?;
    let href = usize::try_from(ask.section)
        .ok()
        .and_then(|i| hrefs.get(i))
        .ok_or(Error::Failure("invalid_passage"))?;
    let readable = evidence::confirmed_reach(db, principal, &edition)?.prefix(href);
    if ask.offset >= readable {
        return Err(Error::Failure("passage_not_read"));
    }
    let used = tokens::quoted(db, &access.token, book, now - 86_400)?;
    let allowed = ask.length.min(readable - ask.offset).min(AGENT_BOOK_CHARS - used);
    if allowed <= 0 {
        return Err(Error::Failure("passage_allowance_used"));
    }
    let text: Vec<u16> = evidence::evidence_text(db, &edition, href)?.encode_utf16().collect();
    let length = i32::try_from(text.len()).unwrap_or(i32::MAX);
    if ask.offset > length {
        return Err(Error::Internal("the passage starts past its section"));
    }
    let mut end = (ask.offset + allowed).min(length);
    if end < length && end > ask.offset && is_high_surrogate(text[unit(end - 1)]) {
        end -= 1;
    }
    let quoted = kotlin::from_units(&text[unit(ask.offset)..unit(end)]);
    let size = end - ask.offset;
    let summary = format!("Quoted {size} characters from {title}");
    tokens::log(db, access, "get_passage", Some(book), &summary, size, now)?;
    Ok(json!({
        "bookId": book,
        "title": title,
        "section": ask.section,
        "start": ask.offset,
        "end": end,
        "text": quoted,
        "more": end < readable,
        "allowanceLeft": AGENT_BOOK_CHARS - used - size,
    })
    .to_string())
}

/// A non-negative UTF-16 offset as an index.
fn unit(at: i32) -> usize {
    usize::try_from(at).unwrap_or(0)
}

const fn is_high_surrogate(u: u16) -> bool {
    matches!(u, 0xD800..=0xDBFF)
}

/// `findRead`: where `quote` sits in what the reader has read of `edition`, section by section.
fn find_read(
    db: &Connection,
    principal: &str,
    edition: &str,
    quote: &str,
) -> wordperch_accounts::Result<Option<(String, i32, i32)>> {
    let reach = evidence::confirmed_reach(db, principal, edition)?;
    let wanted: Vec<u16> = quote.encode_utf16().collect();
    for href in position::section_hrefs(db, edition)? {
        let readable = reach.prefix(&href);
        if readable <= 0 {
            continue;
        }
        let text: Vec<u16> = evidence::evidence_text(db, edition, &href)?.encode_utf16().collect();
        let read = &text[..unit(readable).min(text.len())];
        if let Some(at) = read.windows(wanted.len()).position(|w| w == wanted.as_slice()) {
            let at = i32::try_from(at).unwrap_or(i32::MAX);
            let end = at + i32::try_from(wanted.len()).unwrap_or(0);
            return Ok(Some((href, at, end)));
        }
    }
    Ok(None)
}

/// `create_note` (`agentAddNote`): a note with the agent's words on a passage the reader has read, logged.
async fn create_note(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let quote = args.required("quote", 1000)?;
    let body = args.required("note", 4000)?;
    if !access.allow_changes {
        return Err(failure("agent_changes_off"));
    }
    let text = kotlin::trim(&quote).to_owned();
    if !(4..=1000).contains(&kotlin::utf16_len(&text)) || kotlin::utf16_len(&body) > 4000 || kotlin::is_blank(&body) {
        return Err(failure("invalid_note"));
    }
    let reader = scheduled(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    let made = in_edition(api, &reader, move |db, principal, now| {
        if private_book(db, principal, &book)? {
            return Err(Error::Failure("book_private_from_ai"));
        }
        let edition = notes::edition_for(db, principal, &book)?.ok_or(Error::Failure("passage_not_read"))?;
        let (href, start, end) =
            find_read(db, principal, &edition, &text)?.ok_or(Error::Failure("passage_not_read"))?;
        let mut input = notes::Input {
            href,
            start,
            end,
            quote: text,
            body: kotlin::trim(&body).to_owned(),
            chapter: None,
            id: None,
        };
        notes::validate(&input)?;
        input.chapter = notes::chapter(db, &edition, &input.href)?;
        let note = notes::insert(db, principal, &book, &edition, &input, now)?;
        tokens::log(
            db,
            &access,
            "create_note",
            Some(&book),
            &format!("Added a note in {title}"),
            0,
            now,
        )?;
        Ok(note)
    })
    .await?;
    let mut out = Map::new();
    out.insert("id".into(), made.id.into());
    out.insert("bookId".into(), made.book_id.into());
    if let Some(chapter) = made.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("quote".into(), made.quote.into());
    out.insert("note".into(), made.body.into());
    Ok(Value::Object(out).to_string())
}

/// `add_bookmark` (`agentAddBookmark`): at a quote the reader has read, or at their saved place, logged.
async fn bookmark(api: &Arc<Api>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let quote = args.string("quote", 1000)?.filter(|q| !kotlin::is_blank(q));
    if !access.allow_changes {
        return Err(failure("agent_changes_off"));
    }
    let reader = scheduled(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    let mark = in_edition(api, &reader, move |db, principal, now| {
        let edition = notes::edition_for(db, principal, &book)?.ok_or(Error::Failure("reading_place_required"))?;
        let (href, offset) = match quote {
            None => {
                let place =
                    position::checkpoint(db, principal, &edition)?.ok_or(Error::Failure("reading_place_required"))?;
                (place.href, place.offset)
            }
            Some(quote) => {
                let text = kotlin::trim(&quote);
                if !(4..=1000).contains(&kotlin::utf16_len(text)) {
                    return Err(Error::Failure("invalid_bookmark"));
                }
                if private_book(db, principal, &book)? {
                    return Err(Error::Failure("book_private_from_ai"));
                }
                let (href, start, _) =
                    find_read(db, principal, &edition, text)?.ok_or(Error::Failure("passage_not_read"))?;
                (href, start)
            }
        };
        let source = evidence::evidence_text(db, &edition, &href)?;
        let input = bookmarks::Input {
            excerpt: excerpt(&source, offset, &title),
            href,
            offset,
        };
        bookmarks::validate(&input)?;
        let chapter = notes::chapter(db, &edition, &input.href)?;
        let mark = bookmarks::insert(db, principal, &book, &edition, &input, chapter, now)?;
        tokens::log(
            db,
            &access,
            "add_bookmark",
            Some(&book),
            &format!("Added a bookmark in {title}"),
            0,
            now,
        )?;
        Ok(mark)
    })
    .await?;
    let mut out = Map::new();
    out.insert("id".into(), mark.id.into());
    out.insert("bookId".into(), mark.book_id.into());
    if let Some(chapter) = mark.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("excerpt".into(), mark.excerpt.into());
    Ok(Value::Object(out).to_string())
}

/// A bookmark's excerpt: from `offset`, leading space dropped, 120 units, trailing space and half a pair dropped;
/// the book's title when that leaves nothing.
fn excerpt(source: &str, offset: i32, title: &str) -> String {
    let units: Vec<u16> = source.encode_utf16().collect();
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(kotlin::is_whitespace);
    let from = unit(offset).min(units.len());
    let rest = &units[from..];
    let rest = &rest[rest.iter().take_while(|u| space(u)).count()..];
    let mut cut = &rest[..rest.len().min(120)];
    while cut.last().is_some_and(space) {
        cut = &cut[..cut.len() - 1];
    }
    if cut.last().is_some_and(|u| is_high_surrogate(*u)) {
        cut = &cut[..cut.len() - 1];
    }
    if cut.is_empty() {
        title.to_owned()
    } else {
        kotlin::from_units(cut)
    }
}

/// One tool call of a chat turn (`turnCall`). Nothing mints a turn's token yet, so no call reaches here in use; the
/// card is checked as Kotlin checks it, and the tools that read the book's text come with chat turns.
pub(super) fn turn(grant: &TurnGrant, call: &Call) -> String {
    let event = |id: &str, state: &'static str, summary: Option<String>| ToolEvent {
        call_id: id.to_owned(),
        tool: call.tool.name.to_owned(),
        args: call.arguments.clone(),
        state,
        summary,
        count: None,
        chars: 0,
        card: None,
    };
    let Some(id) = grant.begin() else {
        let text = explain("turn_budget_used");
        grant.emit(event("over-budget", "failed", Some(sentence(&text))));
        return rpc::refused("turn_budget_used");
    };
    grant.emit(event(&id, "running", None));
    let failed = |reason: &'static str| {
        let text = explain(reason);
        grant.emit(event(
            &id,
            "failed",
            Some(kotlin::take(&sentence(&text), 120).into_owned()),
        ));
        rpc::refused(reason)
    };
    let args = match Arguments::new(&call.arguments, &call.tool) {
        Ok(args) => args,
        Err(bad) => return wrong(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    };
    match args.string("book_id", 200) {
        Ok(Some(book)) if !kotlin::is_blank(&book) && book != grant.book => return failed("book_not_in_turn"),
        Ok(_) => {}
        Err(bad) => return wrong(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    }
    if call.tool.name != "render_card" {
        grant.emit(event(
            &id,
            "failed",
            Some("The library isn't reachable right now".into()),
        ));
        return rpc::library_unavailable();
    }
    let kind = match args.required("kind", 20) {
        Ok(kind) => kind,
        Err(bad) => return wrong(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    };
    let Some(data) = card_data(&kind, args.raw("data")) else {
        return failed("invalid_card");
    };
    let answer = json!({ "shown": true, "kind": kind }).to_string();
    let sent = i32::try_from(kotlin::utf16_len(&answer)).unwrap_or(i32::MAX);
    if sent > grant.chars_left() {
        return failed("turn_budget_used");
    }
    grant.spend(sent);
    let card = Json::Object(vec![("kind".into(), Json::String(kind.clone())), ("data".into(), data)]);
    grant.emit(ToolEvent {
        summary: Some(format!("A {kind} card")),
        chars: sent,
        card: Some(card),
        ..event(&id, "done", None)
    });
    rpc::result(&answer)
}

/// `BookTools.card`'s checks: a known kind, and an object of at most 16 KiB as written.
fn card_data(kind: &str, data: Option<&Json>) -> Option<Json> {
    let data = data.filter(|d| matches!(d, Json::Object(_)))?;
    let fits = data
        .to_json()
        .is_ok_and(|written| kotlin::utf16_len(&written) <= MAX_CARD);
    (CARDS.contains(&kind) && fits).then(|| data.clone())
}

fn wrong(grant: &TurnGrant, event: ToolEvent, bad: Bad) -> String {
    grant.emit(event);
    match bad {
        Bad::Arguments(text) => rpc::tool_error(&text, None),
    }
}

/// `substringBefore('.')`.
fn sentence(text: &str) -> String {
    text.split('.').next().unwrap_or_default().to_owned()
}
