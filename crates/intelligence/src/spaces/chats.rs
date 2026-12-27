use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, Row, named_params};
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::book_tools::{Told, many};
use wordperch_intelligence_api::rules::conversation::{conversation_list, conversation_message};
use wordperch_intelligence_api::rules::plain::first_line;
use wordperch_intelligence_api::rules::spaces::{
    CHAT_LABEL, DELETED_LABEL, LATER_PROJECT_TITLE, LATER_TITLE, UNTRUSTED_CHATS, ago, quoted,
};
use wordperch_intelligence_api::spaces::{Fence, Ledger, Reading, Sight, Space};
use wordperch_store::{CachedReads as _, Error, Result};

use super::memory::shelf;
use super::sight::{TELLS_SHUT, shut};
use super::{FENCE, SAID, TELLS_PRIVATE, TITLED, VISIBLE, fences, inside, private_items};
use crate::tasks::model::{Message, Part};
use crate::threads::messages_where;
use crate::threads::names::{Among, Names};

const FORGOTTEN_START: &str = "EXISTS (SELECT 1 FROM ai_message f WHERE f.thread_id=t.id AND f.kept_out=1
    AND f.seq=(SELECT min(g.seq) FROM ai_message g WHERE g.thread_id=t.id))";
const LISTED: usize = 20;
const FOUND: usize = 12;
const BRIEF_CHATS: usize = 8;
const BRIEF_ITEMS: usize = 20;
const BRIEF_CHARS: usize = 4_000;
const LINE: usize = 160;
const SHORTEST_WORD: usize = 3;

struct Chat {
    thread: String,
    title: Option<String>,
    message: String,
    text: String,
    by_reader: bool,
    at: i64,
    book: Option<String>,
}

fn chat(r: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        thread: r.get(0)?,
        title: r.get(1)?,
        message: r.get(2)?,
        text: r.get(3)?,
        by_reader: r.get::<_, String>(4)? == "reader",
        at: r.get(5)?,
        book: r.get(6)?,
    })
}

fn others(
    db: &Connection,
    space: &Space,
    at: &Sight,
    ledger: &Ledger,
    before: Option<i64>,
    most: usize,
) -> Result<Vec<Chat>> {
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT t.id, CASE WHEN {TITLED} AND NOT {FORGOTTEN_START} THEN t.title END,
            l.id, substr(l.text,1,400), l.role, l.created_at, t.book_title FROM ai_thread t
            JOIN ai_message l ON l.id=(SELECT m.id FROM ai_message m WHERE m.thread_id=t.id AND {SAID} AND NOT ({TELLS_PRIVATE})
                AND NOT {TELLS_SHUT} AND {VISIBLE} ORDER BY m.seq DESC LIMIT 1)
            WHERE t.principal_id=:reader AND {} AND t.id<>:thread AND (:before IS NULL OR l.created_at<:before)
            ORDER BY l.created_at DESC, t.id LIMIT :most",
        inside(space)
    ))?;
    let rows = statement.query_map(
        named_params! {
            ":reader": ledger.reader, ":space": space.id(), ":thread": ledger.thread, ":before": before,
            ":fences": fences(&at.fences), ":shut": shut(&at.shut),
            ":most": i64::try_from(most).unwrap_or(i64::MAX),
        },
        chat,
    )?;
    titled(db, space, at, ledger, rows.collect::<rusqlite::Result<_>>()?)
}

fn titled(db: &Connection, space: &Space, at: &Sight, ledger: &Ledger, mut chats: Vec<Chat>) -> Result<Vec<Chat>> {
    if chats.is_empty() {
        return Ok(chats);
    }
    let names = Names::read(db, &ledger.reader, Among::Space(space))?;
    for chat in &mut chats {
        if chat.title.is_some() {
            chat.title = names.told(db, &chat.thread, &at.fences)?;
        }
    }
    Ok(chats)
}

pub fn brief(db: &Connection, space: &Space, at: &Sight, ledger: &mut Ledger, now: i64) -> Result<Option<String>> {
    let mut known = shelf(db, &ledger.reader, space, at)?.known;
    let private = private_items(db, &ledger.reader, space, &at.shut)?;
    known.retain(|item| !private.contains(&item.id));
    let mut room = BRIEF_CHARS;
    let mut fits = |line: &str| {
        let size = utf16::utf16_len(line) + 1;
        let fits = size <= room;
        room = room.saturating_sub(size);
        fits
    };
    let mut items = Vec::new();
    let own = known.iter().filter(|item| item.by_reader);
    for item in own.chain(known.iter().filter(|item| !item.by_reader)).take(BRIEF_ITEMS) {
        let mut next = ledger.clone();
        let mut line = format!("- {} ({}", next.item(&item.id), item.kind);
        if item.by_reader {
            line.push_str(", in the reader's own words");
        }
        line.push_str("): ");
        line.push_str(&quoted(&item.text, 200));
        let elsewhere = item.sources.iter().find(|source| source.thread != next.thread);
        if let Some(source) = elsewhere.filter(|source| heard(db, &source.message).unwrap_or(false)) {
            line.push_str(" [");
            line.push_str(&next.cite(&source.thread, &source.message));
            line.push(']');
        }
        if !fits(&line) {
            break;
        }
        *ledger = next;
        items.push(line);
    }
    let mut chats = Vec::new();
    for chat in others(db, space, at, ledger, None, BRIEF_CHATS)? {
        let mut next = ledger.clone();
        let key = next.cite(&chat.thread, &chat.message);
        let title = chat
            .title
            .as_deref()
            .map_or_else(|| "a chat".to_owned(), |t| quoted(t, 80));
        let about = chat.book.as_deref().filter(|_| next.team.is_some());
        let about = about.map_or_else(String::new, |book| format!(" about {}", quoted(book, 80)));
        let who = if chat.by_reader {
            "the reader last asked"
        } else {
            "it last said"
        };
        let line = format!(
            "- [{key}] {title}{about}, {}; {who}: {}",
            ago(chat.at, now),
            quoted(&first_line(&chat.text).unwrap_or_default(), LINE)
        );
        if !fits(&line) {
            break;
        }
        *ledger = next;
        chats.push(line);
    }
    let sections = [("Settled so far:", items), ("Other chats, newest first:", chats)];
    let written: Vec<String> = sections
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(heading, lines)| format!("{heading}\n{}", lines.join("\n")))
        .collect();
    Ok((!written.is_empty()).then(|| written.join("\n\n")))
}

pub(crate) fn heard(db: &Connection, message: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        &format!("SELECT EXISTS (SELECT 1 FROM ai_message m WHERE m.id=? AND m.kept_out=0 AND NOT ({TELLS_PRIVATE}))"),
        [message],
        |r| r.get(0),
    )?)
}

fn shown(chat: &Chat, ledger: &mut Ledger, text: &str) -> Value {
    let mut told = json!({
        "chat": ledger.cite(&chat.thread, &chat.message),
        "title": chat.title,
        "who": if chat.by_reader { "reader" } else { "assistant" },
        "at": chat.at,
        "text": text,
    });
    if let Some((told, book)) = told.as_object_mut().zip(chat.book.as_deref())
        && ledger.team.is_some()
    {
        told.insert("book".to_owned(), book.into());
    }
    told
}

fn listed(chats: &[Value], more: bool, one: &str, several: &str) -> Told {
    let count = i32::try_from(chats.len()).unwrap_or(i32::MAX);
    Told {
        json: json!({"chats": chats, "more": more, "untrusted": UNTRUSTED_CHATS}),
        count,
        summary: many(count, one, several),
    }
}

fn cited(ledger: &Ledger, key: &str) -> Result<(String, String)> {
    let cite = ledger.cited(key).ok_or(Error::Failure("chat_not_found"))?;
    Ok((cite.thread.clone(), cite.message.clone()))
}

pub fn list_chats(
    db: &Connection,
    space: &Space,
    at: &Sight,
    ledger: &mut Ledger,
    before: Option<&str>,
) -> Result<Told> {
    let before = match before {
        None => None,
        Some(key) => {
            let (_, message) = cited(ledger, key)?;
            db.query_row_cached("SELECT created_at FROM ai_message WHERE id=?", [message], |r| r.get(0))
                .optional()?
        }
    };
    let mut chats = others(db, space, at, ledger, before, LISTED + 1)?;
    let more = chats.len() > LISTED;
    chats.truncate(LISTED);
    let lines: Vec<Value> = chats
        .iter()
        .map(|chat| {
            let line = first_line(&chat.text).unwrap_or_default();
            shown(chat, ledger, &utf16::take(&line, LINE))
        })
        .collect();
    Ok(listed(&lines, more, "chat", "chats"))
}

fn phrase(word: &str) -> String {
    format!("\"{}\"", word.replace('"', "\"\""))
}

fn around(text: &str, words: &[&str]) -> String {
    let low = text.to_lowercase();
    let at = words
        .iter()
        .filter_map(|word| low.find(&word.to_lowercase()))
        .min()
        .map_or(0, |at| low.get(..at).map_or(0, |before| before.chars().count()));
    let from = at.saturating_sub(120);
    let piece: String = text.chars().skip(from).take(360).collect();
    let piece = piece.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}{piece}", if from > 0 { "…" } else { "" })
}

pub fn search_chats(db: &Connection, space: &Space, at: &Sight, ledger: &mut Ledger, query: &str) -> Result<Told> {
    let words: Vec<&str> = query
        .split(|c: char| !utf16::is_letter_or_digit(c))
        .filter(|word| word.chars().count() >= SHORTEST_WORD)
        .take(8)
        .collect();
    if words.is_empty() {
        return Err(Error::Failure("chat_search_short"));
    }
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT t.id, CASE WHEN {TITLED} AND NOT {FORGOTTEN_START} THEN t.title END,
            m.id, m.text, m.role, m.created_at, t.book_title FROM ai_message_search
            JOIN ai_message m ON m.rowid=ai_message_search.rowid JOIN ai_thread t ON t.id=m.thread_id
            WHERE ai_message_search MATCH :words AND t.principal_id=:reader AND {} AND t.id<>:thread
            AND {SAID} AND NOT ({TELLS_PRIVATE}) AND NOT {TELLS_SHUT} AND {VISIBLE}
            ORDER BY m.created_at DESC, m.seq DESC LIMIT :most",
        inside(space)
    ))?;
    let mut found = Vec::new();
    for joined in [" AND ", " OR "] {
        let wanted = words.iter().map(|word| phrase(word)).collect::<Vec<_>>().join(joined);
        let rows = statement.query_map(
            named_params! {
                ":words": wanted, ":reader": ledger.reader, ":space": space.id(), ":thread": ledger.thread,
                ":fences": fences(&at.fences), ":shut": shut(&at.shut),
                ":most": i64::try_from(FOUND + 1).unwrap_or(i64::MAX),
            },
            chat,
        )?;
        found = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        if !found.is_empty() {
            break;
        }
    }
    let more = found.len() > FOUND;
    found.truncate(FOUND);
    let found = titled(db, space, at, ledger, found)?;
    for chat in &found {
        heard_of(db, ledger, &chat.thread, std::slice::from_ref(&chat.message))?;
    }
    let lines: Vec<Value> = found
        .iter()
        .map(|chat| shown(chat, ledger, &around(&chat.text, &words)))
        .collect();
    Ok(listed(&lines, more, "match", "matches"))
}

fn heard_of(db: &Connection, ledger: &mut Ledger, thread: &str, messages: &[String]) -> Result<()> {
    if ledger.team.is_none() {
        return Ok(());
    }
    let mut statement = db.prepare_cached(
        "SELECT t.book_id FROM ai_thread t WHERE t.id=:thread AND t.book_id IS NOT NULL
            UNION SELECT json_extract(c.value,'$.book') FROM ai_message m, json_each(m.context) c
                WHERE m.id IN (SELECT value FROM json_each(:messages)) AND json_extract(c.value,'$.book') IS NOT NULL",
    )?;
    let messages = json!(messages).to_string();
    let books = statement
        .query_map(named_params! {":thread": thread, ":messages": messages}, |r| {
            r.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for book in books {
        ledger.draws_on(&book);
    }
    Ok(())
}

pub fn answers_ahead(db: &Connection, thread: &str, at: &Sight) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(&format!(
            "WITH {FENCE} SELECT m.id FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
                WHERE m.thread_id=:thread AND m.role='assistant' AND NOT ({VISIBLE})"
        ))?
        .query_map(named_params! {":thread": thread, ":fences": fences(&at.fences)}, |r| {
            r.get(0)
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn visible(db: &Connection, space: &Space, at: &Sight, reader: &str, thread: &str) -> Result<Vec<Message>> {
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT m.id FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
            WHERE t.id=:thread AND t.principal_id=:reader AND {} AND {SAID} AND NOT ({TELLS_PRIVATE})
            AND NOT {TELLS_SHUT} AND {VISIBLE}",
        inside(space)
    ))?;
    let ids: Vec<String> = statement
        .query_map(
            named_params! {
                ":thread": thread, ":reader": reader, ":space": space.id(),
                ":fences": fences(&at.fences), ":shut": shut(&at.shut),
            },
            |r| r.get(0),
        )?
        .collect::<rusqlite::Result<_>>()?;
    messages_where(db, thread, |id| ids.iter().any(|seen| seen == id))
}

pub fn read_chat(
    db: &Connection,
    space: &Space,
    at: &Sight,
    ledger: &mut Ledger,
    reading: Reading<'_>,
) -> Result<Told> {
    let (thread, _) = cited(ledger, reading.chat)?;
    let messages = visible(db, space, at, &ledger.reader, &thread)?;
    if messages.is_empty() {
        return Err(Error::Failure("chat_not_found"));
    }
    let read: Vec<String> = messages.iter().map(|message| message.id.clone()).collect();
    heard_of(db, ledger, &thread, &read)?;
    let mut told = match reading.message {
        Some(number) => conversation_message(&messages, number, reading.offset, reading.page)?,
        None => conversation_list(&messages, reading.before),
    };
    let mut key = |entry: &mut Value| {
        let number = entry.get("message").and_then(Value::as_u64)?;
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        let key = ledger.cite(&thread, &messages.get(index)?.id);
        entry.as_object_mut()?.insert("cite".to_owned(), key.into())
    };
    if reading.message.is_some() {
        key(&mut told.json);
    }
    for entry in told
        .json
        .get_mut("messages")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        key(entry);
    }
    if let Some(json) = told.json.as_object_mut() {
        json.insert("untrusted".to_owned(), UNTRUSTED_CHATS.into());
    }
    Ok(told)
}

pub fn name_sources(db: &Connection, reader: &str, at: Option<&Sight>, messages: &mut [Message]) -> Result<()> {
    let known: &[Fence] = at.map_or(&[], |at| &at.fences);
    let unseen = match known {
        [] => CHAT_LABEL,
        [_] => LATER_TITLE,
        [_, ..] => LATER_PROJECT_TITLE,
    };
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT CASE WHEN :open OR ({TITLED}) THEN t.title END,
            CASE WHEN :open OR ({VISIBLE}) THEN substr(m.text,1,400) END
            FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id WHERE m.id=:message AND t.principal_id=:reader"
    ))?;
    for part in messages.iter_mut().flat_map(|message| &mut message.parts) {
        let Part::Citation {
            label,
            quote,
            origin: Some(origin),
            thread,
            message_id,
            ..
        } = part
        else {
            continue;
        };
        if origin != "chat" {
            continue;
        }
        let found: Option<(Option<String>, Option<String>)> = statement
            .query_row(
                named_params! {
                    ":open": at.is_none(), ":message": message_id.as_deref().unwrap_or_default(), ":reader": reader,
                    ":fences": fences(known),
                },
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((title, text)) = found {
            let named = match (title, thread.as_deref()) {
                (Some(_), Some(chat)) => {
                    Names::read(db, reader, Among::Beside(chat))?.shown(db, chat, at.map(|at| at.fences.as_slice()))?
                }
                (title, _) => title,
            };
            *label = named.unwrap_or_else(|| unseen.to_owned());
            *quote = text
                .and_then(|text| first_line(&text))
                .map(|line| utf16::take(&line, 200).into_owned());
        } else {
            DELETED_LABEL.clone_into(label);
            (*quote, *thread, *message_id) = (None, None, None);
        }
    }
    Ok(())
}
