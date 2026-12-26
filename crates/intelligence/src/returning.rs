use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_core::reading::units;
use wordperch_intelligence_api::returning::{Made, Seen, Stopped, Whose};
use wordperch_intelligence_api::rules::ahead::{Ahead, Met};
use wordperch_intelligence_api::rules::ask::AskAnswer;
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::returning::{
    Ask, Cited, FURTHER, Page, RULES, Spot, Texts, Told, asked, material, plain, standing as stands, told, until,
};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::voice::Place;
use wordperch_library_api::notes::Notes as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;
use wordperch_store::Result;

use crate::{assistant, gate, voice};

struct Kept {
    place: Place,
    page: Page<Spot>,
}

struct Here {
    place: Place,
    limit: Scope,
}

fn here<C: crate::Config>(db: &Connection, whose: Whose<'_>) -> Result<Option<Here>> {
    let Some(place) = C::Position::checkpoint(db, whose.reader, whose.edition)? else {
        return Ok(None);
    };
    let place = Place {
        href: place.href,
        offset: place.offset,
    };
    let read = assistant::read_scope::<C>(db, whose.reader, whose.edition, whose.book)?;
    let reached = voice::near::<C>(db, whose.edition, &place.href, place.offset, &read)?;
    let limit = until(&read, reached.map(|near| near.at), (&place.href, place.offset));
    Ok(Some(Here { place, limit }))
}

fn texts(db: &Connection, edition: &str, hrefs: &mut dyn Iterator<Item = &str>) -> Result<Texts> {
    let mut found = Texts::new();
    let mut read = db.prepare_cached("SELECT text FROM reading_resource WHERE edition_id=? AND href=?")?;
    for href in hrefs {
        if !found.contains_key(href)
            && let Some(text) = read.query_row([edition, href], |r| r.get::<_, String>(0)).optional()?
        {
            found.insert(href.to_owned(), units(&text));
        }
    }
    Ok(found)
}

fn further(db: &Connection, edition: &str, from: &Place, to: &Place) -> Result<Option<i64>> {
    if from.href == to.href {
        return Ok(Some(i64::from(to.offset) - i64::from(from.offset)));
    }
    let sections: HashMap<String, (i64, String)> = db
        .prepare_cached(
            "SELECT href, rowid, text FROM reading_resource WHERE edition_id=?1 AND rowid BETWEEN
             (SELECT min(rowid) FROM reading_resource WHERE edition_id=?1 AND href IN (?2,?3)) AND
             (SELECT max(rowid) FROM reading_resource WHERE edition_id=?1 AND href IN (?2,?3))",
        )?
        .query_map([edition, &from.href, &to.href], |r| {
            Ok((r.get(0)?, (r.get(1)?, r.get(2)?)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let (Some((start, _)), Some((end, _))) = (sections.get(&from.href), sections.get(&to.href)) else {
        return Ok(None);
    };
    if end < start {
        return Ok(Some(-1));
    }
    let between = sections.values().filter(|(row, _)| row >= start && row < end);
    let between: usize = between.map(|(_, text)| wordperch_core::utf16::utf16_len(text)).sum();
    let between = i64::try_from(between).unwrap_or(i64::MAX);
    Ok(Some(between - i64::from(from.offset) + i64::from(to.offset)))
}

fn kept(db: &Connection, whose: Whose<'_>) -> Result<Option<Kept>> {
    let row: Option<(String, i32, String)> = db
        .prepare_cached(
            "SELECT href, utf16_offset, told FROM reader_catch_up WHERE principal_id=? AND edition_id=? AND rules=?",
        )?
        .query_row(params![whose.reader, whose.edition, RULES], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    Ok(row.and_then(|(href, offset, told)| {
        Some(Kept {
            place: Place { href, offset },
            page: serde_json::from_str(&told).ok()?,
        })
    }))
}

fn shown(db: &Connection, edition: &str, told: &Told<Spot>) -> Result<Option<Told<Cited>>> {
    let texts = texts(db, edition, &mut told.spots().map(|spot| spot.href.as_str()))?;
    Ok(told.cited(&texts))
}

fn asks<C: crate::Config>(db: &Connection, whose: Whose<'_>) -> Result<bool> {
    Ok(!gate::privacy(db, whose.reader, Some(whose.book))?.1 && !assistant::behind::<C>(db, whose.reader, whose.book)?)
}

fn cited(db: &Connection, edition: &str, ask: &Ask<Spot>) -> Result<Option<Ask<Cited>>> {
    let texts = texts(db, edition, &mut ask.spots().map(|spot| spot.href.as_str()))?;
    Ok(ask.cited(&texts))
}

fn fitting(db: &Connection, whose: Whose<'_>, place: &Place) -> Result<(Option<Page<Spot>>, bool)> {
    let Some(kept) = kept(db, whose)? else {
        return Ok((None, false));
    };
    let moved = further(db, whose.edition, &kept.place, place)?;
    let fits = moved.is_some_and(|moved| (0..=FURTHER).contains(&moved));
    Ok((fits.then_some(kept.page), moved.is_none_or(|moved| moved < 0)))
}

pub fn whole<C: crate::Config>(db: &Connection, whose: Whose<'_>) -> Result<bool> {
    Ok(C::Evidence::confirmed_reach(db, whose.reader, whose.edition)?.done())
}

pub fn seen<C: crate::Config>(db: &Connection, whose: Whose<'_>) -> Result<Seen> {
    let finished = whole::<C>(db, whose)?;
    let Some(Here { place, limit }) = here::<C>(db, whose)? else {
        return Ok(Seen {
            whole: finished,
            ..Seen::default()
        });
    };
    let last = limit.passages.last().map(|last| last.href.as_str());
    let marked = limit.notes.iter().map(|note| note.href.as_str());
    let words = texts(db, whose.edition, &mut last.into_iter().chain(marked))?;
    let mut newest = C::Notes::for_book(db, whose.reader, whose.book)?;
    newest.sort_by_key(|note| std::cmp::Reverse(note.created_at));
    let newest: Vec<String> = newest.into_iter().map(|note| note.id).collect();
    let asks = !limit.passages.is_empty() && asks::<C>(db, whose)?;
    let (page, outdated) = fitting(db, whose, &place)?;
    let page = page.filter(|page| asks && page.told.within(&limit));
    let told = match &page {
        Some(page) => shown(db, whose.edition, &page.told)?,
        None => None,
    };
    let ask = page.and_then(|page| page.ask).filter(|ask| ask.within(&limit));
    let ask = match ask.filter(|_| told.is_some()) {
        Some(ask) => cited(db, whose.edition, &ask)?,
        None => None,
    };
    Ok(Seen {
        plain: plain(&limit, &words, &newest),
        stopped: Some(Stopped {
            chapter: C::Notes::chapter(db, whose.edition, &place.href)?,
            place,
        }),
        limit,
        told,
        ask,
        outdated,
        whole: finished,
        asks,
    })
}

pub fn sentence<C: crate::Config>(db: &Connection, whose: Whose<'_>) -> Result<Option<String>> {
    let Some(place) = C::Position::checkpoint(db, whose.reader, whose.edition)? else {
        return Ok(None);
    };
    let place = Place {
        href: place.href,
        offset: place.offset,
    };
    let short = fitting(db, whose, &place)?.0.and_then(|page| page.told.short);
    if short.is_none() || !asks::<C>(db, whose)? {
        return Ok(None);
    }
    Ok(short.map(|line| line.text))
}

pub fn aloud<C: crate::Config>(db: &Connection, whose: Whose<'_>, place: &Place) -> Result<Option<String>> {
    let Some(Page { told, .. }) = fitting(db, whose, place)?.0 else {
        return Ok(None);
    };
    let read = assistant::read_scope::<C>(db, whose.reader, whose.edition, whose.book)?;
    Ok((asks::<C>(db, whose)? && told.within(&read)).then(|| told.aloud()))
}

pub fn later(db: &Connection, edition: &str, limit: &Scope) -> Result<Ahead> {
    let sections: Vec<(String, String)> = db
        .prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let last = limit.passages.last().map(|last| (last.href.as_str(), last.end));
    Ok(voice::later(&sections, last))
}

fn met(limit: &Scope, newest: Option<i32>) -> Met {
    let read: Vec<String> = limit
        .passages
        .iter()
        .map(|passage| wordperch_core::utf16::from_units(&passage.text))
        .collect();
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    Met::new(&read, &[], newest)
}

pub fn standing(about: AskAnswer, limit: &Scope, ahead: &Ahead) -> Option<AskAnswer> {
    stands(about, limit, (ahead, &met(limit, limit.up_to)))
}

pub fn judged(limit: &Scope, numbers: &Numbers<'_>, ahead: &Ahead, title: &str, answer: &Value) -> Option<Page<Spot>> {
    let given = material(limit, numbers, title)?;
    let met = met(limit, numbers.newest(limit));
    Some(Page {
        told: told(answer, &given.passages, limit, (ahead, &met))?,
        ask: asked(answer, &given.passages, limit, (ahead, &met)),
    })
}

pub fn allows<C: crate::Config>(db: &Connection, whose: Whose<'_>, place: &Place) -> Result<bool> {
    let edition = C::Notes::edition_for(db, whose.reader, whose.book)?;
    if edition.as_deref() != Some(whose.edition) || gate::privacy(db, whose.reader, Some(whose.book))?.1 {
        return Ok(false);
    }
    let Some(now) = C::Position::checkpoint(db, whose.reader, whose.edition)? else {
        return Ok(false);
    };
    let now = Place {
        href: now.href,
        offset: now.offset,
    };
    Ok(further(db, whose.edition, place, &now)?.is_some_and(|moved| moved >= 0))
}

pub fn keep<C: crate::Config>(db: &Connection, whose: Whose<'_>, made: &Made, now: i64) -> Result<Option<Told<Cited>>> {
    if !allows::<C>(db, whose, &made.place)? {
        return Ok(None);
    }
    let read = assistant::read_scope::<C>(db, whose.reader, whose.edition, whose.book)?;
    if !made.page.told.within(&read) {
        return Ok(None);
    }
    let Some(shown) = shown(db, whose.edition, &made.page.told)? else {
        return Ok(None);
    };
    let told = serde_json::to_string(&made.page)
        .map_err(|_| wordperch_store::Error::Internal("the catch-up could not be written down"))?;
    db.execute(
        "INSERT OR REPLACE INTO reader_catch_up(principal_id,edition_id,book_id,href,utf16_offset,rules,model,made_at,told)
         VALUES(?,?,?,?,?,?,?,?,?)",
        params![
            whose.reader,
            whose.edition,
            whose.book,
            made.place.href,
            made.place.offset,
            RULES,
            made.model,
            now,
            told
        ],
    )?;
    Ok(Some(shown))
}

pub fn forget(db: &Connection, whose: Whose<'_>) -> Result<()> {
    db.execute(
        "DELETE FROM reader_catch_up WHERE principal_id=? AND edition_id=?",
        [whose.reader, whose.edition],
    )?;
    Ok(())
}

pub fn forget_book(db: &Connection, reader: &str, book: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_catch_up WHERE principal_id=? AND book_id=?",
        [reader, book],
    )?;
    Ok(())
}
