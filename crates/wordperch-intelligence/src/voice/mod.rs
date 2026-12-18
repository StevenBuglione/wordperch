//! Talk (#170, M8 slice 8, Kotlin `providers/VoiceRoutes.kt` and `Library.voicePassage`): the operator's ChatGPT voice
//! through Codex App Server, about one passage the reader has already read. Who may talk ([`refusal`]), the session's
//! opening frame ([`opening`]), the passage taken from the server's own copy of the book ([`passage`]), and the
//! session itself, its task and its receipt ([`session`]).
//!
//! Nothing is recorded: audio passes through in memory. The reader's history keeps one receipt with its start and
//! end, and Activity shows the session as a Talk task whose Stop ends it.

use rusqlite::Connection;
use serde_json::{Map, Value};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_library::notes;

use crate::providers::accounts::CODEX_NOT_FOR_YOU;
use crate::providers::codex::realtime::primitive;
use crate::{assistant, settings, usage};

pub mod session;

pub use session::{Incoming, Outgoing, Socket, Talk, deny, talk};

pub const OFF: &str = "Talking with ChatGPT is off on this server. The owner can turn it on in Admin, AI and X-Ray.";
pub const UNAVAILABLE: &str = "Talking with ChatGPT isn't available on this server's version.";
pub const SIGNED_OUT: &str = "Connect ChatGPT in Settings, Your AI accounts, then try Talk again.";
/// What the reader's history names a voice session.
pub const MODEL: &str = "ChatGPT voice";
/// What the session is called before it opens: the account it talks through.
pub const ACCOUNT: &str = "ChatGPT";

/// The most of the passage the voice is given, in UTF-16 units (`VOICE_PASSAGE_CHARS`).
const PASSAGE_CHARS: usize = 4_000;
/// The passage's place: a section's `href` and an offset in it (`voicePassage`'s checks).
const MAX_HREF: usize = 512;
const MAX_OFFSET: i32 = 50_000_000;

/// Why `reader` can't talk now, as a code and the words to show; `None` when they can (`CodexVoice.refusal`). Only
/// the reader who operates the server, and only while the owner has both the plan and its voice on, read each time.
pub fn refusal(db: &Connection, reader: &str) -> Result<Option<(&'static str, &'static str)>> {
    if settings::codex_operator(db)?.as_deref() != Some(reader) {
        return Ok(Some(("codex_operator_only", CODEX_NOT_FOR_YOU)));
    }
    if settings::codex_voice(db)?.as_deref() != Some(reader) {
        return Ok(Some(("codex_voice_off", OFF)));
    }
    Ok(None)
}

/// The words for a passage the fence refused (`VoiceSocket.WORDS`).
pub fn passage_words(code: &str) -> &'static str {
    match code {
        "book_private" => "You keep this book private from AI. Change that in the book's AI settings to talk about it.",
        "passage_out_of_reach" => "Talk covers only what you've read so far. Go to the passage and try again.",
        "book_not_prepared" => "This book isn't ready yet. Open it once, then try Talk again.",
        _ => "This passage can't be talked about here.",
    }
}

/// The session's first frame, `{"type":"open","bookId","href","offset","replies"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub book: String,
    pub href: String,
    pub offset: i32,
    /// Whether the voice's speech is sent, not only its words (`replies` other than `text`).
    pub spoken: bool,
}

/// What the first frame asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    Open(Open),
    /// Refused with a code and the words to show.
    Denied(&'static str, &'static str),
    /// A frame Kotlin's handler threw on (an `offset` that is an object or a list): the connection ends without a
    /// close, as it did there.
    Kotlin,
}

/// Reads the first frame: `None` when it was not text.
pub fn opening(frame: Option<&str>) -> Opening {
    let first = "Open the session with the passage first.";
    let Some(open) = frame.and_then(parse) else {
        return Opening::Denied("invalid_question", first);
    };
    if string(&open, "type").as_deref() != Some("open") {
        return Opening::Denied("invalid_question", first);
    }
    let Some(book) = string(&open, "bookId").filter(|b| (1..=128).contains(&kotlin::utf16_len(b))) else {
        return Opening::Denied("invalid_question", "No book");
    };
    let offset = match open.get("offset") {
        None => -1,
        Some(Value::Object(_) | Value::Array(_)) => return Opening::Kotlin,
        Some(value) => primitive(Some(value)).and_then(|v| int_or_null(&v)).unwrap_or(-1),
    };
    Opening::Open(Open {
        book,
        href: string(&open, "href").unwrap_or_default(),
        offset,
        spoken: string(&open, "replies").as_deref() != Some("text"),
    })
}

/// A text frame as a JSON object, or `None` (`parse`).
pub fn parse(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

/// `string(name)`: a field's primitive content, `None` for null, an object, a list or no field.
pub fn string(object: &Map<String, Value>, name: &str) -> Option<String> {
    primitive(object.get(name))
}

/// `JsonPrimitive.intOrNull`: a whole number in `Int`'s range.
fn int_or_null(content: &str) -> Option<i32> {
    let digits = content.strip_prefix('-').unwrap_or(content);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    content.parse::<i64>().ok().and_then(|n| i32::try_from(n).ok())
}

/// `voicePassage`'s first check, before the book is opened.
pub fn place_valid(href: &str, offset: i32) -> bool {
    (1..=MAX_HREF).contains(&kotlin::utf16_len(href)) && (0..=MAX_OFFSET).contains(&offset)
}

/// The passage Talk is about (`voicePassage` once the book opened): the passage at `href` and `offset` with up to two
/// before it, all within what the reader has read, from the edition they read. A book they keep private from AI, a
/// book with no edition yet, or a place past their reach is refused.
pub fn passage(db: &Connection, reader: &str, book: &str, href: &str, offset: i32) -> Result<String> {
    if usage::privacy(db, reader, book)?.private {
        return Err(Error::Failure("book_private"));
    }
    let edition = notes::edition_for(db, reader, book)?.ok_or(Error::Failure("book_not_prepared"))?;
    let passages = assistant::read_scope(db, reader, &edition, book)?.passages;
    let at = passages
        .iter()
        .position(|p| p.href == href && offset >= p.start && offset < p.end.max(p.start + 1))
        .ok_or(Error::Failure("passage_out_of_reach"))?;
    let mut joined: Vec<u16> = Vec::new();
    for (i, p) in passages[at.saturating_sub(2)..=at].iter().enumerate() {
        if i > 0 {
            joined.extend("\n\n".encode_utf16());
        }
        joined.extend_from_slice(&p.text);
    }
    let kept = &joined[joined.len().saturating_sub(PASSAGE_CHARS)..];
    // A pair cut in half leaves half a character, which the JVM writes out as `?`.
    Ok(char::decode_utf16(kept.iter().copied())
        .map(|c| c.unwrap_or('?'))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(book: &str) -> Opening {
        Opening::Open(Open {
            book: book.into(),
            href: "c1.xhtml".into(),
            offset: 12,
            spoken: true,
        })
    }

    #[test]
    fn the_first_frame_is_read_as_kotlin_reads_it() {
        let first = r#"{"type":"open","bookId":"b1","href":"c1.xhtml","offset":12}"#;
        assert_eq!(opening(Some(first)), open("b1"));
        let quoted = r#"{"type":"open","bookId":7,"href":"c1.xhtml","offset":"12","replies":"spoken"}"#;
        assert_eq!(opening(Some(quoted)), open("7"));
        assert!(matches!(opening(None), Opening::Denied("invalid_question", _)));
        assert!(matches!(opening(Some("[1]")), Opening::Denied("invalid_question", _)));
        assert!(matches!(
            opening(Some(r#"{"type":"listen"}"#)),
            Opening::Denied("invalid_question", _)
        ));
        assert_eq!(
            opening(Some(r#"{"type":"open"}"#)),
            Opening::Denied("invalid_question", "No book")
        );
        let long = format!(r#"{{"type":"open","bookId":"{}"}}"#, "b".repeat(129));
        assert_eq!(opening(Some(&long)), Opening::Denied("invalid_question", "No book"));
        let listed = r#"{"type":"open","bookId":"b1","offset":[1]}"#;
        assert_eq!(opening(Some(listed)), Opening::Kotlin);
        let Opening::Open(text) = opening(Some(r#"{"type":"open","bookId":"b1","offset":1.5,"replies":"text"}"#))
        else {
            panic!("opens")
        };
        assert_eq!((text.offset, text.spoken, text.href.as_str()), (-1, false, ""));
    }

    #[test]
    fn whole_numbers_in_range_only() {
        assert_eq!(int_or_null("0"), Some(0));
        assert_eq!(int_or_null("-3"), Some(-3));
        assert_eq!(int_or_null("2147483648"), None);
        assert_eq!(int_or_null("1e3"), None);
        assert_eq!(int_or_null("null"), None);
        assert!(place_valid("a", 0) && place_valid("a", 50_000_000));
        assert!(!place_valid("", 0) && !place_valid("a", -1) && !place_valid(&"a".repeat(513), 0));
    }
}
