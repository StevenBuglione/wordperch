use rusqlite::Connection;
use wordperch_core::utf16;

use super::{Note, Review, Spot, for_book, printed};

fn texts(db: &Connection, edition: &str) -> rusqlite::Result<Vec<(String, Vec<u16>)>> {
    let rows = db
        .prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out: Vec<(String, Vec<u16>)> = Vec::new();
    for (href, text) in rows {
        let units: Vec<u16> = text.encode_utf16().collect();
        match out.iter_mut().find(|(h, _)| *h == href) {
            Some(entry) => entry.1 = units,
            None => out.push((href, units)),
        }
    }
    Ok(out)
}

fn occurrences(text: &[u16], quote: &[u16]) -> Vec<usize> {
    if quote.is_empty() || quote.len() > text.len() {
        return Vec::new();
    }
    text.windows(quote.len())
        .enumerate()
        .filter(|(_, window)| *window == quote)
        .map(|(at, _)| at)
        .collect()
}

fn unit_is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}

fn suggest(texts: &[(String, Vec<u16>)], href: &str, start: i32, quote: &str) -> Option<Spot> {
    let q: Vec<u16> = utf16::trim(quote).encode_utf16().collect();
    if q.len() < 24 {
        return None;
    }
    let mut size = q.len().min(160);
    while size >= 24 {
        let head = q.get(..size)?;
        let near = texts
            .iter()
            .find(|(h, _)| h == href)
            .and_then(|(_, t)| nearest(t, head, start))
            .map(|at| (href.to_owned(), at));
        let found = near.or_else(|| only(texts, head));
        if let Some((found_href, at)) = found {
            return Some(spot_at(texts, found_href, at, q.len(), size));
        }
        size = size * 2 / 3;
    }
    None
}

fn nearest(text: &[u16], head: &[u16], start: i32) -> Option<usize> {
    let distance = |a: usize| (i64::try_from(a).unwrap_or(i64::MAX) - i64::from(start)).abs();
    occurrences(text, head).into_iter().min_by_key(|&at| distance(at))
}

fn only(texts: &[(String, Vec<u16>)], head: &[u16]) -> Option<(String, usize)> {
    let mut all: Vec<(String, usize)> = texts
        .iter()
        .flat_map(|(h, t)| occurrences(t, head).into_iter().map(|at| (h.clone(), at)))
        .collect();
    if all.len() == 1 { all.pop() } else { None }
}

fn spot_at(texts: &[(String, Vec<u16>)], href: String, at: usize, length: usize, head: usize) -> Spot {
    let text = texts
        .iter()
        .find(|(h, _)| *h == href)
        .map_or(&[][..], |(_, t)| t.as_slice());
    let mut end = text.len().min(at + length);
    if let Some(newline) = text
        .get(at..)
        .and_then(|rest| rest.iter().position(|&u| u == u16::from(b'\n')))
        .map(|p| p + at)
        && newline > at
        && newline < end
    {
        end = newline;
    }
    if text.get(end).is_some_and(|&u| utf16::unit_is_letter_or_digit(u))
        && let Some(space) = text
            .get(..=end)
            .and_then(|before| before.iter().rposition(|&u| u == u16::from(b' ')))
        && space > at + head / 2
    {
        end = space;
    }
    while end > at && text.get(end - 1).is_some_and(|&u| unit_is_whitespace(u)) {
        end -= 1;
    }
    Spot {
        href,
        start: i32::try_from(at).unwrap_or(i32::MAX),
        end: i32::try_from(end).unwrap_or(i32::MAX),
        text: utf16::from_units(text.get(at..end).unwrap_or_default()),
        chapter: None,
    }
}

pub fn reviews(db: &Connection, principal: &str, book: &str, edition: &str) -> rusqlite::Result<Vec<Review>> {
    let waiting: Vec<Note> = for_book(db, principal, book)?
        .into_iter()
        .filter(|n| n.placement.as_deref() == Some("review"))
        .collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let texts = texts(db, edition)?;
    let mut out = Vec::with_capacity(waiting.len());
    for note in waiting {
        let spot = match suggest(&texts, &note.href, note.start, &note.quote) {
            Some(mut spot) => {
                spot.chapter = printed(db, edition, &spot.href, spot.start)?;
                Some(spot)
            }
            None => None,
        };
        out.push(Review { note, spot });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(sections: &[(&str, &str)]) -> Vec<(String, Vec<u16>)> {
        sections
            .iter()
            .map(|(h, t)| ((*h).to_owned(), t.encode_utf16().collect()))
            .collect()
    }

    #[test]
    fn a_changed_passage_is_found_by_its_opening_and_ends_on_a_word() {
        let book = texts(&[(
            "a.xhtml",
            "Intro.\nThe quick brown fox jumps over the lazy cat near the stream bank.\nNext",
        )]);
        let quote = "The quick brown fox jumps over the lazy dog near the river";
        let spot = suggest(&book, "a.xhtml", 7, quote).expect("a spot");
        assert_eq!((spot.start, spot.end), (7, 59));
        assert_eq!(spot.text, "The quick brown fox jumps over the lazy cat near the");
    }

    #[test]
    fn a_short_quote_or_an_opening_found_twice_elsewhere_has_no_spot() {
        let book = texts(&[
            ("a.xhtml", "Nothing like it here."),
            ("b.xhtml", "Mara left the old iron key by the door."),
            ("c.xhtml", "Mara left the old iron key by the door."),
        ]);
        assert!(suggest(&book, "a.xhtml", 0, "Mara left the key").is_none());
        assert!(suggest(&book, "a.xhtml", 0, "Mara left the old iron key by the door.").is_none());
        let once = suggest(&book[..2], "a.xhtml", 0, "Mara left the old iron key by the door.").expect("a spot");
        assert_eq!((once.href.as_str(), once.start, once.end), ("b.xhtml", 0, 39));
    }
}
