//! The phone as the TV's remote (Kotlin `display/DisplayRemote.kt` `now` and `passage`): what one of the reader's
//! TVs shows, with the passage on its screen.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

/// A TV that hasn't reported for this long isn't showing anything the phone can act on.
const LIVE_SECONDS: i64 = 20;

/// One of the reader's TVs as the phone's remote sees it (Kotlin `RemoteNow`, every field written).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    pub device_id: String,
    pub device: String,
    pub live: bool,
    pub mode: Option<String>,
    pub book_id: Option<String>,
    pub title: Option<String>,
    pub chapter: Option<String>,
    pub href: Option<String>,
    pub offset: Option<i32>,
    pub playing: Option<bool>,
    pub passage: Option<String>,
    pub passage_start: Option<i32>,
    pub passage_end: Option<i32>,
    pub updated_at: Option<i64>,
}

/// A `display_now` row: mode, book, edition, title, chapter, href, offset, playing and when it was reported.
type Row = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    i64,
);

/// Kotlin's `uuidFormat`: a lower-case UUID.
pub fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

/// Kotlin's `deviceLabel`: the name trimmed, when it is 1 to 60 characters without control characters.
pub fn device_label(name: Option<&str>) -> Option<String> {
    let name = kotlin::trim(name?);
    let fits = !name.is_empty() && kotlin::utf16_len(name) <= 60 && !name.chars().any(kotlin::is_iso_control);
    fits.then(|| name.to_owned())
}

/// What TV `device` of `principal` shows now; 404 `display_not_found` when it isn't theirs or has expired.
pub fn now(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Now> {
    if !is_uuid(device) {
        return Err(Error::Failure("display_not_found"));
    }
    let name: Option<Option<String>> = db
        .query_row(
            "SELECT name FROM display_device WHERE id=? AND principal_id=? AND expires_at>?",
            params![device, principal, now],
            |row| row.get(0),
        )
        .optional()?;
    let Some(name) = name else {
        return Err(Error::Failure("display_not_found"));
    };
    let name = device_label(name.as_deref()).unwrap_or_else(|| "TV".to_owned());
    let row: Option<Row> = db
        .query_row(
            "SELECT mode, book_id, edition_id, title, chapter, href, utf16_offset, playing, updated_at FROM display_now
             WHERE device_id=? AND principal_id=?",
            params![device, principal],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get::<_, Option<i64>>(8)?.unwrap_or(0),
                ))
            },
        )
        .optional()?;
    let Some((mode, book_id, edition, title, chapter, href, offset, playing, at)) = row else {
        return Ok(Now {
            device_id: device.to_owned(),
            device: name,
            live: false,
            mode: None,
            book_id: None,
            title: None,
            chapter: None,
            href: None,
            offset: None,
            playing: None,
            passage: None,
            passage_start: None,
            passage_end: None,
            updated_at: None,
        });
    };
    // JDBC's `getInt` keeps the low 32 bits.
    #[expect(clippy::cast_possible_truncation, reason = "Kotlin reads the column as an Int")]
    let offset = offset.map(|o| o as i32);
    let passage = match (&edition, &href, offset) {
        (Some(edition), Some(href), Some(offset)) => passage(db, edition, href, offset)?,
        _ => None,
    };
    Ok(Now {
        device_id: device.to_owned(),
        device: name,
        live: now - at <= LIVE_SECONDS,
        mode,
        book_id,
        title,
        chapter,
        href,
        offset,
        playing: playing.map(|p| p == 1),
        passage: passage.as_ref().map(|p| p.0.clone()),
        passage_start: passage.as_ref().map(|p| p.1),
        passage_end: passage.as_ref().map(|p| p.2),
        updated_at: Some(at),
    })
}

/// The paragraph on the TV's screen from its place: up to about 400 characters, ending at a word. Offsets are
/// UTF-16 code units, as Kotlin's.
pub fn passage(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<Option<(String, i32, i32)>> {
    let text: Option<String> = db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text.and_then(|text| passage_in(&text.encode_utf16().collect::<Vec<u16>>(), offset)))
}

fn whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace)
}

fn high(unit: u16) -> bool {
    (0xD800..=0xDBFF).contains(&unit)
}

fn low(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

/// `validOffsets`: both ends inside the text, in order, and neither between a surrogate pair's halves.
fn valid_offsets(text: &[u16], start: usize, end: usize) -> bool {
    let boundary = |at: usize| at == 0 || at == text.len() || !(high(text[at - 1]) && low(text[at]));
    start <= text.len() && (start..=text.len()).contains(&end) && boundary(start) && boundary(end)
}

/// UTF-16 text as the JVM writes it out as UTF-8: a lone surrogate becomes `?`.
fn utf16_text(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or('?'))
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Kotlin's Int offsets into a text shorter than 2^31 units"
)]
fn passage_in(text: &[u16], offset: i32) -> Option<(String, i32, i32)> {
    let length = text.len();
    let mut start = offset.clamp(0, length as i32) as usize;
    while start < length && whitespace(text[start]) {
        start += 1;
    }
    if start >= length {
        return None;
    }
    let mut end = length.min(start + 400);
    if end < length
        && let Some(space) = text[..=end].iter().rposition(|&u| u == u16::from(b' '))
        && space > start + 80
    {
        end = space;
    }
    let paragraph = text[start..]
        .windows(2)
        .position(|w| w == [u16::from(b'\n'), u16::from(b'\n')])
        .map(|at| at + start);
    if let Some(at) = paragraph
        && (start + 40..end).contains(&at)
    {
        end = at;
    }
    if !valid_offsets(text, start, end) {
        end -= 1;
    }
    let slice = &text[start..end];
    let first = slice.iter().position(|&u| !whitespace(u));
    let last = slice.iter().rposition(|&u| !whitespace(u));
    let (Some(first), Some(last)) = (first, last) else {
        return None;
    };
    let shown = utf16_text(&slice[first..=last]);
    Some((shown, start as i32, (start + last + 1) as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_short_text_is_shown_whole_from_its_first_word() {
        let (shown, start, end) = passage_in(&units("  The lantern glowed.  "), 0).unwrap();
        assert_eq!((shown.as_str(), start, end), ("The lantern glowed.", 2, 21));
        assert!(passage_in(&units("   "), 0).is_none());
        assert!(passage_in(&units("abc"), 9).is_none());
    }

    #[test]
    fn a_long_text_ends_at_a_word_or_a_paragraph() {
        let words = "word ".repeat(120);
        let (shown, start, end) = passage_in(&units(&words), 0).unwrap();
        assert_eq!(start, 0);
        assert_eq!(end, 399);
        assert_eq!(shown.len(), 399);
        let text = format!("{}\n\n{}", "a".repeat(50), "b".repeat(500));
        let (shown, _, end) = passage_in(&units(&text), 0).unwrap();
        assert_eq!((shown.len(), end), (50, 50));
    }

    #[test]
    fn a_surrogate_pair_is_never_cut() {
        let text = format!("{}😀{}", "a".repeat(399), "b".repeat(10));
        let (shown, _, end) = passage_in(&units(&text), 0).unwrap();
        assert_eq!((kotlin::utf16_len(&shown), end), (399, 399));
    }

    #[test]
    fn labels_and_ids_follow_kotlin() {
        assert_eq!(device_label(Some("  Living room ")).as_deref(), Some("Living room"));
        assert_eq!(device_label(Some(" ")), None);
        assert_eq!(device_label(Some(&"x".repeat(61))), None);
        assert!(is_uuid("0a1b2c3d-0000-4000-8000-00000000000f"));
        assert!(!is_uuid("0A1B2C3D-0000-4000-8000-00000000000F"));
    }
}
