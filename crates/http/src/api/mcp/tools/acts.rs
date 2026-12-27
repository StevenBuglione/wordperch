use std::sync::Arc;

use serde_json::Value;
use wordperch_intelligence_api::tasks::model::{Message, Part, Role};
use wordperch_intelligence_api::threads::{ReaderAccounts as _, Threads as _};
use wordperch_intelligence_api::voice::acts::{Call, Chapter, Command, Kept, MOST_PASSAGES, MOST_WORDS, Source, Typed};
use wordperch_mcp_api::rpc::{Arguments, Bad};
use wordperch_mcp_api::turn::TurnGrant;

use super::super::super::Api;
use super::super::super::book::with_book_titled;
use super::super::super::catalog::for_agent;
use super::turn::Answer;
use super::{Fail, failure};
use crate::Services;
use crate::hosts::ReaderAccounts;

fn wrong(text: &str) -> Fail {
    Fail::Bad(Bad::Arguments(text.to_owned()))
}

fn count(args: &Arguments<'_>, name: &str, most: i32) -> Result<Option<u32>, Fail> {
    Ok(args.int(name, 1, most)?.and_then(|n| u32::try_from(n).ok()))
}

fn chapter(args: &Arguments<'_>) -> Result<Chapter, Fail> {
    let numbered = count(args, "chapter", 999)?;
    let listed = count(args, "listed", 999)?;
    let which = args.string("which", 20)?;
    match (numbered, listed, which.as_deref()) {
        (Some(number), None, None) => Ok(Chapter::Numbered(number)),
        (None, Some(number), None) => Ok(Chapter::Listed(number)),
        (None, None, Some("next")) => Ok(Chapter::Next),
        (None, None, Some("previous")) => Ok(Chapter::Previous),
        (None, None, Some("start")) => Ok(Chapter::Start),
        (None, None, Some(_)) => Err(wrong("which must be next, previous or start.")),
        _ => Err(wrong("Give exactly one of chapter, listed or which.")),
    }
}

fn kept(args: &Arguments<'_>) -> Result<Option<Kept>, Fail> {
    match args.string("kind", 20)?.as_deref() {
        None => Ok(None),
        Some("note") => Ok(Some(Kept::Note)),
        Some("bookmark") => Ok(Some(Kept::Bookmark)),
        Some(_) => Err(wrong("kind must be note or bookmark.")),
    }
}

pub(super) fn command(name: &str, args: &Arguments<'_>) -> Result<Option<Command>, Fail> {
    let most = i32::try_from(MOST_PASSAGES).unwrap_or(1);
    let passages = || Ok::<_, Fail>(count(args, "passages", most)?.unwrap_or(1));
    Ok(Some(match name {
        "pause_reading" => Command::Pause,
        "continue_reading" => Command::Continue,
        "go_back" => Command::Back {
            passages: passages()?,
            bare: false,
        },
        "go_forward" => Command::Forward { passages: passages()? },
        "go_to_chapter" => Command::Chapter(chapter(args)?),
        "return_to_place" => Command::Return,
        "bookmark_passage" => Command::Bookmark,
        "write_note" => {
            let most = usize::try_from(MOST_WORDS).unwrap_or(0);
            Command::Note(args.required("words", most)?)
        }
        "undo_last" => Command::Undo(kept(args)?),
        _ => return Ok(None),
    }))
}

pub(super) fn own_words(message: &Message) -> String {
    let texts = message.parts.iter().filter_map(|part| {
        if let Part::Text { text } = part {
            Some(text.as_str())
        } else {
            None
        }
    });
    texts.collect::<Vec<_>>().join("\n")
}

pub(super) async fn messages<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<Vec<Message>, Fail> {
    let thread = grant.thread.clone().ok_or_else(|| failure("no_thread_in_turn"))?;
    let (reader, threads) = (grant.reader.clone(), api.threads()?);
    let page = api
        .db(move |store| {
            store.read(|db| {
                let accounts = |db: &rusqlite::Connection| ReaderAccounts::<S>::read(db, &reader, Vec::new());
                threads.page(db, &reader, &thread, &accounts)
            })
        })
        .await?;
    Ok(page.messages)
}

async fn typed<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<Typed, Fail> {
    let messages = messages(api, grant).await?;
    let newest = messages.iter().rev().find(|message| message.role == Role::Reader);
    let own = newest.filter(|message| message.id == grant.turn);
    let message = own.ok_or_else(|| failure("voice_action_not_asked"))?;
    Ok(Typed {
        message: message.id.clone(),
        text: own_words(message),
    })
}

fn told(answer: &Value) -> String {
    let chapter = answer.get("listedChapter").and_then(Value::as_i64);
    let named = answer.get("chapterName").and_then(Value::as_str);
    let state = answer.get("state").and_then(Value::as_str).unwrap_or_default();
    match (state, chapter) {
        ("asking", _) => "Asked you first".to_owned(),
        ("sent", _) => "Not confirmed yet".to_owned(),
        ("saved", _) => "Saved".to_owned(),
        ("already", _) => "Already there".to_owned(),
        ("undone", _) => "Undone".to_owned(),
        ("dismissed", _) => "Left as it was".to_owned(),
        ("edge", _) => "Nowhere further to go".to_owned(),
        (_, Some(chapter)) => format!("Done, in chapter {chapter}"),
        _ => named.map_or_else(|| "Done".to_owned(), |name| format!("Done, in {name}")),
    }
}

pub(super) async fn act<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    book: &str,
    command: Command,
    plays: bool,
) -> Result<Answer, Fail> {
    let turn = api.floor.turn(&grant.reader, book);
    let reader = for_agent(api, &grant.reader).await?;
    with_book_titled(api, &reader, book).await?;
    let turn = turn.ok_or_else(|| failure("voice_reader_not_here"))?;
    let source = if grant.spoken {
        Source::Said(turn)
    } else {
        Source::Typed(typed(api, grant).await?)
    };
    if !grant.live() {
        return Err(failure("voice_action_not_asked"));
    }
    let call = Call { command, plays, source };
    let answer = api.floor.call(&grant.reader, book, call).await.map_err(failure)?;
    Ok(Answer {
        summary: told(&answer),
        json: answer.to_string(),
        count: None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_chapter_is_told_by_its_printed_number_or_else_by_its_name() {
        for (more, said) in [
            (json!({"listedChapter": 4}), "Done, in chapter 4"),
            (json!({"chapterName": "The Ferry"}), "Done, in The Ferry"),
            (json!({"chapterName": "a later chapter"}), "Done, in a later chapter"),
            (json!({}), "Done"),
        ] {
            let mut answer = json!({"state": "done"});
            let fields = answer.as_object_mut().unwrap();
            fields.extend(more.as_object().unwrap().clone());
            assert_eq!(told(&answer), said);
        }
    }
}
