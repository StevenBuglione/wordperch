use serde_json::{Map, Value};
use wordperch_core::utf16;
use wordperch_voice_api::Unmet;

use super::book::Book;
use super::draw::UNREADABLE;
use super::words::words;

const UNSEEN: &str = "From WordPerch, not the reader: they can't see that";
const PAST: &str = "Take it that something in it hasn't come up yet for the reader. That says nothing about whether it's in \
the book. Don't say it and don't hint at it.";
const QUIETLY: &str = "Don't mention that it's missing.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::voice) struct Refused {
    pub(in crate::voice) call: String,
    pub(in crate::voice) asks: bool,
    pub(in crate::voice) words: String,
}

fn ahead(book: &Book, key: &str, value: &Value) -> bool {
    match value {
        Value::String(text) if utf16::trim(text).is_empty() => false,
        Value::String(text) => match key {
            "quote" | "echo" | "quotes" => book.find(&words(text)).is_none(),
            "names" => book.known_name(text).is_none(),
            _ => book.stranger(text).is_some(),
        },
        Value::Array(all) => all.iter().any(|one| ahead(book, key, one)),
        Value::Object(fields) => fields
            .iter()
            .any(|(key, one)| book.stranger(key).is_some() || ahead(book, key, one)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

fn safe(book: Option<&Book>, fields: Option<&Map<String, Value>>, unmet: &Unmet) -> bool {
    let (Some(book), Some(fields)) = (book, fields) else {
        return false;
    };
    let past = matches!(unmet.reason, "past_the_readers_place" | "quote_not_found");
    !past && !fields.iter().any(|(key, value)| ahead(book, key, value))
}

pub(super) fn refused(
    book: Option<&Book>,
    (call, tool): (&str, &str),
    fields: Option<&Map<String, Value>>,
    unmet: &Unmet,
) -> Refused {
    let what = if tool == "ask" { "question" } else { "picture" };
    let text = fields.and_then(|fields| fields.get("text")).and_then(Value::as_str);
    let asking = tool == "ask" && text.is_some_and(|text| !utf16::trim(text).is_empty());
    let safe = safe(book, fields, unmet);
    let why = if unmet.words.starts_with(UNREADABLE) {
        format!("{UNREADABLE}.")
    } else {
        unmet.words.clone()
    };
    let words = match (safe, tool) {
        (false, "ask") => {
            format!("{UNSEEN} {what}. {PAST} Ask something else from what they've read, or carry on. {QUIETLY}")
        }
        (false, _) => format!("{UNSEEN} {what}. {PAST} Carry on with what they've read. {QUIETLY}"),
        (true, "ask") if asking => {
            format!("{UNSEEN} {what}. {why} Ask it aloud now instead, in a few words. {QUIETLY}")
        }
        (true, "ask") => format!("{UNSEEN} {what}. {why} Carry on without it. {QUIETLY}"),
        (true, _) => format!("{UNSEEN} {what}. {why} If it still helps, say it aloud instead. {QUIETLY}"),
    };
    Refused {
        call: call.to_owned(),
        asks: safe && asking,
        words,
    }
}
