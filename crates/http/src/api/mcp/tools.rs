use wordperch_library_api::notebook::Notebook as _;
mod marks;
mod notebook;
mod quote;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use wordperch_core::utf16;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::events::Events as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_mcp_api::tools::Tools as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use wordperch_library_api::shelves::JavaDouble;
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::{Arguments, Bad, Call};
use wordperch_mcp_api::tokens::AgentAccess;
use wordperch_mcp_api::tools::{AGENT_PASSAGE_CHARS, CARDS, MAX_CARD};
use wordperch_mcp_api::turn::{ToolEvent, TurnGrant};
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::book::{in_edition, with_book_titled};
use super::super::browse;
use super::super::catalog::scheduled;
use super::super::detail::book_detail;
use crate::Services;
use marks::{bookmark, create_note};
use notebook::{distinct, note, notes_of, titles, visible};
use quote::{Quoted, find_read, is_high_surrogate, quote, unit};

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

pub(super) async fn agent<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, call: &Call) -> Result<String, Stop> {
    match run(api, access, call).await {
        Ok(result) => Ok(result),
        Err(Fail::Bad(Bad::Arguments(text))) => Ok(S::McpRpc::tool_error(&text, None)),
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => Ok(S::McpRpc::refused(code)),
        Err(Fail::Stop(Stop::Library(_))) => Ok(S::McpRpc::library_unavailable()),
        Err(Fail::Stop(stop)) => Err(stop),
    }
}

async fn run<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, call: &Call) -> Result<String, Fail> {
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
        _ => return Err(Fail::Stop(super::super::account::misrouted())),
    };
    Ok(S::McpRpc::result(&structured))
}

fn to_json<T: Serialize>(value: &T) -> Result<String, Fail> {
    serde_json::to_string(value).map_err(|_| Fail::Stop(Stop::Fail(Error::Internal("an answer that won't serialize"))))
}

#[derive(Serialize)]
struct AgentSection {
    section: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<i32>,
    characters: i32,
    read: i32,
}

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

async fn agent_book<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<AgentBook, Fail> {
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
                    .map(|e| S::ReadingEvidence::confirmed_reach(db, &p, e))
                    .transpose()?;
                let hrefs = match edition.as_deref() {
                    Some(e) => S::ReadingPosition::section_hrefs(db, e)?,
                    None => Vec::new(),
                };
                let state = S::LibraryCatalogStates::reading_states(db, &p, &c)?.remove(&b);
                Ok((reach, hrefs, state, S::LibraryEvents::private_book(db, &p, &b)?))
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

async fn search<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let query = args
        .string("query", 100)?
        .map_or_else(String::new, |q| utf16::trim(&q).to_owned());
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

async fn cards<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let due = args.flag("due_only")?.unwrap_or(false);
    let limit = args.int("limit", 1, 100)?.unwrap_or(30);
    let reader = scheduled(api, &access.principal).await?;
    let now = now();
    let p = access.principal.clone();
    let rows = api
        .db(move |store| store.read(|db| study_cards::<S>(db, &p, due, limit, now)))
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

type StudyCard = wordperch_library_api::notebook::Card;

fn study_cards<S: Services>(
    db: &Connection,
    principal: &str,
    due: bool,
    limit: i32,
    now: i64,
) -> wordperch_store::Result<Vec<StudyCard>> {
    let rows: Vec<StudyCard> = S::LibraryNotebook::cards(db, principal, due, limit, now)?;
    let mut kept = Vec::new();
    for row in rows {
        if !S::LibraryEvents::private_book(db, principal, &row.1)? {
            kept.push(row);
        }
    }
    Ok(kept)
}

async fn passage<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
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
        let quoted = Quoted {
            book: &book,
            title: &title,
        };
        quote::<S>(db, principal, &access, quoted, ask, now)
    })
    .await?)
}

#[derive(Clone, Copy)]
struct Ask {
    section: i32,
    offset: i32,
    length: i32,
}

pub(super) fn turn<S: Services>(grant: &TurnGrant, call: &Call) -> String {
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
        let text = S::McpTools::explain("turn_budget_used");
        grant.emit(event("over-budget", "failed", Some(sentence(&text))));
        return S::McpRpc::refused("turn_budget_used");
    };
    grant.emit(event(&id, "running", None));
    let failed = |reason: &'static str| {
        let text = S::McpTools::explain(reason);
        grant.emit(event(
            &id,
            "failed",
            Some(utf16::take(&sentence(&text), 120).into_owned()),
        ));
        S::McpRpc::refused(reason)
    };
    let args = match Arguments::new(&call.arguments, &call.tool) {
        Ok(args) => args,
        Err(bad) => return wrong::<S>(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    };
    match args.string("book_id", 200) {
        Ok(Some(book)) if !utf16::is_blank(&book) && book != grant.book => return failed("book_not_in_turn"),
        Ok(_) => {}
        Err(bad) => return wrong::<S>(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    }
    if call.tool.name != "render_card" {
        grant.emit(event(
            &id,
            "failed",
            Some("The library isn't reachable right now".into()),
        ));
        return S::McpRpc::library_unavailable();
    }
    let kind = match args.required("kind", 20) {
        Ok(kind) => kind,
        Err(bad) => return wrong::<S>(grant, event(&id, "failed", Some("Wrong arguments".into())), bad),
    };
    let Some(data) = card_data(&kind, args.raw("data")) else {
        return failed("invalid_card");
    };
    let answer = json!({ "shown": true, "kind": kind }).to_string();
    let sent = i32::try_from(utf16::utf16_len(&answer)).unwrap_or(i32::MAX);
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
    S::McpRpc::result(&answer)
}

fn card_data(kind: &str, data: Option<&Json>) -> Option<Json> {
    let data = data.filter(|d| matches!(d, Json::Object(_)))?;
    let fits = data
        .to_json()
        .is_ok_and(|written| utf16::utf16_len(&written) <= MAX_CARD);
    (CARDS.contains(&kind) && fits).then(|| data.clone())
}

fn wrong<S: Services>(grant: &TurnGrant, event: ToolEvent, bad: Bad) -> String {
    grant.emit(event);
    match bad {
        Bad::Arguments(text) => S::McpRpc::tool_error(&text, None),
    }
}

fn sentence(text: &str) -> String {
    text.split('.').next().unwrap_or_default().to_owned()
}
