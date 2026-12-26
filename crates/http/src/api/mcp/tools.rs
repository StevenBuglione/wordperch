use wordperch_library_api::notebook::Notebook as _;
mod acts;
mod marks;
mod notebook;
mod quote;
mod shelves;
mod study;
mod turn;
mod watched;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use wordperch_core::utf16;
use wordperch_library_api::catalog::states::States as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use wordperch_library_api::shelves::JavaDouble;
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::{Arguments, Bad, Call};
use wordperch_mcp_api::tokens::AgentAccess;
use wordperch_mcp_api::tools::AGENT_PASSAGE_CHARS;
use wordperch_store::{Error, now, uuid};

use super::super::Api;
use super::super::account::Stop;
use super::super::book::{in_edition, with_book_titled};
use super::super::browse::{self, ShelfBook};
use super::super::catalog::{Reader, for_agent};
use super::super::detail::{SectionInfo, book_detail};
use super::super::prepare::contents::{self, Place};
use crate::Services;
use crate::api::access::private_to_ai;
use marks::{bookmark, create_note};
use notebook::{distinct, note, notes_of, titles};
pub(in crate::api) use notebook::{seen_in, visible};
use quote::{Quoted, find_read, is_high_surrogate, quote, unit};
use shelves::Change;
pub(super) use watched::{agent, turn};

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

fn told<S: Services>(answer: Result<String, Fail>) -> Result<String, Stop> {
    match answer {
        Ok(result) => Ok(result),
        Err(Fail::Bad(Bad::Arguments(text))) => Ok(S::McpRpc::tool_error(&text, None)),
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => Ok(S::McpRpc::refused(code)),
        Err(Fail::Stop(Stop::Library(_))) => Ok(S::McpRpc::library_unavailable()),
        Err(Fail::Stop(stop)) => Err(stop),
    }
}

const NO_SUCH_BOOK: &str = "book_not_found";

fn open_to_ai<S: Services>(db: &Connection, principal: &str, book: &str) -> wordperch_store::Result<()> {
    if private_to_ai::<S>(db, principal, &[book])?.contains(&true) {
        return Err(Error::Failure(NO_SUCH_BOOK));
    }
    Ok(())
}

fn book_ai_knows<S: Services>(db: &Connection, principal: &str, book: String) -> wordperch_store::Result<String> {
    if private_to_ai::<S>(db, principal, &[&book])?.contains(&true) {
        return uuid();
    }
    Ok(book)
}

async fn arguments_ai_may_ask<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    call: &Call,
) -> Result<Vec<(String, Json)>, Fail> {
    let mut arguments = call.arguments.clone();
    let asked = Arguments::new(&call.arguments, &call.tool)?.string("book_id", 200)?;
    if let Some(book) = asked {
        let principal = access.principal.clone();
        let known = api
            .db(move |store| store.read(|db| book_ai_knows::<S>(db, &principal, book)))
            .await?;
        arguments.retain(|(name, _)| name != "book_id");
        arguments.push(("book_id".into(), Json::String(known)));
    }
    Ok(arguments)
}

async fn run<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, call: &Call) -> Result<String, Fail> {
    let arguments = arguments_ai_may_ask(api, access, call).await?;
    let args = Arguments::new(&arguments, &call.tool)?;
    let structured = match call.tool.name {
        "search_library" => books_json(&search(api, &access.principal, &args).await?),
        "list_notes" => notes_of(api, access, &args, true).await?,
        "list_highlights" => notes_of(api, access, &args, false).await?,
        "get_note" => note(api, access, &args).await?,
        "get_passage" => passage(api, access, &args).await?,
        "get_study_cards" => cards(api, access, &args).await?,
        "create_note" => create_note(api, access, &args).await?,
        "add_bookmark" => bookmark(api, access, &args).await?,
        "recap" => Box::pin(study::recap(api, access, &args)).await?,
        "list_shelves" => shelves::list(api, access).await?,
        "get_shelf" => Box::pin(shelves::books(api, access, &args)).await?,
        "create_collection" => shelves::create(api, access, &args).await?,
        "add_to_collection" => shelves::change(api, access, &args, Change::Add).await?,
        "remove_from_collection" => shelves::change(api, access, &args, Change::Remove).await?,
        "start_study_session" => Box::pin(study::start(api, access, &args)).await?,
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
    let reader = for_agent(api, &access.principal).await?;
    let detail = book_detail(api, &reader, &id, false).await?;
    let (p, b, edition) = (access.principal.clone(), id.clone(), detail.book.edition_id.clone());
    let (reach, hrefs, state) = api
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
                let state = S::LibraryCatalogStates::reading_state(db, &p, &b, None)?;
                open_to_ai::<S>(db, &p, &b)?;
                Ok((reach, hrefs, state))
            })
        })
        .await?;
    let read = |s: &SectionInfo| reach.as_ref().map_or(0, |r| r.prefix(&s.href));
    let reached = |s: &SectionInfo| {
        Some(Place {
            edition: detail.book.edition_id.clone()?,
            href: s.href.clone(),
            offset: usize::try_from(read(s) - 1).unwrap_or(0),
        })
    };
    let named = contents::named(api, detail.sections.iter().map(reached).collect()).await;
    let sections = detail
        .sections
        .iter()
        .zip(named)
        .map(|(s, named)| AgentSection {
            section: hrefs
                .iter()
                .position(|h| *h == s.href)
                .map_or(s.index, |i| i32::try_from(i).unwrap_or(i32::MAX)),
            chapter: if named.printed() { named.number } else { s.chapter },
            characters: s.length,
            read: read(s),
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
        sections,
        title: book.title,
    })
}

fn books_json(books: &[String]) -> String {
    format!(r#"{{"books":[{}]}}"#, books.join(","))
}

async fn search<S: Services>(api: &Arc<Api<S>>, principal: &str, args: &Arguments<'_>) -> Result<Vec<String>, Fail> {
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
    let reader = for_agent(api, principal).await?;
    let books = if query.is_empty() {
        Box::pin(shelf(api, &reader, status.as_deref().unwrap_or("all"))).await?
    } else {
        let mut found = browse::app_search(api, &reader, query).await?;
        found.retain(|b| status.as_deref().is_none_or(|s| b.status == s));
        without_private(api, principal, found).await?
    };
    Ok(books.iter().take(LISTED).map(ShelfBook::agent).collect())
}

const LISTED: usize = 30;

async fn shelf<S: Services>(api: &Arc<Api<S>>, reader: &Reader, status: &str) -> Result<Vec<ShelfBook>, Stop> {
    let (page, mut next) = browse::app_shelf(api, reader, status, None).await?;
    let wanted = page.len().min(LISTED);
    let mut books = without_private(api, &reader.grant.id, page).await?;
    while books.len() < wanted
        && let Some(cursor) = next
    {
        let (page, after) = browse::app_shelf(api, reader, status, Some(&cursor)).await?;
        books.extend(without_private(api, &reader.grant.id, page).await?);
        next = after;
    }
    books.truncate(wanted);
    Ok(books)
}

async fn without_private<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    books: Vec<ShelfBook>,
) -> Result<Vec<ShelfBook>, Stop> {
    let principal = principal.to_owned();
    let kept = api.db(move |store| {
        store.read(|db| {
            let ids: Vec<&str> = books.iter().map(|book| book.id.as_str()).collect();
            let private = private_to_ai::<S>(db, &principal, &ids)?;
            let open = books.into_iter().zip(private).filter(|(_, private)| !private);
            Ok::<_, Error>(open.map(|(book, _)| book).collect())
        })
    });
    Ok(kept.await?)
}

async fn cards<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let due = args.flag("due_only")?.unwrap_or(false);
    let limit = args.int("limit", 1, 100)?.unwrap_or(30);
    let reader = for_agent(api, &access.principal).await?;
    let now = now();
    let p = access.principal.clone();
    let rows = api
        .db(move |store| store.read(|db| S::LibraryNotebook::cards(db, &p, due, limit, now)))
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

async fn passage<S: Services>(api: &Arc<Api<S>>, access: &AgentAccess, args: &Arguments<'_>) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let section = args
        .int("section", 0, 100_000)?
        .ok_or_else(|| Bad::Arguments("section is required.".into()))?;
    let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
    let length = args.int("length", 1, AGENT_PASSAGE_CHARS)?.unwrap_or(1000);
    let reader = for_agent(api, &access.principal).await?;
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
