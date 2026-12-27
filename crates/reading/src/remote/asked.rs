use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::utf16;
use wordperch_store::{CachedReads as _, Result};

use super::{Request, is_uuid};

const PLAIN: [&str; 4] = ["pause", "play", "next", "previous"];
const TURNS: [&str; 5] = ["next", "previous", "back", "forward", "settle"];
const WAYS: [&str; 3] = ["pages", "focus", "listen"];
const GOES_ON: &str = "listen:on";
const KEYS: [&str; 8] = ["up", "down", "left", "right", "ok", "hold", "back", "home"];
const TURN_SECONDS: i64 = 3;
const CHANGE_SECONDS: i64 = 10;
pub(super) const OPEN_SECONDS: i64 = 30;
const LONGEST_TEXT: usize = 2_000;
const LONGEST_HREF: usize = 1_024;

pub(super) fn plain(action: &str) -> bool {
    PLAIN.contains(&action)
}

pub fn opens(action: &str) -> Option<&str> {
    let rest = action.strip_prefix("open:")?;
    let (book, way) = rest
        .split_once(':')
        .map_or((rest, None), |(book, way)| (book, Some(way)));
    (is_uuid(book) && way.is_none_or(|way| way == GOES_ON || WAYS.contains(&way))).then_some(book)
}

fn number(text: &str, range: std::ops::RangeInclusive<u32>) -> bool {
    let digits = (1..=9).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    digits && text.parse().is_ok_and(|n| range.contains(&n))
}

fn marked(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn field(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn field_of(action: &str) -> Option<&str> {
    let (word, rest) = action.split_once(':')?;
    match word {
        "submit" => Some(rest),
        "text" => rest.split_once(':').map(|(id, _)| id),
        _ => None,
    }
}

pub fn skill(action: &str) -> Option<&'static str> {
    let (word, rest) = action
        .split_once(':')
        .map_or((action, None), |(word, rest)| (word, Some(rest)));
    match (word, rest) {
        ("back", None) => Some("back"),
        ("forward", None) => Some("forward"),
        ("bookmark", Some(kept)) => matches!(kept, "on" | "off").then_some("bookmark"),
        ("settle", None) => Some("settle"),
        ("speed", Some(speed)) => number(speed, 1..=5_000).then_some("speed"),
        ("mode", Some(way)) => WAYS.contains(&way).then_some("mode"),
        ("chapter", Some(section)) => number(section, 0..=100_000).then_some("chapter"),
        ("size", Some(step)) => matches!(step, "up" | "down").then_some("size"),
        ("submit", Some(id)) => field(id).then_some("text"),
        ("show", Some(thread)) => marked(thread).then_some("show"),
        ("hear", Some(on)) => matches!(on, "on" | "off").then_some("show"),
        ("key", Some(key)) => KEYS.contains(&key).then_some("key"),
        ("card", Some(card)) => (1..=LONGEST_TEXT).contains(&utf16::utf16_len(card)).then_some("card"),
        ("uncard", None) => Some("uncard"),
        ("watch", Some(film)) => marked(film).then_some("watch"),
        ("seek", Some(seconds)) => number(seconds, 0..=1_000_000).then_some("seek"),
        ("sound" | "subtitles", Some(track)) => field(track).then_some("tracks"),
        ("took", Some(id)) => field(id).then_some("handoff"),
        ("place", Some(place)) => place
            .split_once(':')
            .is_some_and(|(offset, href)| {
                number(offset, 0..=999_999_999) && (1..=LONGEST_HREF).contains(&utf16::utf16_len(href))
            })
            .then_some("place"),
        ("text", Some(typed)) => typed
            .split_once(':')
            .is_some_and(|(id, text)| field(id) && utf16::utf16_len(text) <= LONGEST_TEXT)
            .then_some("text"),
        ("open", Some(rest)) => match rest.split_once(':') {
            Some((_, GOES_ON)) => opens(action).map(|_| "goes-on"),
            Some(_) => opens(action).map(|_| "open"),
            None => None,
        },
        _ => None,
    }
}

pub(super) fn anywhere(action: &str) -> bool {
    opens(action).is_some() || matches!(skill(action), Some("text" | "show" | "key" | "handoff" | "watch"))
}

fn keeps(action: &str) -> i64 {
    if TURNS.contains(&action) || action.starts_with("key:") {
        TURN_SECONDS
    } else if opens(action).is_some() || action.starts_with("watch:") {
        OPEN_SECONDS
    } else {
        CHANGE_SECONDS
    }
}

pub(super) fn waiting(db: &Connection, device: &str, principal: &str, now: i64) -> Result<Vec<Request>> {
    let rows = db
        .prepare_cached(
            "SELECT id, action, created_at FROM display_remote_command WHERE device_id=? AND principal_id=?
             AND taken_at IS NULL ORDER BY created_at, rowid",
        )?
        .query_map(params![device, principal], |r| {
            let request = Request {
                id: r.get(0)?,
                action: r.get(1)?,
            };
            Ok((request, r.get::<_, i64>(2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter(|(request, asked)| now - asked <= keeps(&request.action))
        .map(|(request, _)| request)
        .collect())
}

pub(super) fn hold(
    db: &Connection,
    device: &str,
    principal: &str,
    after: Option<&str>,
    now: i64,
) -> Result<Vec<Request>> {
    if let Some(after) = after {
        db.execute(
            "DELETE FROM display_remote_command WHERE device_id=?1 AND rowid<=
             (SELECT rowid FROM display_remote_command WHERE device_id=?1 AND id=?2)",
            params![device, after],
        )?;
    }
    db.execute(
        "DELETE FROM display_remote_command WHERE device_id=? AND (taken_at IS NOT NULL OR created_at<?)",
        params![device, now - OPEN_SECONDS],
    )?;
    db.execute(
        "UPDATE display_now SET updated_at=? WHERE device_id=? AND principal_id=?",
        params![now, device, principal],
    )?;
    waiting(db, device, principal, now)
}

pub(super) fn left(db: &Connection, device: &str) -> Result<()> {
    db.execute("DELETE FROM display_remote_command WHERE device_id=?", [device])?;
    db.execute("DELETE FROM display_now WHERE device_id=?", [device])?;
    Ok(())
}

pub(super) fn retyped(db: &Connection, device: &str, action: &str) -> Result<()> {
    let Some(field) = field_of(action).filter(|_| action.starts_with("text:")) else {
        return Ok(());
    };
    let earlier: Option<(String, String)> = db
        .query_row_cached(
            "SELECT id, action FROM display_remote_command WHERE device_id=? AND taken_at IS NULL
             ORDER BY rowid DESC LIMIT 1",
            [device],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((id, earlier)) = earlier
        && earlier.starts_with("text:")
        && field_of(&earlier) == Some(field)
    {
        db.execute("DELETE FROM display_remote_command WHERE id=?", [id])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = "0a1b2c3d-0000-4000-8000-00000000000f";

    #[test]
    fn a_book_opens_in_the_way_that_was_chosen() {
        assert_eq!(opens(&format!("open:{BOOK}")), Some(BOOK));
        assert_eq!(opens(&format!("open:{BOOK}:focus")), Some(BOOK));
        assert_eq!(opens(&format!("open:{BOOK}:skim")), None);
        assert_eq!(opens("open:nope"), None);
        assert_eq!(opens("pause"), None);
        assert_eq!(skill(&format!("open:{BOOK}:focus")), Some("open"));
        assert_eq!(skill(&format!("open:{BOOK}")), None);
    }

    #[test]
    fn a_book_that_was_playing_goes_on_where_the_tv_knows_how() {
        assert_eq!(opens(&format!("open:{BOOK}:listen:on")), Some(BOOK));
        assert_eq!(skill(&format!("open:{BOOK}:listen:on")), Some("goes-on"));
        assert_eq!(skill(&format!("open:{BOOK}:listen")), Some("open"));
        assert_eq!(opens(&format!("open:{BOOK}:focus:on")), None);
        assert_eq!(skill(&format!("open:{BOOK}:listen:off")), None);
        assert_eq!(skill("open:nope:listen:on"), None);
    }

    #[test]
    fn a_request_names_the_skill_the_tv_needs() {
        for (action, needs) in [
            ("back", "back"),
            ("forward", "forward"),
            ("bookmark:on", "bookmark"),
            ("settle", "settle"),
            ("speed:350", "speed"),
            ("mode:listen", "mode"),
            ("chapter:0", "chapter"),
            ("place:12:Text/one.xhtml", "place"),
            ("size:up", "size"),
            ("text:search-1:the lantern: a story", "text"),
            ("text:search-1:", "text"),
            ("submit:search-1", "text"),
            (&format!("show:{BOOK}"), "show"),
            ("show:none", "show"),
            ("hear:on", "show"),
            ("key:left", "key"),
            ("took:note-1", "handoff"),
            ("card:{\"title\":\"harbour\"}", "card"),
            ("uncard", "uncard"),
            ("watch:a1b2c3", "watch"),
            ("seek:3840", "seek"),
            ("sound:1-0", "tracks"),
            ("subtitles:off", "tracks"),
        ] {
            assert!(!action.starts_with("show") || anywhere(action));
            assert_eq!(skill(action), Some(needs), "{action}");
        }
        let long = format!("text:a:{}", "x".repeat(2_001));
        for action in [
            "skim",
            "",
            "back:1",
            "speed:0",
            "speed:fast",
            "speed:99999999999",
            "mode:home",
            "chapter:-1",
            "place:12",
            "place:12:",
            "size:3",
            "text:search",
            "text:a b:c",
            "submit:",
            "show:",
            "show:a b",
            "hear:loud",
            "key:power",
            "took:a b",
            "card:",
            "uncard:now",
            "watch:",
            "watch:a b",
            "seek:-1",
            "seek:soon",
            "sound:",
            "subtitles:a b",
            &format!("card:{}", "x".repeat(2_001)),
            &long,
        ] {
            assert_eq!(skill(action), None, "{action}");
        }
    }

    #[test]
    fn a_late_page_turn_is_dropped_sooner_than_a_book() {
        assert_eq!(keeps("next"), 3);
        assert_eq!(keeps("settle"), 3);
        assert_eq!(keeps("key:down"), 3);
        assert_eq!(keeps("mode:focus"), 10);
        assert_eq!(keeps(&format!("open:{BOOK}:focus")), 30);
        assert_eq!(keeps("watch:a1b2c3"), 30);
        assert_eq!(keeps("seek:3840"), 10);
    }
}
