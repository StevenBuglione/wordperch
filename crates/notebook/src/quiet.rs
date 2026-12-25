use rusqlite::{OptionalExtension as _, params};
use wordperch_core::utf16;
use wordperch_notebook_api::{
    Asks, Choice, ComesBack, Offered, Packet, Passed, Place, Ports, QUESTION_GONE, Reading, Unsettled, Wonder, Wonders,
};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, uuid};

use crate::fence;
use crate::model::{json, written};

mod kept;

pub(crate) use kept::{Kept, export, restore};

const SETTLING: usize = 3;
const IN_A_ROW: usize = 3;
const ENOUGH_READ: usize = 1_500;
const ENOUGH_SENT: usize = 2;

fn finished(reading: &Reading, sent: &[i64]) -> Option<i64> {
    let here = reading.read.iter().map(|passage| passage.chapter).max()?;
    let chapters = reading.read.iter().map(|passage| passage.chapter);
    let chapter = chapters.filter(|chapter| (1..here).contains(chapter)).max()?;
    let own = reading.read.iter().filter(|passage| passage.chapter == chapter);
    let read: usize = own.map(|passage| utf16::utf16_len(&passage.text)).sum();
    let shown = sent.iter().filter(|sent| **sent == chapter).count();
    (read >= ENOUGH_READ && shown >= ENOUGH_SENT).then_some(chapter)
}

fn unsettled(db: &Connection, reader: &str, book: &str, before: i64) -> Result<Vec<Unsettled>> {
    let mut found = db.prepare_cached(
        "SELECT q.id, q.chapter, q.text, q.choices, q.answer FROM notebook_question q
         WHERE q.principal_id=? AND q.book_id=? AND q.chapter<? AND q.answer IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM notebook_question_settled s WHERE s.question_id=q.id)
         ORDER BY q.chapter DESC LIMIT ?",
    )?;
    let limit = i64::try_from(SETTLING).unwrap_or(i64::MAX);
    let found = found.query_map(params![reader, book, before, limit], |r| {
        let choices: [Choice; 2] = json(r, 3)?;
        let [first, second] = choices;
        let chosen = if r.get::<_, i64>(4)? == 0 { first } else { second };
        Ok(Unsettled {
            id: r.get(0)?,
            chapter: r.get(1)?,
            text: r.get(2)?,
            chosen: chosen.text,
        })
    })?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn wonder(db: &Connection, reader: &str, book: &str, reading: &Reading, sent: &[i64]) -> Result<Wonder> {
    let chapter = match finished(reading, sent) {
        Some(chapter) if !asked_about(db, reader, book, chapter)? => Some(chapter),
        _ => None,
    };
    let here = reading.read.iter().map(|passage| passage.chapter).max().unwrap_or(0);
    Ok(Wonder {
        chapter,
        unsettled: unsettled(db, reader, book, here)?,
    })
}

fn asked_about(db: &Connection, reader: &str, book: &str, chapter: i64) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM notebook_question WHERE principal_id=? AND book_id=? AND chapter=?)",
        params![reader, book, chapter],
        |r| r.get(0),
    )?)
}

pub(crate) fn keep(db: &Connection, reader: &str, packet: &Packet, wonders: &Wonders, now: i64) -> Result<()> {
    let place = written(&packet.place)?;
    for settled in &wonders.settled {
        db.prepare_cached(
            "INSERT OR IGNORE INTO notebook_question_settled(question_id, text, source, place, created_at)
             SELECT id, ?3, ?4, ?5, ?6 FROM notebook_question WHERE id=?1 AND principal_id=?2 AND answer IS NOT NULL",
        )?
        .execute(params![
            settled.question,
            reader,
            settled.text,
            written(&settled.source)?,
            place,
            now
        ])?;
    }
    let Some(asked) = &wonders.asked else {
        return Ok(());
    };
    if asked_about(db, reader, &packet.book, asked.chapter)? {
        return Ok(());
    }
    db.prepare_cached("DELETE FROM notebook_question WHERE principal_id=? AND book_id=? AND shown_at IS NULL")?
        .execute([reader, &packet.book])?;
    db.prepare_cached(
        "INSERT INTO notebook_question(id, principal_id, book_id, chapter, text, choices, source, place, created_at)
         VALUES(?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![
        uuid()?,
        reader,
        packet.book,
        asked.chapter,
        asked.text,
        written(&asked.choices)?,
        written(&asked.source)?,
        place,
        now
    ])?;
    Ok(())
}

fn quoted(reading: &Reading, source: &Passed) -> Option<String> {
    let holds = |start: i64, end: i64| start <= source.start && source.end <= end;
    let mut read = reading.read.iter().filter(|passage| passage.href == source.href);
    let passage = read.find(|passage| holds(passage.start, passage.end))?;
    let units: Vec<u16> = passage.text.encode_utf16().collect();
    let at = |place: i64| usize::try_from(place - passage.start).ok();
    let quote = utf16::from_units(units.get(at(source.start)?..at(source.end)?)?);
    Some(quote).filter(|quote| !utf16::is_blank(quote))
}

fn coming_back<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<ComesBack>> {
    let mut found = db.prepare_cached(
        "SELECT q.id, q.chapter, q.choices, q.answer, s.text, s.source, s.place FROM notebook_question q
         JOIN notebook_question_settled s ON s.question_id=q.id
         WHERE q.principal_id=? AND q.book_id=? AND q.answer IS NOT NULL AND s.shown_at IS NULL
         ORDER BY s.created_at, q.chapter",
    )?;
    let found = found.query_map([reader, book], |r| {
        let choices: [Choice; 2] = json(r, 2)?;
        let [first, second] = choices;
        let chosen = if r.get::<_, i64>(3)? == 0 { first } else { second };
        let back = ComesBack {
            id: r.get(0)?,
            chapter: r.get(1)?,
            thought: chosen.thought,
            text: r.get(4)?,
            source: json(r, 5)?,
            quote: String::new(),
        };
        Ok((back, json::<Place>(r, 6)?))
    })?;
    let found = found.collect::<rusqlite::Result<Vec<_>>>()?;
    if found.is_empty() {
        return Ok(None);
    }
    let reading = P::reading(db, reader, book, &[])?;
    for (back, place) in found {
        if fence::reaches::<P>(db, reader, &place)?
            && let Some(quote) = quoted(&reading, &back.source)
        {
            return Ok(Some(ComesBack { quote, ..back }));
        }
    }
    Ok(None)
}

fn asking<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Asks>> {
    let found = db
        .query_row_cached(
            "SELECT id, chapter, text, choices, place FROM notebook_question
             WHERE principal_id=? AND book_id=? AND shown_at IS NULL AND answer IS NULL
             ORDER BY chapter DESC LIMIT 1",
            [reader, book],
            |r| {
                let choices: [Choice; 2] = json(r, 3)?;
                let asks = Asks {
                    id: r.get(0)?,
                    chapter: r.get(1)?,
                    text: r.get(2)?,
                    choices: choices.map(|choice| choice.text).to_vec(),
                };
                Ok((asks, json::<Place>(r, 4)?))
            },
        )
        .optional()?;
    match found {
        Some((asks, place)) if fence::reaches::<P>(db, reader, &place)? => Ok(Some(asks)),
        _ => Ok(None),
    }
}

pub(crate) fn offered<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Offered>> {
    let book = P::work(db, book)?;
    if P::private(db, reader, &book)? {
        return Ok(None);
    }
    if let Some(back) = coming_back::<P>(db, reader, &book)? {
        return Ok(Some(Offered::ComesBack(back)));
    }
    Ok(asking::<P>(db, reader, &book)?.map(Offered::Asks))
}

fn own<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, id: &str) -> Result<()> {
    let book = P::work(db, book)?;
    let held: bool = db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM notebook_question WHERE id=? AND principal_id=? AND book_id=?)",
        [id, reader, &book],
        |r| r.get(0),
    )?;
    if held && !P::private(db, reader, &book)? {
        Ok(())
    } else {
        Err(Error::Failure(QUESTION_GONE))
    }
}

pub(crate) fn answered<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    id: &str,
    choice: Option<u8>,
    now: i64,
) -> Result<()> {
    own::<P>(db, reader, book, id)?;
    db.prepare_cached("UPDATE notebook_question SET answer=?, answered_at=? WHERE id=?")?
        .execute(params![choice, choice.map(|_| now), id])?;
    Ok(())
}

pub(crate) fn shown<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    id: &str,
    operation: &str,
    now: i64,
) -> Result<()> {
    own::<P>(db, reader, book, id)?;
    let first = db
        .prepare_cached("UPDATE notebook_question SET shown_at=?, shown_by=? WHERE id=? AND shown_at IS NULL")?
        .execute(params![now, operation, id])?;
    if first == 0 {
        db.prepare_cached(
            "UPDATE notebook_question_settled SET shown_at=?1, shown_by=?2 WHERE question_id=?3 AND shown_at IS NULL
                AND NOT EXISTS (SELECT 1 FROM notebook_question WHERE id=?3 AND shown_by=?2)",
        )?
        .execute(params![now, operation, id])?;
    }
    Ok(())
}

pub(crate) fn passed_over(db: &Connection, reader: &str) -> Result<bool> {
    let limit = i64::try_from(IN_A_ROW).unwrap_or(i64::MAX);
    let last: Vec<(Option<i64>, bool)> = db
        .prepare_cached(
            "SELECT answer, passed_by FROM notebook_question WHERE principal_id=? AND shown_at IS NOT NULL
             ORDER BY shown_at DESC, id LIMIT ?",
        )?
        .query_map(params![reader, limit], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let ignored = last.iter().all(|(answer, counted)| answer.is_none() && !counted);
    if last.len() < IN_A_ROW || !ignored {
        return Ok(false);
    }
    db.prepare_cached("UPDATE notebook_question SET passed_by=1 WHERE principal_id=? AND shown_at IS NOT NULL")?
        .execute([reader])?;
    Ok(true)
}

pub(crate) fn forget(db: &Connection, reader: &str, book: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_question WHERE principal_id=? AND book_id=?")?
        .execute([reader, book])?;
    Ok(())
}
