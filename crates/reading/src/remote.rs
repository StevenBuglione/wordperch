mod asked;
mod service;

pub use asked::{field_of, opens, skill};
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::numeric::Wrap;
use wordperch_core::utf16;
pub use wordperch_reading_api::remote::{Now, Report, Request};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

const LIVE_SECONDS: i64 = 20;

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

pub fn device_label(name: Option<&str>) -> Option<String> {
    let name = utf16::trim(name?);
    let fits = !name.is_empty() && utf16::utf16_len(name) <= 60 && !name.chars().any(utf16::is_iso_control);
    fits.then(|| name.to_owned())
}

fn device_name(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Option<String>> {
    if !is_uuid(device) {
        return Err(Error::Failure("display_not_found"));
    }
    let name: Option<Option<String>> = db
        .query_row_cached(
            "SELECT name FROM display_device WHERE id=? AND principal_id=? AND expires_at>?",
            params![device, principal, now],
            |row| row.get(0),
        )
        .optional()?;
    name.ok_or(Error::Failure("display_not_found"))
}

pub fn now(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Now> {
    let name = device_name(db, principal, device, now)?;
    let name = device_label(name.as_deref()).unwrap_or_else(|| "TV".to_owned());
    let row: Option<Row> = db
        .query_row_cached(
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
    let offset = offset.map(Wrap::<i32>::wrap);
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

const MODES: [&str; 5] = ["home", "pages", "focus", "listen", "film"];

fn reads(mode: &str) -> bool {
    !matches!(mode, "home" | "film")
}

pub fn book_of(db: &Connection, device: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT book_id FROM display_now WHERE device_id=?", [device], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten())
}

fn label(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in utf16::trim(text).chars() {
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
    utf16::take(&out, 200).into_owned()
}

fn valid(report: &Report) -> bool {
    let reading = reads(&report.mode);
    let long = |id: &Option<String>| id.as_deref().is_some_and(|i| utf16::utf16_len(i) > 64);
    MODES.contains(&report.mode.as_str())
        && !(reading
            && (report.book_id.is_none()
                || report.edition_id.is_none()
                || report.href.is_none()
                || report.offset.is_none()))
        && report.offset.is_none_or(|o| o >= 0)
        && report.href.as_deref().map_or(0, utf16::utf16_len) <= 1024
        && !long(&report.book_id)
        && !long(&report.edition_id)
}

pub fn told(db: &Connection, device: &str, principal: &str, report: &Report, now: i64) -> Result<()> {
    if !valid(report) {
        return Err(Error::Failure("invalid_display_request"));
    }
    let reading = reads(&report.mode);
    if reading {
        let known = db
            .query_row_cached(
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
            report.playing.filter(|_| report.mode != "home").map(i64::from),
            now
        ],
    )?;
    Ok(())
}

pub fn report(db: &Connection, device: &str, principal: &str, report: &Report, now: i64) -> Result<Vec<Request>> {
    told(db, device, principal, report, now)?;
    let waiting = asked::hold(db, device, principal, None, now)?;
    if !waiting.is_empty() {
        db.execute(
            "UPDATE display_remote_command SET taken_at=? WHERE device_id=? AND taken_at IS NULL",
            params![now, device],
        )?;
    }
    Ok(waiting)
}

pub fn hold(db: &Connection, device: &str, principal: &str, after: Option<&str>, now: i64) -> Result<Vec<Request>> {
    asked::hold(db, device, principal, after, now)
}

pub fn waiting(db: &Connection, device: &str, principal: &str, now: i64) -> Result<Vec<Request>> {
    asked::waiting(db, device, principal, now)
}

pub fn left(db: &Connection, device: &str) -> Result<()> {
    asked::left(db, device)
}

pub fn command(db: &Connection, principal: &str, device: &str, action: &str, id: &str, now: i64) -> Result<()> {
    let open = opens(action);
    if !asked::plain(action) && open.is_none() && skill(action).is_none() {
        return Err(Error::Failure("invalid_display_request"));
    }
    device_name(db, principal, device, now)?;
    let anywhere = asked::anywhere(action);
    let reading = if anywhere { "" } else { " AND mode<>'home'" };
    let reported: Option<i64> = db
        .query_row_cached(
            &format!("SELECT updated_at FROM display_now WHERE device_id=? AND principal_id=?{reading}"),
            params![device, principal],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .map(|at| at.unwrap_or(0));
    if reported.is_none_or(|at| now - at > LIVE_SECONDS) {
        return Err(Error::Failure(if anywhere {
            "display_not_on"
        } else {
            "display_not_reading"
        }));
    }
    asked::retyped(db, device, action)?;
    db.execute(
        "INSERT INTO display_remote_command(id, device_id, principal_id, action, created_at) VALUES(?,?,?,?,?)",
        params![id, device, principal, action, now],
    )?;
    Ok(())
}

pub fn passage(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<Option<(String, i32, i32)>> {
    let text: Option<String> = db
        .query_row_cached(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text.and_then(|text| passage_in(&text.encode_utf16().collect::<Vec<u16>>(), offset)))
}

fn whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}

fn high(unit: u16) -> bool {
    (0xD800..=0xDBFF).contains(&unit)
}

fn low(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

fn valid_offsets(text: &[u16], start: usize, end: usize) -> bool {
    let boundary = |at: usize| {
        at == 0
            || at == text.len()
            || !(at
                .checked_sub(1)
                .and_then(|before| text.get(before))
                .is_some_and(|&u| high(u))
                && text.get(at).is_some_and(|&u| low(u)))
    };
    start <= text.len() && (start..=text.len()).contains(&end) && boundary(start) && boundary(end)
}

fn utf16_text(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or('?'))
        .collect()
}

fn sentence_from(text: &[u16], at: usize) -> usize {
    const FURTHEST: usize = 240;
    let ends = |unit: &u16| char::from_u32(u32::from(*unit)).is_some_and(|c| ".!?…".contains(c));
    let closes = |unit: &u16| char::from_u32(u32::from(*unit)).is_some_and(|c| "”’\"')".contains(c));
    let low = at.saturating_sub(FURTHEST);
    let mut begun = at;
    while begun > low {
        let before = text.get(..begun).unwrap_or_default();
        if before.last() == Some(&u16::from(b'\n')) {
            return begun;
        }
        let spaces = before.iter().rev().take_while(|&&unit| whitespace(unit)).count();
        let said = before.get(..before.len() - spaces).unwrap_or_default();
        if spaces > 0 && said.iter().rev().find(|unit| !closes(unit)).is_some_and(ends) {
            return begun;
        }
        begun -= 1;
    }
    at
}

fn passage_in(text: &[u16], offset: i32) -> Option<(String, i32, i32)> {
    let length = text.len();
    let mut start = usize::try_from(offset.clamp(0, length.wrap())).unwrap_or(0);
    while text.get(start).is_some_and(|&u| whitespace(u)) {
        start += 1;
    }
    if start >= length {
        return None;
    }
    start = sentence_from(text, start);
    let mut end = length.min(start + 400);
    if end < length
        && let Some(space) = text
            .get(..=end)
            .and_then(|head| head.iter().rposition(|&u| u == u16::from(b' ')))
        && space > start + 80
    {
        end = space;
    }
    let paragraph = text
        .get(start..)
        .unwrap_or_default()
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
    let slice = text.get(start..end)?;
    let first = slice.iter().position(|&u| !whitespace(u));
    let last = slice.iter().rposition(|&u| !whitespace(u));
    let (Some(first), Some(last)) = (first, last) else {
        return None;
    };
    let shown = utf16_text(slice.get(first..=last)?);
    Some((shown, start.wrap(), (start + last + 1).wrap()))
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
    fn a_passage_starts_with_its_sentence() {
        let text = "“Why?” The lamps came on. The water held each light, let it all go.\n\nThey walked on";
        let from = |offset| passage_in(&units(text), offset).unwrap();
        assert_eq!(
            from(36),
            ("The water held each light, let it all go.".to_owned(), 26, 67)
        );
        assert_eq!(from(26).1, 26);
        assert_eq!(from(12).1, 7);
        assert!(from(70).0.starts_with("They walked"));
        let endless = "word ".repeat(120);
        assert_eq!(passage_in(&units(&endless), 500).unwrap().1, 500, "no sentence is near");
    }

    #[test]
    fn a_surrogate_pair_is_never_cut() {
        let text = format!("{}😀{}", "a".repeat(399), "b".repeat(10));
        let (shown, _, end) = passage_in(&units(&text), 0).unwrap();
        assert_eq!((utf16::utf16_len(&shown), end), (399, 399));
    }

    #[test]
    fn a_report_s_titles_are_tidied() {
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
        assert!(valid(&Report {
            mode: "film".into(),
            ..Report::default()
        }));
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
    }

    #[test]
    fn labels_and_ids_are_checked() {
        assert_eq!(device_label(Some("  Living room ")).as_deref(), Some("Living room"));
        assert_eq!(device_label(Some(" ")), None);
        assert_eq!(device_label(Some(&"x".repeat(61))), None);
        assert!(is_uuid("0a1b2c3d-0000-4000-8000-00000000000f"));
        assert!(!is_uuid("0A1B2C3D-0000-4000-8000-00000000000F"));
    }
}
