use std::sync::Arc;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::threads::{ReaderAccounts as _, Threads as _};
use wordperch_library_api::events::Events as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_mcp_api::tools::Tools as _;
use wordperch_reading_api::position::Position as _;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::book_tools::{self, Told, UNTRUSTED, many, size};
use wordperch_intelligence_api::rules::conversation::{conversation_list, conversation_message};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::tasks::model::Message;
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::{Arguments, Bad, Call};
use wordperch_mcp_api::tools::{CARDS, CHAPTER_CHARS, MAX_CARD, MESSAGE_CHARS, PASSAGE_TOOL};
use wordperch_mcp_api::turn::{Live, ToolEvent, TurnGrant, Unmet};
use wordperch_store::Error;

use super::super::super::Api;
use super::super::super::account::Stop;
use super::super::super::book::with_book_titled;
use super::super::super::catalog::scheduled;
use super::acts;
use super::notebook::{agent_note, kept_notes};
use super::{Fail, books_json, failure, search};
use crate::hosts::ReaderAccounts;
use crate::{Ports, Services};

mod chats;

pub(super) struct Answer {
    pub(super) json: String,
    pub(super) count: Option<i32>,
    pub(super) summary: String,
    pub(super) card: Option<Json>,
}

impl From<Told> for Answer {
    fn from(told: Told) -> Self {
        Self {
            json: told.json.to_string(),
            count: Some(told.count),
            summary: told.summary,
            card: None,
        }
    }
}

pub(in super::super) async fn turn<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> String {
    let id = grant.begin();
    let event = |state: &'static str, summary: Option<String>| ToolEvent {
        call_id: id.clone().unwrap_or_else(|| "over-budget".to_owned()),
        tool: call.tool.name.to_owned(),
        args: call.arguments.clone(),
        state,
        summary,
        count: None,
        chars: 0,
        card: None,
    };
    let failed = |summary: &str| {
        let summary = utf16::take(sentence(summary), 120).into_owned();
        grant.emit(event("failed", Some(summary)));
    };
    let refused = |reason: &str| {
        failed(&S::McpTools::explain(reason));
        S::McpRpc::refused(reason)
    };
    if id.is_none() {
        return refused("turn_budget_used");
    }
    grant.emit(event("running", None));
    if let Some(live) = grant.live.as_ref().filter(|live| live.tools.contains(&call.tool)) {
        return match on_stage(api, grant, live, call).await {
            Ok(told) => {
                grant.emit(event("done", Some(call.tool.title.to_owned())));
                S::McpRpc::result(&told)
            }
            Err(unmet) => {
                failed(&unmet.words);
                S::McpRpc::tool_error(&unmet.words, Some(unmet.reason))
            }
        };
    }
    match run(api, grant, call).await {
        Ok(answer) => {
            let sent = i32::try_from(utf16::utf16_len(&answer.json)).unwrap_or(i32::MAX);
            if !grant.afford(sent) && !call.tool.write {
                return refused("turn_budget_used");
            }
            grant.emit(ToolEvent {
                count: answer.count,
                chars: sent,
                card: answer.card,
                ..event("done", Some(answer.summary))
            });
            S::McpRpc::result(&answer.json)
        }
        Err(Fail::Bad(Bad::Arguments(text))) => {
            failed("Wrong arguments");
            S::McpRpc::tool_error(&text, None)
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

async fn on_stage<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    live: &Live,
    call: &Call,
) -> Result<String, Unmet> {
    let unmet = |reason: &'static str| Unmet {
        reason,
        words: S::McpTools::explain(reason),
    };
    match admitted(api, grant).await {
        Ok(()) => {}
        Err(Fail::Stop(Stop::Fail(Error::Failure(code)))) => return Err(unmet(code)),
        Err(Fail::Bad(_) | Fail::Stop(_)) => return Err(unmet("server_error")),
    }
    let arguments = Json::Object(call.arguments.clone()).to_json();
    (live.call)(call.tool.name, &arguments.map_err(|_| unmet("server_error"))?)
}

fn sentence(text: &str) -> &str {
    text.split('.').next().unwrap_or_default()
}

async fn run<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> Result<Answer, Fail> {
    let args = Arguments::new(&call.arguments, &call.tool)?;
    match call.tool.name {
        "render_card" => {
            admitted(api, grant).await?;
            card(&args)
        }
        "search_library" => {
            admitted(api, grant).await?;
            let books = search(api, &grant.reader, &args).await?;
            let count = i32::try_from(books.len()).unwrap_or(i32::MAX);
            Ok(Answer {
                json: books_json(&books),
                count: Some(count),
                summary: many(count, "book", "books"),
                card: None,
            })
        }
        PASSAGE_TOOL => {
            admitted(api, grant).await?;
            let passage = grant.passage.as_deref().ok_or_else(|| failure("no_passage_in_turn"))?;
            Ok(Answer {
                json: json!({ "text": passage, "untrusted": UNTRUSTED }).to_string(),
                count: None,
                summary: "The passage on screen".to_owned(),
                card: None,
            })
        }
        "read_conversation" => conversation(api, grant, &args).await,
        name => book_tool(api, grant, name, &args).await,
    }
}

async fn book_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Answer, Fail> {
    let book = grant.book.as_deref().ok_or_else(|| failure("no_book_in_turn"))?;
    if args
        .string("book_id", 200)?
        .is_some_and(|asked| !utf16::is_blank(&asked) && asked != book)
    {
        return Err(failure("book_not_in_turn"));
    }
    if let Some(command) = acts::command(name, args)? {
        admitted(api, grant).await?;
        return acts::act(api, grant, book, command, args.flag("play")?.unwrap_or(false)).await;
    }
    let left = grant.chars_left();
    match name {
        "list_chapters" => in_book(api, grant, book, |b| Ok(book_tools::chapters(b.scope, b.chapters)?)).await,
        "get_chapter" => {
            let chapter = args
                .int("chapter", 1, 100_000)?
                .ok_or_else(|| Bad::Arguments("chapter is required.".into()))?;
            let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
            let read = move |b: Open<'_>| Ok(book_tools::chapter(b.scope, chapter, offset, CHAPTER_CHARS, left)?);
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
            let (from, to) = (args.int("from", 1, 100_000)?, args.int("to", 1, 100_000)?);
            in_book(api, grant, book, move |b| {
                Ok(book_tools::recap(b.scope, from, to, left)?)
            })
            .await
        }
        "list_notes" => {
            let limit = args.int("limit", 1, 100)?.unwrap_or(30);
            in_book(api, grant, book, move |b| notes::<S>(&b, limit, left)).await
        }
        "list_chats" | "search_chats" | "read_chat" | "remember" | "forget" => {
            chats::chat_tool(api, grant, book, name, args).await
        }
        _ => Err(Fail::Stop(super::super::super::account::misrouted())),
    }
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
    admitted(api, grant).await?;
    let reader = scheduled(api, &grant.reader).await?;
    let title = with_book_titled(api, &reader, book).await?;
    let (id, book) = (grant.reader.clone(), book.to_owned());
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
                let last = S::ReadingPosition::section_hrefs(db, &edition)?.pop();
                let chapters = match last {
                    Some(href) => S::LibraryNotes::chapter(db, &edition, &href)?.unwrap_or(1),
                    None => 1,
                };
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
    Ok(told.into())
}

fn allowed<S: Services>(db: &Connection, reader: &str, book: Option<&str>) -> wordperch_store::Result<()> {
    if !S::AccountsPermissions::read(db, reader)?.intelligence {
        return Err(Error::Failure("permission_denied"));
    }
    match book {
        Some(book) if S::LibraryEvents::private_book(db, reader, book)? => Err(Error::Failure("book_private_from_ai")),
        Some(_) | None => Ok(()),
    }
}

async fn admitted<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<(), Fail> {
    let (reader, book) = (grant.reader.clone(), grant.book.clone());
    Ok(api
        .db(move |store| store.read(|db| allowed::<S>(db, &reader, book.as_deref())))
        .await?)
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
        return Err(Error::Failure("turn_budget_used"));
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
        return Err(failure("turn_budget_used"));
    }
    let (reader, book) = (grant.reader.clone(), grant.book.clone());
    let threads = api.threads()?;
    let told = api
        .db(move |store| {
            store.read(|db| {
                allowed::<S>(db, &reader, book.as_deref())?;
                let accounts = |db: &Connection| ReaderAccounts::<S>::read(db, &reader, Vec::new());
                let mut chat = threads.page(db, &reader, &thread, &accounts)?;
                allowed::<S>(db, &reader, chat.thread.book.as_deref())?;
                let gone = S::AiSpaces::kept_out(db, &thread)?;
                chat.messages.retain(|message| !gone.contains(&message.id));
                for message in &mut chat.messages {
                    unquote_private::<S>(db, &reader, message)?;
                }
                Ok(match number {
                    Some(number) => conversation_message(&chat.messages, number, offset, page)?,
                    None => conversation_list(&chat.messages, before),
                })
            })
        })
        .await?;
    Ok(told.into())
}

fn unquote_private<S: Services>(db: &Connection, reader: &str, message: &mut Message) -> wordperch_store::Result<()> {
    for context in &mut message.context {
        if let Some(book) = context.book.as_deref()
            && S::LibraryEvents::private_book(db, reader, book)?
        {
            context.quote = None;
        }
    }
    Ok(())
}

fn card(args: &Arguments<'_>) -> Result<Answer, Fail> {
    let kind = args.required("kind", 20)?;
    let data = card_data(&kind, args.raw("data")).ok_or_else(|| failure("invalid_card"))?;
    Ok(Answer {
        json: json!({ "shown": true, "kind": kind }).to_string(),
        count: None,
        summary: format!("A {kind} card"),
        card: Some(Json::Object(vec![
            ("kind".into(), Json::String(kind)),
            ("data".into(), data),
        ])),
    })
}

fn card_data(kind: &str, data: Option<&Json>) -> Option<Json> {
    let data = data.filter(|d| matches!(d, Json::Object(_)))?;
    let fits = data
        .to_json()
        .is_ok_and(|written| utf16::utf16_len(&written) <= MAX_CARD);
    (CARDS.contains(&kind) && fits).then(|| data.clone())
}
