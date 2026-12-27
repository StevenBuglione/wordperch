use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, named_params, params};
use serde_json::json;
use wordperch_intelligence_api::rules::book_tools::Told;
use wordperch_intelligence_api::rules::spaces::{
    LATER_TITLE, Likeness, asks_to_forget, lesson, likeness, plain, restates,
};
use wordperch_intelligence_api::spaces::{
    Fence, ITEMS_PER_ANSWER, ITEMS_PER_BOOK, Known, Ledger, Lesson, Mark, Shelf, Shut, Sight, Source, Space, Subject,
};
use wordperch_store::{CachedReads as _, Error, Result};

use crate::threads::names::{Among, Names};

use super::places::{here, place_of};
use super::sight::{IN_REACH, TELLS_SHUT};
use super::{FENCE, TELLS_PRIVATE, TITLED, books_of, books_of_chat, fences, inside, private_items, sight};

fn sources(db: &Connection, names: &Names, item: &str, at: &[Fence]) -> Result<Vec<Source>> {
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT t.id, m.id, {TITLED} FROM ai_memory_source s
            JOIN ai_message m ON m.id=s.message_id JOIN ai_thread t ON t.id=m.thread_id
            WHERE s.memory_id=:item ORDER BY m.created_at DESC, m.seq DESC"
    ))?;
    let found = statement.query_map(named_params! {":item": item, ":fences": fences(at)}, |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?;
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

fn known(db: &Connection, reader: &str, space: &Space, at: &[Fence]) -> Result<Vec<Known>> {
    let mut statement = db.prepare_cached(&format!(
        "WITH {FENCE} SELECT k.id,k.text,k.kind,k.by_reader,k.created_at,k.updated_at FROM ai_memory k
            WHERE k.principal_id=:reader AND k.space=:space AND k.space_id=:id AND {IN_REACH}
            ORDER BY k.updated_at DESC, k.rowid DESC"
    ))?;
    let rows = statement.query_map(
        named_params! {
            ":reader": reader, ":space": space.kind(), ":id": space.id(), ":fences": fences(at),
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
    let names = Names::read(db, reader, Among::Space(space))?;
    for item in &mut items {
        item.sources = sources(db, &names, &item.id, at)?;
    }
    Ok(items)
}

pub fn shelf(db: &Connection, reader: &str, space: &Space, at: &Sight) -> Result<Shelf> {
    let items: i64 = db.query_row_cached(
        "SELECT count(*) FROM ai_memory WHERE principal_id=? AND space=? AND space_id=?",
        [reader, space.kind(), space.id()],
        |r| r.get(0),
    )?;
    let archived_chats = db.query_row_cached(
        &format!(
            "SELECT count(*) FROM ai_thread t WHERE t.principal_id=:reader AND {} AND t.archived=1",
            inside(space)
        ),
        named_params! {":reader": reader, ":space": space.id()},
        |r| r.get(0),
    )?;
    let mut known = known(db, reader, space, &at.fences)?;
    let later = items - i64::try_from(known.len()).unwrap_or(i64::MAX);
    if !at.shut.is_empty() {
        let closed = private_items(db, reader, space, &at.shut)?;
        known.retain(|item| !closed.contains(&item.id));
    }
    Ok(Shelf {
        later,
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

fn set_places(db: &Connection, item: &str, marks: &[Mark]) -> Result<()> {
    db.execute("DELETE FROM ai_place WHERE subject='item' AND subject_id=?", [item])?;
    let mut statement = db.prepare_cached(
        "INSERT OR IGNORE INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own,book_id)
            VALUES('item',?,?,?,?,1,?)",
    )?;
    for mark in marks {
        if let Some((section, offset)) = mark.place {
            statement.execute(params![item, mark.edition, section, offset, mark.book])?;
        }
    }
    Ok(())
}

fn rests_on(db: &Connection, item: &str) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached("SELECT DISTINCT book_id FROM ai_place WHERE subject='item' AND subject_id=?")?
        .query_map([item], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn sooner(db: &Connection, item: &str, marks: &[Mark]) -> Result<bool> {
    let books = rests_on(db, item)?;
    for mark in marks {
        let sooner = match place_of(db, Subject::Item, item, &mark.edition)? {
            Some(place) => mark.place <= Some(place),
            None => books.is_empty() || books.contains(&mark.book),
        };
        if !sooner {
            return Ok(false);
        }
    }
    Ok(true)
}

struct New<'a> {
    reader: &'a str,
    space: &'a Space,
    text: &'a str,
    kind: &'static str,
    question: &'a str,
    places: &'a [Mark],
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
    set_places(db, &id, new.places)?;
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
                if sooner(db, &item.id, new.places)? {
                    set_places(db, &item.id, new.places)?;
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

fn held_here(db: &Connection, thread: &str, space: &Space) -> Result<bool> {
    Ok(db.query_row_cached(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM ai_thread t WHERE t.id=:thread AND {})",
            inside(space)
        ),
        named_params! {":thread": thread, ":space": space.id()},
        |r| r.get(0),
    )?)
}

fn learned<C: crate::Config>(db: &Connection, reader: &str, question: &str, books: &[String]) -> Result<Vec<Mark>> {
    let mut marks = super::furthest::<C>(db, reader, books)?;
    for mark in &mut marks {
        let asked = place_of(db, Subject::Message, question, &mark.edition)?;
        mark.place = mark.place.max(Some(asked.ok_or(Error::Failure("memory_unplaced"))?));
    }
    Ok(marks)
}

const fn kept_for(space: &Space) -> &'static str {
    match space {
        Space::Book(_) => "Kept for this book's chats",
        Space::Project(_) => "Kept for this project's chats",
    }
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
    if !held_here(db, &ledger.thread, space)? {
        return Err(Error::Failure("memory_unplaced"));
    }
    let books = books_of_chat(db, &reader, &ledger.thread)?;
    let places = learned::<C>(db, &reader, &ledger.question, &books)?;
    let at = sight::<C>(db, &reader, &books_of(db, &reader, space)?)?;
    let in_sight = |item: &str| sight::known(db, item, &at.fences).unwrap_or(false);
    let question = ledger.question.clone();
    let new = New {
        reader: &reader,
        space,
        text: &text,
        kind: said.kind.as_str(),
        question: &question,
        places: &places,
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
        summary: kept_for(space).to_owned(),
    })
}

pub fn space_of(db: &Connection, reader: &str, item: &str) -> Result<Space> {
    let found: Option<(String, String)> = db
        .query_row_cached(
            "SELECT space, space_id FROM ai_memory WHERE id=? AND principal_id=?",
            [item, reader],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (kind, id) = found.ok_or(Error::Failure("ai_known_not_found"))?;
    Ok(if kind == "project" {
        Space::Project(id)
    } else {
        Space::Book(id)
    })
}

pub fn correct<C: crate::Config>(db: &Connection, reader: &str, item: &str, text: &str, now: i64) -> Result<Known> {
    let missing = || Error::Failure("ai_known_not_found");
    let text = plain(text).map_err(|_| Error::Failure("invalid_ai_known"))?;
    let space = space_of(db, reader, item)?;
    let books = books_of(db, reader, &space)?;
    let at = sight::<C>(db, reader, &books)?.fences;
    if !sight::known(db, item, &at)? {
        return Err(missing());
    }
    db.execute(
        "UPDATE ai_memory SET text=?, by_reader=1, updated_at=? WHERE id=?",
        params![text, now, item],
    )?;
    let mut marks = Vec::with_capacity(at.len());
    for fence in &at {
        let (edition, here) = here::<C>(db, reader, &fence.book)?;
        let written = here.min((fence.section, fence.offset));
        let place = place_of(db, Subject::Item, item, &edition)?;
        marks.push(Mark {
            subject: Subject::Item,
            id: item.to_owned(),
            book: fence.book.clone(),
            edition,
            place: place.max(Some(written)),
            own: true,
        });
    }
    set_places(db, item, &marks)?;
    let items = known(db, reader, &space, &at)?;
    items.into_iter().find(|known| known.id == item).ok_or_else(missing)
}

fn restated(db: &Connection, reader: &str, space: &Space, item: &str) -> Result<Vec<String>> {
    let (text, learned): (String, String) =
        db.query_row_cached("SELECT text, learned FROM ai_memory WHERE id=?", [item], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut statement = db.prepare_cached(&format!(
        "SELECT m.id, m.text FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
            WHERE t.principal_id=:reader AND {} AND m.kept_out=0",
        inside(space)
    ))?;
    let mut rows = statement.query(named_params! {":reader": reader, ":space": space.id()})?;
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
        summary: if ledger.team.is_some() {
            "Forgotten for this project's chats"
        } else {
            "Forgotten for this book's chats"
        }
        .to_owned(),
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

pub fn told_of(db: &Connection, thread: &str, shut: &[Shut]) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT m.id FROM ai_message m WHERE m.thread_id=:thread AND {TELLS_SHUT}"
        ))?
        .query_map(named_params! {":thread": thread, ":shut": sight::shut(shut)}, |r| {
            r.get(0)
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn rehome(db: &Connection, thread: &str, from: Option<&Space>, to: Option<&Space>) -> Result<()> {
    let Some(from) = from else {
        return Ok(());
    };
    let own = "FROM ai_memory_source s JOIN ai_message m ON m.id=s.message_id WHERE s.memory_id=ai_memory.id";
    let only = format!(
        "space=:kind AND space_id=:space AND EXISTS (SELECT 1 {own} AND m.thread_id=:thread)
            AND NOT EXISTS (SELECT 1 {own} AND m.thread_id<>:thread)"
    );
    let shared = "DELETE FROM ai_memory_source WHERE message_id IN (SELECT id FROM ai_message WHERE thread_id=:thread)
        AND memory_id IN (SELECT k.id FROM ai_memory k WHERE k.space=:kind AND k.space_id=:space
            AND EXISTS (SELECT 1 FROM ai_memory_source s JOIN ai_message m ON m.id=s.message_id
                WHERE s.memory_id=k.id AND m.thread_id<>:thread))";
    db.execute(
        shared,
        named_params! {":kind": from.kind(), ":space": from.id(), ":thread": thread},
    )?;
    if let Some(to) = to {
        db.execute(
            &format!("UPDATE ai_memory SET space=:to, space_id=:home WHERE {only}"),
            named_params! {
                ":kind": from.kind(), ":space": from.id(), ":thread": thread, ":to": to.kind(), ":home": to.id(),
            },
        )?;
    } else {
        db.execute(
            &format!("DELETE FROM ai_memory WHERE {only}"),
            named_params! {":kind": from.kind(), ":space": from.id(), ":thread": thread},
        )?;
    }
    Ok(())
}

pub fn forget_all(db: &Connection, reader: &str, space: &Space, now: i64) -> Result<()> {
    let latest: i64 = db.query_row_cached(
        &format!(
            "SELECT max(:now, coalesce((SELECT max(m.created_at) FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
                WHERE t.principal_id=:reader AND {}),0), coalesce((SELECT max(created_at) FROM ai_memory
                WHERE principal_id=:reader AND space=:kind AND space_id=:space),0))",
            inside(space)
        ),
        named_params! {":now": now, ":reader": reader, ":kind": space.kind(), ":space": space.id()},
        |r| r.get(0),
    )?;
    db.execute(
        "INSERT OR REPLACE INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES(?,?,?,?)",
        params![reader, space.kind(), space.id(), latest],
    )?;
    Ok(())
}
