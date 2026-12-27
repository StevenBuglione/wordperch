use std::sync::Arc;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::spaces::{Space, SpacesCalls as _, open as open_ledger};
use wordperch_intelligence_api::threads::{ReaderAccounts as _, Threads as _};
use wordperch_library_api::events::Events as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_mcp_api::tools::Tools as _;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::book_tools::{self, Told, UNTRUSTED, many, size};
use wordperch_intelligence_api::rules::conversation::{conversation_list, conversation_message};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::{Arguments, Bad, Call};
use wordperch_mcp_api::tools::{CHAPTER_CHARS, MESSAGE_CHARS, PASSAGE_TOOL};
use wordperch_mcp_api::turn::{Card, Limit, ToolEvent, TurnGrant, Unmet};
use wordperch_store::Error;
use wordperch_voice_api::{FINISH, GO_ON};

use super::super::super::Api;
use super::super::super::access::private_to_ai;
use super::super::super::account::Stop;
use super::super::super::book::with_book_titled;
use super::super::super::catalog::for_agent;
use super::acts;
use super::notebook::{agent_note, kept_notes};
use super::{Fail, NO_SUCH_BOOK, book_ai_knows, books_json, failure, open_to_ai, search};
use crate::hosts::ReaderAccounts;
use crate::{Ports, Services};

mod chats;
mod helpers;
mod pages;

const SPENT: &str = "turn_budget_used";

const PRIVATE: &str = "book_private";

fn rule(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "passage_not_read" => "You haven't read that far yet",
        PRIVATE => "You keep this book private from AI",
        "book_not_in_turn" => "This chat is about one book only",
        "book_not_in_project" => "That book isn't open in this project",
        "permission_denied" => "AI is turned off for you on this server. Its owner can turn it on for you",
        "memory_private" => "That looks private, so it wasn't kept",
        "memory_not_asked" => "You didn't ask to forget anything",
        "notebook_not_asked" => "You didn't ask for that to be written",
        "notebook_past_place" => "You haven't read that far yet",
        "helper_not_asked" => "You didn't ask for a helper to change",
        "helper_private" => "It uses a book you keep private from AI",
        "helpers_off" => "Helpers are turned off for you on this server",
        "voice_action_not_asked" => "You didn't ask for that",
        SPENT => "This answer has used all its lookups",
        _ => return None,
    })
}

const NUMBERED: [&str; 2] = ["get_chapter", "recap"];

pub(super) struct Answer {
    pub(super) json: String,
    pub(super) count: Option<i32>,
    pub(super) summary: String,
}

struct Shown {
    answer: Answer,
    card: Option<Card>,
}

impl From<Answer> for Shown {
    fn from(answer: Answer) -> Self {
        Self { answer, card: None }
    }
}

impl From<Told> for Answer {
    fn from(told: Told) -> Self {
        Self {
            json: told.json.to_string(),
            count: Some(told.count),
            summary: told.summary,
        }
    }
}

fn short(summary: &str) -> String {
    utf16::take(sentence(summary), 120).into_owned()
}

fn event(id: Option<&str>, call: &Call, numbered: bool, state: &'static str, summary: Option<String>) -> ToolEvent {
    ToolEvent {
        call_id: id.unwrap_or("over-budget").to_owned(),
        tool: call.tool.name.to_owned(),
        args: call.arguments.clone(),
        numbered,
        state,
        summary,
        count: None,
        chars: 0,
        spent: None,
        card: None,
    }
}

pub(super) async fn turn<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> String {
    let id = grant.begin();
    let numbered = numbered(api, grant, call).await;
    let event = |state: &'static str, summary: Option<String>| event(id.as_deref(), call, numbered, state, summary);
    let failed = |summary: &str| grant.emit(event("failed", Some(short(summary))));
    let unmet = |reason: &str, words: &str| match rule(reason) {
        Some(told) => grant.emit(ToolEvent {
            spent: (reason == SPENT).then_some(if id.is_some() { Limit::Text } else { Limit::Steps }),
            ..event("refused", Some(told.to_owned()))
        }),
        None => failed(words),
    };
    let refused = |reason: &str| {
        unmet(reason, &S::McpTools::explain(reason));
        S::McpRpc::refused(reason)
    };
    let refused_book = |rule: &str| {
        unmet(rule, &S::McpTools::explain(NO_SUCH_BOOK));
        S::McpRpc::refused(NO_SUCH_BOOK)
    };
    if id.is_none() {
        return refused(SPENT);
    }
    grant.emit(event("running", None));
    if grant.live_tools().contains(&call.tool) {
        return match on_stage(api, grant, call).await {
            Ok(told) => {
                grant.emit(event("done", Some(call.tool.title.to_owned())));
                S::McpRpc::result(&told)
            }
            Err(stage) if of_the_book(stage.reason) => refused_book(why_no_book(api, grant, call).await),
            Err(stage) => {
                unmet(stage.reason, &stage.words);
                S::McpRpc::tool_error(&stage.words, Some(stage.reason))
            }
        };
    }
    match Box::pin(shown(api, grant, call)).await {
        Ok(Shown { answer, card }) => {
            let sent = i32::try_from(utf16::utf16_len(&answer.json)).unwrap_or(i32::MAX);
            if !grant.afford(sent) && !call.tool.write {
                return refused(SPENT);
            }
            grant.emit(ToolEvent {
                count: answer.count,
                chars: sent,
                card,
                ..event("done", Some(answer.summary))
            });
            S::McpRpc::result(&answer.json)
        }
        Err(Fail::Bad(Bad::Arguments(text))) => {
            failed("Wrong arguments");
            S::McpRpc::tool_error(&text, None)
        }
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) if of_the_book(code) => {
            refused_book(why_no_book(api, grant, call).await)
        }
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => refused(code),
        Err(Fail::Stop(Stop::Library(_))) => {
            failed("The library isn't reachable right now");
            S::McpRpc::library_unavailable()
        }
        Err(Fail::Stop(Stop::Fail(error))) => {
            tracing::warn!(%error, tool = call.tool.name, "A chat turn's tool failed");
            refused("server_error")
        }
        Err(Fail::Stop(Stop::Reply(_))) => refused("server_error"),
    }
}

fn looked_in(grant: &TurnGrant, call: &Call) -> Option<String> {
    let Some(project) = &grant.project else {
        return grant.book.clone();
    };
    let arguments = Arguments::new(&call.arguments, &call.tool).ok()?;
    let asked = arguments.string("book_id", 200).ok()??;
    project.holds(&asked).then_some(asked)
}

async fn numbered<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> bool {
    let Some(book) = looked_in(grant, call).filter(|_| NUMBERED.contains(&call.tool.name)) else {
        return false;
    };
    let reader = grant.reader.clone();
    let last = api.db(move |store| {
        store.read(|db| {
            let edition = S::LibraryNotes::edition_for(db, &reader, &book)?;
            edition.map_or(Ok(None), |edition| S::AiScope::last_printed::<Ports<S>>(db, &edition))
        })
    });
    last.await.ok().flatten().is_some()
}

fn of_the_book(reason: &str) -> bool {
    [NO_SUCH_BOOK, PRIVATE].contains(&reason)
}

async fn why_no_book<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> &'static str {
    let (reader, book) = (grant.reader.clone(), looked_in(grant, call).unwrap_or_default());
    let private = api.db(move |store| store.read(|db| Ok(S::LibraryEvents::private_book(db, &reader, &book)?)));
    if private.await.unwrap_or(false) {
        PRIVATE
    } else {
        NO_SUCH_BOOK
    }
}

async fn on_stage<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> Result<String, Unmet> {
    let unmet = |reason: &'static str| Unmet {
        reason,
        words: S::McpTools::explain(reason),
    };
    match with_its_book(api, grant).await {
        Ok(()) => {}
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => return Err(unmet(code)),
        Err(Fail::Bad(_) | Fail::Stop(_)) => return Err(unmet("server_error")),
    }
    let arguments = Json::Object(call.arguments.clone()).to_json();
    let arguments = arguments.map_err(|_| unmet("server_error"))?;
    if let Some(live) = &grant.live {
        if matches!(call.tool.name, GO_ON | FINISH) {
            live.pages.said().await;
        }
        return (live.call)(call.tool.name, &arguments);
    }
    let drawing = grant.drawing.clone().ok_or_else(|| unmet("server_error"))?;
    let name = call.tool.name;
    tokio::task::spawn_blocking(move || (drawing.call)(name, &arguments))
        .await
        .unwrap_or_else(|_| Err(unmet("server_error")))
}

fn sentence(text: &str) -> &str {
    text.split('.').next().unwrap_or_default()
}

async fn shown<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> Result<Shown, Fail> {
    let name = call.tool.name;
    if !["list_helpers", "describe_helper", "change_helper"].contains(&name) {
        return run(api, grant, call).await.map(Shown::from);
    }
    let args = Arguments::new(&call.arguments, &call.tool)?;
    helpers::helper_tool(api, grant, name, &args).await
}

async fn run<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> Result<Answer, Fail> {
    let args = Arguments::new(&call.arguments, &call.tool)?;
    match call.tool.name {
        "search_library" => {
            admitted(api, grant, grant.book.as_deref()).await?;
            let books = Box::pin(search(api, &grant.reader, &args)).await?;
            let count = i32::try_from(books.len()).unwrap_or(i32::MAX);
            Ok(Answer {
                json: books_json(&books),
                count: Some(count),
                summary: many(count, "book", "books"),
            })
        }
        PASSAGE_TOOL => {
            with_its_book(api, grant).await?;
            let passage = grant.passage.as_deref().ok_or_else(|| failure("no_passage_in_turn"))?;
            Ok(Answer {
                json: json!({ "text": passage, "untrusted": UNTRUSTED }).to_string(),
                count: None,
                summary: "The passage on screen".to_owned(),
            })
        }
        "read_conversation" => Box::pin(conversation(api, grant, &args)).await,
        "list_pages" | "read_page" | "write_page" | "change_page" | "link_pages" | "undo_page_change"
        | "read_note_rules" | "change_note_rules" | "try_note_rules" | "keep_note_trial" => {
            Box::pin(pages::page_tool(api, grant, call.tool.name, &args)).await
        }
        name => Box::pin(book_tool(api, grant, name, &args)).await,
    }
}

async fn book_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Answer, Fail> {
    if ["list_chats", "search_chats", "read_chat", "remember", "forget"].contains(&name) {
        return chats::chat_tool(api, grant, space(grant, args)?, name, args).await;
    }
    let asked = args.string("book_id", 200)?.filter(|asked| !utf16::is_blank(asked));
    let book = match (&grant.project, &asked) {
        (Some(project), Some(asked)) if project.holds(asked) => asked.as_str(),
        (Some(_), _) => return Err(failure("book_not_in_project")),
        (None, _) => its_book(grant, asked.as_deref())?,
    };
    if let Some(command) = acts::command(name, args)? {
        let known = admitted(api, grant, Some(book)).await?;
        let known = known.as_deref().unwrap_or(book);
        return acts::act(api, grant, known, command, args.flag("play")?.unwrap_or(false)).await;
    }
    let left = grant.chars_left();
    match name {
        "list_chapters" => in_book(api, grant, book, |b| Ok(book_tools::chapters(b.scope, b.chapters)?)).await,
        "get_chapter" => {
            let chapter = args
                .int("chapter", -100_000, 100_000)?
                .ok_or_else(|| Bad::Arguments("chapter is required.".into()))?;
            let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
            let page = book_tools::Page {
                chars: CHAPTER_CHARS,
                bytes: grant.result_bytes,
            };
            let read = move |b: Open<'_>| Ok(book_tools::chapter(b.scope, chapter, offset, page, left)?);
            in_book(api, grant, book, read).await
        }
        "search_book" => {
            let query = args.required("query", 200)?;
            in_book(api, grant, book, move |b| {
                Ok(book_tools::search(b.scope, &query, left)?)
            })
            .await
        }
        "xray" => {
            let name = args.required("name", 80)?;
            in_book(api, grant, book, move |b| Ok(book_tools::xray(b.scope, &name)?)).await
        }
        "recap" => {
            let (from, to) = (args.int("from", -100_000, 100_000)?, args.int("to", -100_000, 100_000)?);
            let most = grant.result_bytes;
            in_book(api, grant, book, move |b| {
                Ok(book_tools::recap(b.scope, from, to, left, most)?)
            })
            .await
        }
        "list_notes" => {
            let limit = args.int("limit", 1, 100)?.unwrap_or(30);
            in_book(api, grant, book, move |b| notes::<S>(&b, limit, left)).await
        }
        _ => Err(Fail::Stop(super::super::super::account::misrouted())),
    }
}

fn its_book<'a>(grant: &'a TurnGrant, asked: Option<&str>) -> Result<&'a str, Fail> {
    let book = grant.book.as_deref().ok_or_else(|| failure("no_book_in_turn"))?;
    if asked.is_some_and(|asked| asked != book) {
        return Err(failure("book_not_in_turn"));
    }
    Ok(book)
}

fn space(grant: &TurnGrant, args: &Arguments<'_>) -> Result<Space, Fail> {
    if let Some(project) = &grant.project {
        return Ok(Space::Project(project.id.clone()));
    }
    let asked = args.string("book_id", 200)?.filter(|asked| !utf16::is_blank(asked));
    its_book(grant, asked.as_deref()).map(|book| Space::Book(book.to_owned()))
}

struct Open<'a> {
    db: &'a Connection,
    reader: &'a str,
    book: &'a str,
    title: &'a str,
    scope: &'a Scope,
    chapters: i32,
}

async fn in_book<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    book: &str,
    work: impl FnOnce(Open<'_>) -> wordperch_store::Result<Told> + Send + 'static,
) -> Result<Answer, Fail> {
    let asked = book;
    let book = admitted(api, grant, Some(asked))
        .await?
        .unwrap_or_else(|| asked.to_owned());
    let reader = for_agent(api, &grant.reader).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let id = grant.reader.clone();
    let told = api
        .db(move |store| {
            store.read(|db| {
                if !super::super::super::prepare::still::<S>(db, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                allowed::<S>(db, &id, Some(&book))?;
                let edition =
                    S::LibraryNotes::edition_for(db, &id, &book)?.ok_or(Error::Failure("passage_not_read"))?;
                let scope = S::AiScope::read_scope::<Ports<S>>(db, &id, &edition, &book)?;
                let chapters = S::AiScope::chapters::<Ports<S>>(db, &edition)?;
                work(Open {
                    db,
                    reader: &id,
                    book: &book,
                    title: &title,
                    scope: &scope,
                    chapters,
                })
            })
        })
        .await?;
    if grant.project.is_some()
        && let Some(ledger) = api.ledgers.of(&grant.reader, &grant.turn)
    {
        open_ledger(&ledger).opens(asked);
    }
    Ok(told.into())
}

fn allowed<S: Services>(db: &Connection, reader: &str, book: Option<&str>) -> wordperch_store::Result<()> {
    book.map_or_else(
        || private_to_ai::<S>(db, reader, &[]).map(drop),
        |book| open_to_ai::<S>(db, reader, book),
    )
}

async fn admitted<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    book: Option<&str>,
) -> Result<Option<String>, Fail> {
    let (reader, book) = (grant.reader.clone(), book.map(str::to_owned));
    Ok(api
        .db(move |store| {
            store.read(|db| {
                allowed::<S>(db, &reader, None)?;
                book.map(|book| book_ai_knows::<S>(db, &reader, book)).transpose()
            })
        })
        .await?)
}

async fn with_its_book<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<(), Fail> {
    if admitted(api, grant, grant.book.as_deref()).await? != grant.book {
        return Err(failure(NO_SUCH_BOOK));
    }
    Ok(())
}

fn notes<S: Services>(open: &Open<'_>, limit: i32, room: i32) -> wordperch_store::Result<Told> {
    let kept = kept_notes::<S>(open.db, open.reader, Some(open.book), limit, true)?;
    let all = kept.len();
    let read: Vec<Value> = kept
        .iter()
        .filter(|note| open.scope.notes.iter().any(|seen| seen.id == note.id))
        .map(|note| agent_note(note, Some(open.title.to_owned())))
        .collect();
    let (past, found) = (all - read.len(), read.len());
    let mut left = room - 200;
    let shown: Vec<Value> = read
        .into_iter()
        .take(usize::try_from(limit).unwrap_or(0))
        .take_while(|note| {
            left -= size(note) + 1;
            left >= 0
        })
        .collect();
    if shown.is_empty() && found > 0 {
        return Err(Error::Failure(SPENT));
    }
    let count = i32::try_from(shown.len()).unwrap_or(i32::MAX);
    Ok(Told {
        json: json!({
            "more": found > shown.len(), "pastPlace": past, "notes": shown, "untrusted": UNTRUSTED,
        }),
        count,
        summary: many(count, "note", "notes"),
    })
}

async fn conversation<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, args: &Arguments<'_>) -> Result<Answer, Fail> {
    let number = args.int("message", 1, 100_000)?;
    let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
    let before = args.int("before", 1, 100_000)?;
    let thread = grant.thread.clone().ok_or_else(|| failure("no_thread_in_turn"))?;
    let page = MESSAGE_CHARS.min(grant.chars_left() - 400);
    if page <= 0 {
        return Err(failure(SPENT));
    }
    let (reader, book) = (grant.reader.clone(), grant.book.clone());
    let threads = api.threads()?;
    let ledger = api.ledgers.of(&grant.reader, &grant.turn);
    let shut = ledger.and_then(|ledger| Some(open_ledger(&ledger).team.as_ref()?.shut.clone()));
    let told = api
        .db(move |store| {
            store.read(|db| {
                allowed::<S>(db, &reader, book.as_deref())?;
                let accounts = |db: &Connection| ReaderAccounts::<S>::read(db, &reader, Vec::new());
                let mut chat = threads.page(db, &reader, &thread, &accounts)?;
                if chat.thread.project.is_none() {
                    allowed::<S>(db, &reader, chat.thread.book.as_deref())?;
                }
                let mut gone = S::AiSpaces::kept_out(db, &thread)?;
                if let Some(shut) = &shut {
                    gone.extend(S::AiSpaces::told_of(db, &thread, shut)?);
                }
                chat.messages.retain(|message| !gone.contains(&message.id));
                Ok(match number {
                    Some(number) => conversation_message(&chat.messages, number, offset, page)?,
                    None => conversation_list(&chat.messages, before),
                })
            })
        })
        .await?;
    Ok(told.into())
}
