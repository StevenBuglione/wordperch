//! The phone as the TV's remote (Kotlin `display/DisplayRemote.kt`): what one of the reader's TVs shows, with the
//! passage on its screen; the TV's reports of what it shows; and the phone's requests (pause, play, a page turn, a
//! book to open), which the TV takes with its next report.
//!
//! The TV's report and the waiting requests are rows (`display_now`, `display_remote_command`); whether a TV is live
//! and whether a request has lapsed are read from their times. Neither server keeps any of it in memory.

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

/// `device`: the name of TV `device` of `principal`; 404 `display_not_found` when it isn't theirs or has expired.
fn device_name(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Option<String>> {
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
    name.ok_or(Error::Failure("display_not_found"))
}

/// What TV `device` of `principal` shows now; 404 `display_not_found` when it isn't theirs or has expired.
pub fn now(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Now> {
    let name = device_name(db, principal, device, now)?;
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

/// A request the TV hasn't taken in this long is dropped, so a TV turned on later doesn't jump.
const COMMAND_SECONDS: i64 = 30;
/// What a TV may be showing: Home, the page, Focus or Listen.
const MODES: [&str; 4] = ["home", "pages", "focus", "listen"];
/// What the phone may ask of a TV that is reading.
const ACTIONS: [&str; 4] = ["pause", "play", "next", "previous"];

/// What the TV says it shows (`DisplayNowInput`).
#[derive(Debug, Default, Clone)]
pub struct Report {
    pub mode: String,
    pub book_id: Option<String>,
    pub edition_id: Option<String>,
    pub title: Option<String>,
    pub chapter: Option<String>,
    pub href: Option<String>,
    pub offset: Option<i32>,
    pub playing: Option<bool>,
}

/// A request of the phone's (`RemoteCommand`).
#[derive(Debug, Serialize)]
pub struct Request {
    pub id: String,
    pub action: String,
}

/// `bookOf`: the book the TV last said it shows.
pub fn book_of(db: &Connection, device: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT book_id FROM display_now WHERE device_id=?", [device], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten())
}

/// `deviceLabelOrTitle`: a title or chapter as the TV sends it, trimmed, its ASCII whitespace runs made one space
/// (Java's `\s`), and at most 200 UTF-16 units.
fn label(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in kotlin::trim(text).chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            space = true;
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    if space {
        out.push(' ');
    }
    kotlin::take(&out, 200).into_owned()
}

/// Whether a report holds together (`report`'s first check): a known mode, and while reading, the book, edition,
/// section and place.
fn valid(report: &Report) -> bool {
    let reading = report.mode != "home";
    let long = |id: &Option<String>| id.as_deref().is_some_and(|i| kotlin::utf16_len(i) > 64);
    MODES.contains(&report.mode.as_str())
        && !(reading
            && (report.book_id.is_none()
                || report.edition_id.is_none()
                || report.href.is_none()
                || report.offset.is_none()))
        && report.offset.is_none_or(|o| o >= 0)
        && report.href.as_deref().map_or(0, kotlin::utf16_len) <= 1024
        && !long(&report.book_id)
        && !long(&report.edition_id)
}

/// `report`: keeps what TV `device` shows and hands it the phone's requests it hasn't taken, oldest first, each once.
/// 422 `invalid_display_request` for a report that doesn't hold together, `invalid_anchor` for a place the edition
/// lacks.
pub fn report(db: &Connection, device: &str, principal: &str, report: &Report, now: i64) -> Result<Vec<Request>> {
    if !valid(report) {
        return Err(Error::Failure("invalid_display_request"));
    }
    let reading = report.mode != "home";
    if reading {
        // The place must be in the book the TV names, as the reader's own places are.
        let known = db
            .query_row(
                "SELECT 1 FROM reading_resource WHERE edition_id=? AND href=?",
                params![report.edition_id, report.href],
                |_| Ok(()),
            )
            .optional()?;
        if known.is_none() {
            return Err(Error::Failure("invalid_anchor"));
        }
    }
    db.execute(
        "INSERT INTO display_now(device_id, principal_id, book_id, edition_id, title, chapter, href, utf16_offset, mode, playing, updated_at)
         VALUES(?,?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT(device_id) DO UPDATE SET principal_id=excluded.principal_id, book_id=excluded.book_id, edition_id=excluded.edition_id,
           title=excluded.title, chapter=excluded.chapter, href=excluded.href, utf16_offset=excluded.utf16_offset, mode=excluded.mode,
           playing=excluded.playing, updated_at=excluded.updated_at",
        params![
            device,
            principal,
            report.book_id.as_deref().filter(|_| reading),
            report.edition_id.as_deref().filter(|_| reading),
            report.title.as_deref().filter(|_| reading).map(label),
            report.chapter.as_deref().filter(|_| reading).map(label),
            report.href.as_deref().filter(|_| reading),
            report.offset.filter(|_| reading),
            report.mode,
            report.playing.filter(|_| reading).map(i64::from),
            now
        ],
    )?;
    db.execute(
        "DELETE FROM display_remote_command WHERE device_id=? AND (taken_at IS NOT NULL OR created_at<?)",
        params![device, now - COMMAND_SECONDS],
    )?;
    let waiting: Vec<Request> = db
        .prepare(
            "SELECT id, action FROM display_remote_command WHERE device_id=? AND principal_id=? ORDER BY created_at, rowid",
        )?
        .query_map(params![device, principal], |r| {
            Ok(Request {
                id: r.get(0)?,
                action: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    if !waiting.is_empty() {
        db.execute(
            "UPDATE display_remote_command SET taken_at=? WHERE device_id=? AND taken_at IS NULL",
            params![now, device],
        )?;
    }
    Ok(waiting)
}

/// `opens`: the book an `open:<book>` request names; the caller checks the reader may open it.
pub fn opens(action: &str) -> Option<&str> {
    action.strip_prefix("open:").filter(|book| is_uuid(book))
}

/// `command`: the phone asks TV `device` to pause, play, turn a page or open a book, under the new request `id`.
/// 422 `invalid_display_request` for another action, 404 `display_not_found`, and 409 `display_not_on` (a book for a
/// TV that hasn't reported lately) or `display_not_reading` (the rest, for a TV that isn't reading).
pub fn command(db: &Connection, principal: &str, device: &str, action: &str, id: &str, now: i64) -> Result<()> {
    let open = opens(action);
    if !ACTIONS.contains(&action) && open.is_none() {
        return Err(Error::Failure("invalid_display_request"));
    }
    device_name(db, principal, device, now)?;
    // A book can be opened on a TV that is on, Home included; pausing needs one that is reading.
    let reading = if open.is_some() { "" } else { " AND mode<>'home'" };
    let reported: Option<i64> = db
        .query_row(
            &format!("SELECT updated_at FROM display_now WHERE device_id=? AND principal_id=?{reading}"),
            params![device, principal],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .map(|at| at.unwrap_or(0));
    if reported.is_none_or(|at| now - at > LIVE_SECONDS) {
        // Nothing to pause on a TV that is off or on Home: say so rather than leave a request to fire later.
        return Err(Error::Failure(if open.is_some() {
            "display_not_on"
        } else {
            "display_not_reading"
        }));
    }
    db.execute(
        "INSERT INTO display_remote_command(id, device_id, principal_id, action, created_at) VALUES(?,?,?,?,?)",
        params![id, device, principal, action, now],
    )?;
    Ok(())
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
    fn a_report_s_titles_are_tidied_as_kotlin_tidies_them() {
        assert_eq!(label("  The \t\n Lantern  "), "The Lantern");
        assert_eq!(label("A\u{A0}\u{A0}B"), "A\u{A0}\u{A0}B");
        assert_eq!(label(&"x".repeat(250)), "x".repeat(200));
        assert_eq!(
            label(&format!("{}😀", "x".repeat(199))),
            format!("{}?", "x".repeat(199))
        );
    }

    #[test]
    fn a_report_holds_together_or_is_refused() {
        let home = Report {
            mode: "home".into(),
            ..Report::default()
        };
        assert!(valid(&home));
        let reading = Report {
            mode: "pages".into(),
            book_id: Some("b".into()),
            edition_id: Some("e".into()),
            href: Some("c.xhtml".into()),
            offset: Some(0),
            ..Report::default()
        };
        assert!(valid(&reading));
        assert!(!valid(&Report {
            offset: None,
            ..reading.clone()
        }));
        assert!(!valid(&Report {
            offset: Some(-1),
            ..reading.clone()
        }));
        assert!(!valid(&Report {
            mode: "skim".into(),
            ..reading.clone()
        }));
        assert!(!valid(&Report {
            book_id: Some("b".repeat(65)),
            ..reading.clone()
        }));
        assert!(!valid(&Report {
            href: Some("h".repeat(1025)),
            ..reading.clone()
        }));
        assert_eq!(
            opens("open:0a1b2c3d-0000-4000-8000-00000000000f"),
            Some("0a1b2c3d-0000-4000-8000-00000000000f")
        );
        assert_eq!(opens("open:nope"), None);
        assert_eq!(opens("pause"), None);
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
