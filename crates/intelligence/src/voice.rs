use rusqlite::Connection;
use serde_json::{Map, Value};
use wordperch_core::utf16;
use wordperch_store::{Error, Result};

use crate::providers::accounts::CODEX_NOT_FOR_YOU;
use crate::providers::codex::realtime::primitive;
use crate::{assistant, settings, usage};

pub mod session;

pub use session::{Incoming, Outgoing, Socket, Talk, deny, talk};
pub use wordperch_intelligence_api::voice::{Open, Opening};
pub use wordperch_intelligence_api::voice::{opening, passage_words, place_valid};
pub use wordperch_intelligence_api::voice::{parse};
pub use wordperch_intelligence_api::voice::{string};
use wordperch_intelligence_api::voice::{int_or_null};
use wordperch_intelligence_api::voice::{MAX_HREF};
use wordperch_intelligence_api::voice::{MAX_OFFSET};

pub const OFF: &str = "Talking with ChatGPT is off on this server. The owner can turn it on in Admin, AI and X-Ray.";
pub const UNAVAILABLE: &str = "Talking with ChatGPT isn't available on this server's version.";
pub const SIGNED_OUT: &str = "Connect ChatGPT in Settings, Your AI accounts, then try Talk again.";
pub const MODEL: &str = "ChatGPT voice";
pub const ACCOUNT: &str = "ChatGPT";

const PASSAGE_CHARS: usize = 4_000;

pub fn refusal(db: &Connection, reader: &str) -> Result<Option<(&'static str, &'static str)>> {
    if settings::codex_operator(db)?.as_deref() != Some(reader) {
        return Ok(Some(("codex_operator_only", CODEX_NOT_FOR_YOU)));
    }
    if settings::codex_voice(db)?.as_deref() != Some(reader) {
        return Ok(Some(("codex_voice_off", OFF)));
    }
    Ok(None)
}

pub fn passage<C: crate::Config>(db: &Connection, reader: &str, book: &str, href: &str, offset: i32) -> Result<String> {
    if usage::privacy(db, reader, book)?.private {
        return Err(Error::Failure("book_private"));
    }
    let edition =
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::edition_for(db, reader, book)?
            .ok_or(Error::Failure("book_not_prepared"))?;
    let passages = assistant::read_scope::<C>(db, reader, &edition, book)?.passages;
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
    fn the_first_frame_is_read_leniently_and_checked() {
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
        assert_eq!(opening(Some(listed)), Opening::Dropped);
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
