use std::sync::Arc;

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::book_tools::Told;
use wordperch_intelligence_api::spaces::{Fence, Kind, Ledger, Lesson, Reading, Space, SpacesCalls as _, open};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_mcp_api::rpc::{Arguments, Bad};
use wordperch_mcp_api::tools::MESSAGE_CHARS;
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_store::Error;

use super::super::super::super::Api;
use super::super::super::super::ai::space::settle;
use super::super::super::super::book::with_book_titled;
use super::super::super::super::catalog::for_agent;
use super::super::super::super::prepare::still;
use super::super::{Fail, failure};
use super::{Answer, admitted, allowed};
use crate::{Ports, Services};

struct Seen<'a> {
    db: &'a Connection,
    space: &'a Space,
    fence: &'a Fence,
    ledger: &'a mut Ledger,
}

pub(super) async fn chat_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    book: &str,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Answer, Fail> {
    match name {
        "list_chats" => {
            let before = args.string("before", 10)?;
            in_space(api, grant, book, false, move |s| {
                S::AiSpaces::list_chats(s.db, s.space, s.fence, s.ledger, before.as_deref())
            })
            .await
        }
        "search_chats" => {
            let query = args.required("query", 200)?;
            in_space(api, grant, book, false, move |s| {
                S::AiSpaces::search_chats(s.db, s.space, s.fence, s.ledger, &query)
            })
            .await
        }
        "read_chat" => {
            let chat = args.required("chat", 10)?;
            let message = args.int("message", 1, 100_000)?;
            let offset = args.int("offset", 0, 10_000_000)?.unwrap_or(0);
            let before = args.int("before", 1, 100_000)?;
            let page = MESSAGE_CHARS.min(grant.chars_left() - 600);
            if page <= 0 {
                return Err(failure(super::SPENT));
            }
            in_space(api, grant, book, false, move |s| {
                let reading = Reading {
                    chat: &chat,
                    message,
                    offset,
                    before,
                    page,
                };
                S::AiSpaces::read_chat(s.db, s.space, s.fence, s.ledger, reading)
            })
            .await
        }
        "forget" => {
            let item = args.required("item", 10)?;
            let gone = in_space(api, grant, book, true, move |s| {
                S::AiSpaces::forget_asked(s.db, s.ledger, &item, now_ms())
            })
            .await?;
            api.space_changed(&grant.reader, book);
            Ok(gone)
        }
        _ => {
            let text = args.string("text", 2000)?.unwrap_or_default();
            let kind = args.required("kind", 20)?;
            let kind = Kind::parse(utf16::trim(&kind))
                .ok_or_else(|| Bad::Arguments("kind must be interest, view, question or settled.".into()))?;
            let replaces = args.string("replaces", 10)?.filter(|key| !utf16::is_blank(key));
            let kept = in_space(api, grant, book, true, move |s| {
                let lesson = Lesson {
                    text: &text,
                    kind,
                    replaces: replaces.as_deref(),
                };
                S::AiSpaces::remember::<Ports<S>>(s.db, s.space, s.ledger, lesson, now_ms())
            })
            .await?;
            api.space_changed(&grant.reader, book);
            Ok(kept)
        }
    }
}

async fn in_space<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    book: &str,
    write: bool,
    work: impl FnOnce(Seen<'_>) -> wordperch_store::Result<Told> + Send + 'static,
) -> Result<Answer, Fail> {
    let book = admitted(api, grant).await?.unwrap_or_else(|| book.to_owned());
    let ledger = api.ledgers.of(&grant.reader, &grant.turn);
    let ledger = ledger.ok_or_else(|| failure("chats_unavailable"))?;
    if let Some(live) = &grant.live {
        let asked = (live.question)().await.ok_or_else(|| failure("chats_unavailable"))?;
        open(&ledger).asks(&asked.thread, &asked.message);
    }
    let reader = for_agent(api, &grant.reader).await?;
    with_book_titled(api, &reader, &book).await?;
    let id = grant.reader.clone();
    let told = api
        .db(move |store| {
            settle::<S>(store, &id, &book, None)?;
            let within = |db: &Connection| {
                if !still::<S>(db, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                allowed::<S>(db, &id, Some(&book))?;
                let fence = S::AiSpaces::fence::<Ports<S>>(db, &id, &book)?;
                work(Seen {
                    db,
                    space: &Space::Book(book.clone()),
                    fence: &fence.ok_or(Error::Failure("passage_not_read"))?,
                    ledger: &mut open(&ledger),
                })
            };
            if write {
                store.write(|tx| within(tx))
            } else {
                store.read(within)
            }
        })
        .await?;
    Ok(told.into())
}
