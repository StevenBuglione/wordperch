use rusqlite::{OptionalExtension as _, Row, params};
use wordperch_core::utf16;
use wordperch_notebook_api::{
    Asks, Choice, ComesBack, Excerpt, Offered, Packet, Passed, Place, Ports, QUESTION_GONE, Reading, Unsettled, Wonder,
    Wonders,
};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, uuid};

use crate::fence;
use crate::model::{json, written};
use crate::printed::number;

mod kept;

pub(crate) use kept::{Kept, export, restore};

const SETTLING: usize = 3;
const IN_A_ROW: usize = 3;
const ENOUGH_READ: usize = 1_500;
const ENOUGH_SENT: usize = 2;

fn finished(reading: &Reading, sent: &[Excerpt]) -> Option<i64> {
    let here = reading.read.last()?.chapter;
    let mut chapters = reading.read.iter().rev().filter_map(|passage| passage.chapter);
    let chapter = chapters.find(|chapter| Some(*chapter) != here)?;
    let own = || reading.read.iter().filter(|passage| passage.chapter == Some(chapter));
    let read: usize = own().map(|passage| utf16::utf16_len(&passage.text)).sum();
    let shown = sent.iter().filter(|sent| sent.chapter == Some(chapter)).count();
    (read >= ENOUGH_READ && shown >= ENOUGH_SENT.min(own().count())).then_some(chapter)
}

fn printed(db: &Connection, place: &Place, source: &Passed) -> Result<Option<i64>> {
    number(db, &place.edition, &source.href, source.start)
}

fn unsettled(db: &Connection, reader: &str, book: &str, here: Option<i64>) -> Result<Vec<Unsettled>> {
    let mut found = db.prepare_cached(
        "SELECT q.id, q.text, q.choices, q.answer, q.source, q.place FROM notebook_question q
         WHERE q.principal_id=? AND q.book_id=? AND q.answer IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM notebook_question_settled s WHERE s.question_id=q.id)
         ORDER BY q.created_at DESC, q.id",
    )?;
    let found = found.query_map([reader, book], |r| {
        let asked = Unsettled {
            id: r.get(0)?,
            chapter: 0,
            text: r.get(1)?,
            chosen: chosen(r, 2)?.text,
        };
        Ok((asked, json(r, 4)?, json(r, 5)?))
    })?;
    let mut open = Vec::new();
    for row in found {
        let (asked, source, place) = row?;
        if open.len() == SETTLING {
            break;
        }
        if let Some(chapter) = printed(db, &place, &source)?.filter(|chapter| Some(*chapter) != here) {
            open.push(Unsettled { chapter, ..asked });
        }
    }
    Ok(open)
}

fn chosen(r: &Row<'_>, at: usize) -> rusqlite::Result<Choice> {
    let [first, second]: [Choice; 2] = json(r, at)?;
    Ok(if r.get::<_, i64>(at + 1)? == 0 { first } else { second })
}

pub(crate) fn wonder(db: &Connection, reader: &str, book: &str, reading: &Reading, sent: &[Excerpt]) -> Result<Wonder> {
    let chapter = match finished(reading, sent) {
        Some(chapter) if !asked_about(db, reader, book, chapter)? => Some(chapter),
        _ => None,
    };
    let here = reading.read.last().and_then(|passage| passage.chapter);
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
    let mut said = Vec::new();
    for passage in reading.read.iter().filter(|passage| passage.href == source.href) {
        let (from, to) = (source.start.max(passage.start), source.end.min(passage.end));
        if from < to {
            let units: Vec<u16> = passage.text.encode_utf16().collect();
            let at = |place: i64| usize::try_from(place - passage.start).ok();
            said.push(utf16::from_units(units.get(at(from)?..at(to)?)?));
        }
    }
    Some(said.join(" ")).filter(|quote| !utf16::is_blank(quote))
}

struct Back {
    found: ComesBack,
    asked_about: Passed,
    asked_at: Place,
    place: Place,
}

fn answers(db: &Connection, reader: &str, book: &str) -> Result<Vec<Back>> {
    let mut found = db.prepare_cached(
        "SELECT q.id, q.choices, q.answer, q.source, q.place, s.text, s.source, s.place FROM notebook_question q
         JOIN notebook_question_settled s ON s.question_id=q.id
         WHERE q.principal_id=? AND q.book_id=? AND q.answer IS NOT NULL AND s.shown_at IS NULL
         ORDER BY s.created_at, q.created_at, q.id",
    )?;
    let found = found.query_map([reader, book], |r| {
        Ok(Back {
            found: ComesBack {
                id: r.get(0)?,
                chapter: 0,
                thought: chosen(r, 1)?.thought,
                text: r.get(5)?,
                said_in: 0,
                source: json(r, 6)?,
                quote: String::new(),
            },
            asked_about: json(r, 3)?,
            asked_at: json(r, 4)?,
            place: json(r, 7)?,
        })
    })?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

fn coming_back<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<ComesBack>> {
    let found = answers(db, reader, book)?;
    let Some(here) = P::here(db, reader, book)?.filter(|_| !found.is_empty()) else {
        return Ok(None);
    };
    let reading = P::reading(db, reader, book, &[])?;
    for back in found {
        if back.place.edition != here.edition || !fence::reaches::<P>(db, reader, &back.place)? {
            continue;
        }
        let chapter = printed(db, &back.asked_at, &back.asked_about)?;
        let said_in = printed(db, &back.place, &back.found.source)?;
        if let (Some(chapter), Some(said_in), Some(quote)) = (chapter, said_in, quoted(&reading, &back.found.source)) {
            return Ok(Some(ComesBack {
                chapter,
                said_in,
                quote,
                ..back.found
            }));
        }
    }
    Ok(None)
}

fn asking<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Asks>> {
    let found = db
        .query_row_cached(
            "SELECT id, text, choices, source, place FROM notebook_question
             WHERE principal_id=? AND book_id=? AND shown_at IS NULL AND answer IS NULL
             ORDER BY created_at DESC, id LIMIT 1",
            [reader, book],
            |r| {
                let choices: [Choice; 2] = json(r, 2)?;
                let asks = Asks {
                    id: r.get(0)?,
                    chapter: 0,
                    text: r.get(1)?,
                    choices: choices.map(|choice| choice.text),
                };
                Ok((asks, json(r, 3)?, json(r, 4)?))
            },
        )
        .optional()?;
    let Some((asks, source, place)) = found else {
        return Ok(None);
    };
    if !fence::reaches::<P>(db, reader, &place)? {
        return Ok(None);
    }
    Ok(printed(db, &place, &source)?.map(|chapter| Asks { chapter, ..asks }))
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

fn own<P: Ports<Sqlite>>(db: &Connection, reader: &str, (book, id): (&str, &str)) -> Result<()> {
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
    (book, id): (&str, &str),
    choice: Option<u8>,
    now: i64,
) -> Result<()> {
    own::<P>(db, reader, (book, id))?;
    db.prepare_cached("UPDATE notebook_question SET answer=?, answered_at=? WHERE id=?")?
        .execute(params![choice, choice.map(|_| now), id])?;
    Ok(())
}

pub(crate) fn shown<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    (book, id): (&str, &str),
    operation: &str,
    now: i64,
) -> Result<()> {
    own::<P>(db, reader, (book, id))?;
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
    Ok(last.len() == IN_A_ROW && last.iter().all(|(answer, counted)| answer.is_none() && !counted))
}

pub(crate) fn count_again(db: &Connection, reader: &str) -> Result<()> {
    db.prepare_cached("UPDATE notebook_question SET passed_by=1 WHERE principal_id=? AND shown_at IS NOT NULL")?
        .execute([reader])?;
    Ok(())
}

pub(crate) fn forget(db: &Connection, reader: &str, book: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_question WHERE principal_id=? AND book_id=?")?
        .execute([reader, book])?;
    Ok(())
}
