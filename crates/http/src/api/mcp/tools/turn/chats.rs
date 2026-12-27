use std::sync::Arc;

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::book_tools::Told;
use wordperch_intelligence_api::spaces::{Kind, Ledger, Lesson, Reading, Sight, Space, SpacesCalls as _, open};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_mcp_api::rpc::{Arguments, Bad};
use wordperch_mcp_api::tools::MESSAGE_CHARS;
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_store::Error;

use super::super::super::super::Api;
use super::super::super::super::ai::space::fences;
use super::super::super::super::book::with_book_titled;
use super::super::super::super::catalog::for_agent;
use super::super::super::super::prepare::still;
use super::super::{Fail, failure};
use super::{Answer, admitted, allowed};
use crate::{Ports, Services};

struct Seen<'a> {
    db: &'a Connection,
    space: &'a Space,
    sight: &'a Sight,
    ledger: &'a mut Ledger,
}

pub(super) async fn chat_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    space: Space,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Answer, Fail> {
    match name {
        "list_chats" => {
            let before = args.string("before", 10)?;
            in_space(api, grant, &space, false, move |s| {
                S::AiSpaces::list_chats(s.db, s.space, s.sight, s.ledger, before.as_deref())
            })
            .await
        }
        "search_chats" => {
            let query = args.required("query", 200)?;
            in_space(api, grant, &space, false, move |s| {
                S::AiSpaces::search_chats(s.db, s.space, s.sight, s.ledger, &query)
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
            in_space(api, grant, &space, false, move |s| {
                let reading = Reading {
                    chat: &chat,
                    message,
                    offset,
                    before,
                    page,
                };
                S::AiSpaces::read_chat(s.db, s.space, s.sight, s.ledger, reading)
            })
            .await
        }
        "forget" => {
            let item = args.required("item", 10)?;
            let gone = in_space(api, grant, &space, true, move |s| {
                S::AiSpaces::forget_asked(s.db, s.ledger, &item, now_ms())
            })
            .await?;
            api.shared_changed(&grant.reader, space);
            Ok(gone)
        }
        _ => {
            let text = args.string("text", 2000)?.unwrap_or_default();
            let kind = args.required("kind", 20)?;
            let kind = Kind::parse(utf16::trim(&kind))
                .ok_or_else(|| Bad::Arguments("kind must be interest, view, question or settled.".into()))?;
            let replaces = args.string("replaces", 10)?.filter(|key| !utf16::is_blank(key));
            let kept = in_space(api, grant, &space, true, move |s| {
                let lesson = Lesson {
                    text: &text,
                    kind,
                    replaces: replaces.as_deref(),
                };
                S::AiSpaces::remember::<Ports<S>>(s.db, s.space, s.ledger, lesson, now_ms())
            })
            .await?;
            api.shared_changed(&grant.reader, space);
            Ok(kept)
        }
    }
}

async fn in_space<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    space: &Space,
    write: bool,
    work: impl FnOnce(Seen<'_>) -> wordperch_store::Result<Told> + Send + 'static,
) -> Result<Answer, Fail> {
    let space = match space {
        Space::Book(book) => Space::Book(admitted(api, grant, Some(book)).await?.unwrap_or_else(|| book.clone())),
        project @ Space::Project(_) => project.clone(),
    };
    let ledger = api.ledgers.of(&grant.reader, &grant.turn);
    let ledger = ledger.ok_or_else(|| failure("chats_unavailable"))?;
    if let Some(live) = &grant.live {
        let asked = (live.question)().await.ok_or_else(|| failure("chats_unavailable"))?;
        open(&ledger).asks(&asked.thread, &asked.message);
    }
    let reader = for_agent(api, &grant.reader).await?;
    if let Space::Book(book) = &space {
        with_book_titled(api, &reader, book).await?;
    }
    let id = grant.reader.clone();
    let told = api
        .db(move |store| {
            let fences = fences::<S>(store, &id, Some(&space))?;
            let within = |db: &Connection| {
                if !still::<S>(db, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mut ledger = open(&ledger);
                let shut = ledger
                    .team
                    .as_ref()
                    .map_or_else(Default::default, |team| team.shut.clone());
                let book = match &space {
                    Space::Book(book) => Some(book.as_str()),
                    Space::Project(_) => None,
                };
                allowed::<S>(db, &id, book)?;
                if book.is_some_and(|book| fences.iter().all(|fence| fence.book != book)) {
                    return Err(Error::Failure("passage_not_read"));
                }
                work(Seen {
                    db,
                    space: &space,
                    sight: &Sight {
                        fences: fences.clone(),
                        shut,
                    },
                    ledger: &mut ledger,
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
