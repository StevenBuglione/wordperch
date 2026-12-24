use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, named_params, params};
use serde_json::json;
use wordperch_intelligence_api::rules::book_tools::Told;
use wordperch_intelligence_api::rules::spaces::{
    LATER_TITLE, Likeness, asks_to_forget, lesson, likeness, plain, restates,
};
use wordperch_intelligence_api::spaces::{
    Fence, ITEMS_PER_ANSWER, ITEMS_PER_BOOK, Known, Ledger, Lesson, Shelf, Source, Space, Subject,
};
use wordperch_store::{CachedReads as _, Error, Result};

use crate::threads::names::{Among, Names};

use super::places::{fence, here, place_of};
use super::{TELLS_PRIVATE, TITLED, book_of};

type Spot = (i32, i32);

fn sources(db: &Connection, names: &Names, item: &str, at: &Fence) -> Result<Vec<Source>> {
    let mut statement = db.prepare_cached(&format!(
        "SELECT t.id, m.id, {TITLED} FROM ai_memory_source s
            JOIN ai_message m ON m.id=s.message_id JOIN ai_thread t ON t.id=m.thread_id
            WHERE s.memory_id=:item ORDER BY m.created_at DESC, m.seq DESC"
    ))?;
    let found = statement.query_map(
        named_params! {":item": item, ":edition": at.edition, ":section": at.section, ":offset": at.offset},
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut sources = Vec::new();
    for (thread, message, titled) in found.collect::<rusqlite::Result<Vec<(String, String, bool)>>>()? {
        let title = if titled {
            names.shown(db, &thread, Some(at))?
        } else {
            None
        };
        sources.push(Source {
            thread,
            message,
            title: title.unwrap_or_else(|| LATER_TITLE.to_owned()),
        });
    }
    Ok(sources)
}

fn known(db: &Connection, reader: &str, space: &Space, at: &Fence) -> Result<Vec<Known>> {
    let mut statement = db.prepare_cached(
        "SELECT k.id,k.text,k.kind,k.by_reader,k.created_at,k.updated_at FROM ai_memory k
            JOIN ai_place p ON p.subject='item' AND p.subject_id=k.id AND p.edition_id=:edition
            WHERE k.principal_id=:reader AND k.space=:space AND k.space_id=:id
            AND (p.section,p.utf16_offset)<=(:section,:offset) ORDER BY k.updated_at DESC, k.rowid DESC",
    )?;
    let rows = statement.query_map(
        named_params! {
            ":reader": reader, ":space": space.kind(), ":id": space.id(),
            ":edition": at.edition, ":section": at.section, ":offset": at.offset,
        },
        |r| {
            Ok(Known {
                id: r.get(0)?,
                text: r.get(1)?,
                kind: r.get(2)?,
                by_reader: r.get::<_, i64>(3)? != 0,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                sources: Vec::new(),
            })
        },
    )?;
    let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    if items.is_empty() {
        return Ok(items);
    }
    let names = Names::read(db, reader, Among::Book(book_of(space)))?;
    for item in &mut items {
        item.sources = sources(db, &names, &item.id, at)?;
    }
    Ok(items)
}

pub fn shelf(db: &Connection, reader: &str, space: &Space, at: Option<&Fence>) -> Result<Shelf> {
    let items: i64 = db.query_row_cached(
        "SELECT count(*) FROM ai_memory WHERE principal_id=? AND space=? AND space_id=?",
        [reader, space.kind(), space.id()],
        |r| r.get(0),
    )?;
    let archived_chats = db.query_row_cached(
        "SELECT count(*) FROM ai_thread WHERE principal_id=? AND book_id=? AND archived=1",
        [reader, book_of(space)],
        |r| r.get(0),
    )?;
    let known = match at {
        Some(at) => known(db, reader, space, at)?,
        None => Vec::new(),
    };
    Ok(Shelf {
        later: items - i64::try_from(known.len()).unwrap_or(i64::MAX),
        known,
        archived_chats,
    })
}

struct Held {
    id: String,
    text: String,
    learned: String,
    by_reader: bool,
}

fn held(db: &Connection, reader: &str, space: &Space) -> Result<Vec<Held>> {
    let mut statement = db.prepare_cached(
        "SELECT id,text,learned,by_reader FROM ai_memory WHERE principal_id=? AND space=? AND space_id=?
            ORDER BY by_reader, updated_at, rowid",
    )?;
    let rows = statement.query_map([reader, space.kind(), space.id()], |r| {
        Ok(Held {
            id: r.get(0)?,
            text: r.get(1)?,
            learned: r.get(2)?,
            by_reader: r.get::<_, i64>(3)? != 0,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn teachable(db: &Connection, ledger: &Ledger) -> Result<()> {
    let refused = Err(Error::Failure("memory_forgotten"));
    let silenced: bool = db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM ai_message WHERE thread_id=? AND kept_out=1)",
        [&ledger.thread],
        |r| r.get(0),
    )?;
    if silenced {
        return refused;
    }
    for cite in &ledger.cites {
        let heard: bool = db.query_row_cached(
            "SELECT EXISTS (SELECT 1 FROM ai_message WHERE id=? AND kept_out=0)",
            [&cite.message],
            |r| r.get(0),
        )?;
        if !heard {
            return refused;
        }
    }
    for item in &ledger.items {
        let there: bool = db.query_row_cached("SELECT EXISTS (SELECT 1 FROM ai_memory WHERE id=?)", [item], |r| {
            r.get(0)
        })?;
        if !there {
            return refused;
        }
    }
    Ok(())
}

fn add_source(db: &Connection, item: &str, message: &str) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO ai_memory_source(memory_id,message_id) VALUES(?,?)",
        [item, message],
    )?;
    Ok(())
}

fn set_place(db: &Connection, item: &str, edition: &str, (section, offset): Spot) -> Result<()> {
    db.execute("DELETE FROM ai_place WHERE subject='item' AND subject_id=?", [item])?;
    db.execute(
        "INSERT INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own) VALUES('item',?,?,?,?,1)",
        params![item, edition, section, offset],
    )?;
    Ok(())
}

struct New<'a> {
    reader: &'a str,
    space: &'a Space,
    text: &'a str,
    kind: &'static str,
    question: &'a str,
    edition: &'a str,
    place: Spot,
    now: i64,
}

fn insert(db: &Connection, id: String, new: &New<'_>) -> Result<String> {
    db.execute(
        "INSERT INTO ai_memory(id,principal_id,space,space_id,kind,text,learned,created_at,updated_at)
            VALUES(?1,?2,?3,?4,?5,?6,?6,?7,?7)",
        params![
            id,
            new.reader,
            new.space.kind(),
            new.space.id(),
            new.kind,
            new.text,
            new.now
        ],
    )?;
    add_source(db, &id, new.question)?;
    set_place(db, &id, new.edition, new.place)?;
    Ok(id)
}

fn reword(db: &Connection, item: &str, new: &New<'_>) -> Result<String> {
    db.execute("DELETE FROM ai_memory WHERE id=?", [item])?;
    insert(db, item.to_owned(), new)
}

fn drop_for_good(db: &Connection, reader: &str, item: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES(?,'item',?,?)",
        params![reader, item, now],
    )?;
    Ok(())
}

fn absorbed(db: &Connection, new: &New<'_>, held: &[Held], in_sight: &dyn Fn(&str) -> bool) -> Result<Option<String>> {
    for item in held {
        if item.by_reader {
            let own = likeness(&item.text, new.text) != Likeness::Different;
            if own || likeness(&item.learned, new.text) != Likeness::Different {
                add_source(db, &item.id, new.question)?;
                return Ok(Some(item.id.clone()));
            }
            continue;
        }
        match likeness(&item.text, new.text) {
            Likeness::Same => {
                add_source(db, &item.id, new.question)?;
                let place = place_of(db, Subject::Item, &item.id, new.edition)?;
                if place.is_none_or(|place| new.place < place) {
                    set_place(db, &item.id, new.edition, new.place)?;
                }
                db.execute(
                    "UPDATE ai_memory SET updated_at=? WHERE id=?",
                    params![new.now, item.id],
                )?;
                return Ok(Some(item.id.clone()));
            }
            Likeness::Reworded if in_sight(&item.id) => {
                return reword(db, &item.id, new).map(Some);
            }
            Likeness::Reworded | Likeness::Different => {}
        }
    }
    Ok(None)
}

pub fn remember<C: crate::Config>(
    db: &Connection,
    space: &Space,
    ledger: &mut Ledger,
    said: Lesson<'_>,
    now: i64,
) -> Result<Told> {
    if ledger.kept >= ITEMS_PER_ANSWER {
        return Err(Error::Failure("memory_enough"));
    }
    let text = lesson(said.text)?;
    teachable(db, ledger)?;
    let reader = ledger.reader.clone();
    let book = book_of(space);
    let (edition, here) = here::<C>(db, &reader, book)?;
    let asked = place_of(db, Subject::Message, &ledger.question, &edition)?;
    let place = asked.ok_or(Error::Failure("memory_unplaced"))?.max(here);
    let at = fence::<C>(db, &reader, book)?.ok_or(Error::Failure("memory_unplaced"))?;
    let in_sight = |item: &str| {
        place_of(db, Subject::Item, item, &edition)
            .ok()
            .flatten()
            .is_some_and(|place| place <= (at.section, at.offset))
    };
    let question = ledger.question.clone();
    let new = New {
        reader: &reader,
        space,
        text: &text,
        kind: said.kind.as_str(),
        question: &question,
        edition: &edition,
        place,
        now,
    };
    let mut held = held(db, &reader, space)?;
    let mut replaced = None;
    if let Some(key) = said.replaces {
        let old = ledger.known(key).ok_or(Error::Failure("memory_not_found"))?.to_owned();
        let old = held
            .iter()
            .position(|item| item.id == old)
            .ok_or(Error::Failure("memory_not_found"))?;
        let old = held.remove(old);
        if old.by_reader {
            return Err(Error::Failure("memory_readers_words"));
        }
        replaced = Some(old.id);
    }
    let kept = if let Some(id) = absorbed(db, &new, &held, &in_sight)? {
        if let Some(old) = &replaced {
            drop_for_good(db, &reader, old, now)?;
        }
        id
    } else if let Some(old) = &replaced {
        reword(db, old, &new)?
    } else {
        if held.len() >= ITEMS_PER_BOOK {
            let oldest = held.first().filter(|item| !item.by_reader);
            drop_for_good(db, &reader, &oldest.ok_or(Error::Failure("memory_full"))?.id, now)?;
        }
        insert(db, wordperch_store::uuid()?, &new)?
    };
    let gone: Vec<String> = ledger.items.clone();
    ledger.items.clear();
    for item in gone {
        let there: bool = db.query_row_cached("SELECT EXISTS (SELECT 1 FROM ai_memory WHERE id=?)", [&item], |r| {
            r.get(0)
        })?;
        ledger.items.push(if there { item } else { kept.clone() });
    }
    ledger.kept += 1;
    let key = ledger.item(&kept);
    Ok(Told {
        json: json!({"kept": true, "key": key}),
        count: 1,
        summary: "Kept for this book's chats".to_owned(),
    })
}

pub fn space_of(db: &Connection, reader: &str, item: &str) -> Result<Space> {
    db.query_row_cached(
        "SELECT space_id FROM ai_memory WHERE id=? AND principal_id=? AND space='book'",
        [item, reader],
        |r| r.get(0),
    )
    .optional()?
    .map(Space::Book)
    .ok_or(Error::Failure("ai_known_not_found"))
}

pub fn correct<C: crate::Config>(db: &Connection, reader: &str, item: &str, text: &str, now: i64) -> Result<Known> {
    let missing = || Error::Failure("ai_known_not_found");
    let text = plain(text).map_err(|_| Error::Failure("invalid_ai_known"))?;
    let space = space_of(db, reader, item)?;
    let at = fence::<C>(db, reader, book_of(&space))?.ok_or_else(missing)?;
    let place = place_of(db, Subject::Item, item, &at.edition)?
        .filter(|place| *place <= (at.section, at.offset))
        .ok_or_else(missing)?;
    let (edition, here) = here::<C>(db, reader, book_of(&space))?;
    db.execute(
        "UPDATE ai_memory SET text=?, by_reader=1, updated_at=? WHERE id=?",
        params![text, now, item],
    )?;
    let written = here.min((at.section, at.offset));
    set_place(db, item, &edition, place.max(written))?;
    let items = known(db, reader, &space, &at)?;
    items.into_iter().find(|known| known.id == item).ok_or_else(missing)
}

fn restated(db: &Connection, reader: &str, space: &Space, item: &str) -> Result<Vec<String>> {
    let (text, learned): (String, String) =
        db.query_row_cached("SELECT text, learned FROM ai_memory WHERE id=?", [item], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut statement = db.prepare_cached(
        "SELECT m.id, m.text FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
            WHERE t.principal_id=? AND t.book_id=? AND m.kept_out=0",
    )?;
    let mut rows = statement.query([reader, book_of(space)])?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let said: String = r.get(1)?;
        if restates(&said, &text) || restates(&said, &learned) {
            found.push(r.get(0)?);
        }
    }
    Ok(found)
}

pub fn forget(db: &Connection, reader: &str, item: &str, now: i64) -> Result<()> {
    let space = space_of(db, reader, item)?;
    let mut statement = db.prepare_cached(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES(?,'message',?,?)",
    )?;
    for message in restated(db, reader, &space, item)? {
        statement.execute(params![reader, message, now])?;
    }
    db.execute(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at)
            SELECT m.principal_id, 'message', m.id, ?2 FROM ai_memory_source s JOIN ai_message q ON q.id=s.message_id
            JOIN ai_message m ON m.thread_id=q.thread_id AND m.seq>=q.seq AND m.seq<coalesce(
                (SELECT min(n.seq) FROM ai_message n WHERE n.thread_id=q.thread_id AND n.seq>q.seq AND n.role='reader'),
                q.seq+1000000)
            WHERE s.memory_id=?1",
        params![item, now],
    )?;
    drop_for_good(db, reader, item, now)
}

pub fn forget_asked(db: &Connection, ledger: &Ledger, key: &str, now: i64) -> Result<Told> {
    let missing = || Error::Failure("memory_not_found");
    let item = ledger.known(key).ok_or_else(missing)?;
    let asked: Option<String> = db
        .query_row_cached(
            "SELECT text FROM ai_message WHERE id=? AND principal_id=? AND role='reader'",
            [ledger.question.as_str(), ledger.reader.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    if !asked.is_some_and(|asked| asks_to_forget(&asked)) {
        return Err(Error::Failure("memory_not_asked"));
    }
    let text: Option<String> = db
        .query_row_cached(
            "SELECT text FROM ai_memory WHERE id=? AND principal_id=?",
            [item, ledger.reader.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    let text = text.ok_or_else(missing)?;
    forget(db, &ledger.reader, item, now)?;
    keep_out(db, &ledger.reader, &ledger.question, now)?;
    Ok(Told {
        json: json!({"forgotten": text, "note": "It is gone for good. Tell the reader, and don't bring it up again."}),
        count: 1,
        summary: "Forgotten for this book's chats".to_owned(),
    })
}

fn keep_out(db: &Connection, reader: &str, message: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES(?,'message',?,?)",
        params![reader, message, now],
    )?;
    Ok(())
}

pub(super) fn follow(db: &Connection, question: &str, answer: &str, now: i64) -> Result<()> {
    let reader: Option<String> = db
        .query_row_cached(
            "SELECT principal_id FROM ai_message WHERE id=? AND kept_out=1",
            [question],
            |r| r.get(0),
        )
        .optional()?;
    reader.map_or(Ok(()), |reader| keep_out(db, &reader, answer, now))
}

pub fn kept_out(db: &Connection, thread: &str) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT m.id FROM ai_message m WHERE m.thread_id=? AND (m.kept_out=1 OR {TELLS_PRIVATE})"
        ))?
        .query_map([thread], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn forget_all(db: &Connection, reader: &str, space: &Space, now: i64) -> Result<()> {
    let latest: i64 = db.query_row_cached(
        "SELECT max(?3, coalesce((SELECT max(m.created_at) FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
                WHERE t.principal_id=?1 AND t.book_id=?2),0),
            coalesce((SELECT max(created_at) FROM ai_memory WHERE principal_id=?1 AND space='book' AND space_id=?2),0))",
        params![reader, book_of(space), now],
        |r| r.get(0),
    )?;
    db.execute(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES(?,'book',?,?)",
        params![reader, book_of(space), latest],
    )?;
    Ok(())
}
