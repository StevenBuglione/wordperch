use std::sync::Arc;

use serde_json::json;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::rules::book_tools::{self, size};
use wordperch_library_api::notes::Notes as _;
use wordperch_mcp_api::rpc::Arguments;
use wordperch_mcp_api::tokens::{Activity, AgentAccess, Tokens as _};
use wordperch_mcp_api::tools::{AGENT_BOOK_CHARS, AGENT_RECAP_CHARS};
use wordperch_store::Error;

use super::super::super::Api;
use super::super::super::book::{in_edition, with_book_titled};
use super::super::super::catalog::for_agent;
use super::super::super::study_ops::source_quiz;
use super::{Fail, failure, open_to_ai};
use crate::{Ports, Services};

const ONE_CHAPTER: i32 = 700;

pub(super) async fn recap<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let (from, to) = (args.int("from", -100_000, 100_000)?, args.int("to", -100_000, 100_000)?);
    let reader = for_agent(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    Ok(in_edition(api, &reader, move |db, principal, now| {
        open_to_ai::<S>(db, principal, &book)?;
        let edition = S::LibraryNotes::edition_for(db, principal, &book)?.ok_or(Error::Failure("passage_not_read"))?;
        let scope = S::AiScope::read_scope::<Ports<S>>(db, principal, &edition, &book)?;
        let left = AGENT_BOOK_CHARS - S::McpTokens::quoted(db, &access.token, &book, now - 86_400)?;
        if left < ONE_CHAPTER {
            return Err(Error::Failure("passage_allowance_used"));
        }
        let room = left.min(AGENT_RECAP_CHARS);
        let told = match book_tools::recap(&scope, from, to, room, None) {
            Err(refused) if refused.0 == "turn_budget_used" => return Err(Error::Failure("recap_too_wide")),
            told => told?,
        };
        let sent = size(&told.json);
        if sent > room {
            return Err(Error::Failure("recap_too_wide"));
        }
        let summary = format!("Read recap material of {title}: {}", told.summary);
        let activity = Activity {
            tool: "recap",
            book: Some(&book),
            summary: &summary,
            chars: sent,
        };
        S::McpTokens::log(db, &access, activity, now)?;
        let mut out = told.json;
        if let Some(fields) = out.as_object_mut() {
            fields.insert("bookId".into(), book.into());
            fields.insert("title".into(), title.into());
            fields.insert("allowanceLeft".into(), (left - sent).into());
        }
        Ok(out.to_string())
    })
    .await?)
}

pub(super) async fn start<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let count = args.int("questions", 1, 10)?.unwrap_or(5);
    if !access.allow_changes {
        return Err(failure("agent_changes_off"));
    }
    let reader = for_agent(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let quiz = Box::pin(source_quiz(api, &reader, &book, count)).await?;
    let access = access.clone();
    let told = json!({
        "bookId": book,
        "title": title,
        "started": quiz.started,
        "questions": quiz.questions,
        "answered": quiz.answered,
        "where": "The reader answers it in WordPerch, in this book's Study.",
    });
    in_edition(api, &reader, move |db, principal, now| {
        open_to_ai::<S>(db, principal, &book)?;
        if quiz.started {
            let summary = format!("Started a quiz on {title}");
            let activity = Activity {
                tool: "start_study_session",
                book: Some(&book),
                summary: &summary,
                chars: 0,
            };
            S::McpTokens::log(db, &access, activity, now)?;
        }
        Ok(())
    })
    .await?;
    Ok(told.to_string())
}
