use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_sources_api::Subject;
use wordperch_sources_api::books::{Book, Choice, Known, Lookup, MOST_OFFERED, Offer, Offered};
use wordperch_sources_api::records::BookRecord;
use wordperch_sources_api::source::Introduction;
use wordperch_store::{CachedReads as _, Error, Result, uuid};

use super::judging::share_a_number;
use super::{Held, Kept, Outcome, awake, findings, held, keep, to_ask};
use crate::order;

const UNREADABLE: Error = Error::Internal("what a source offered could not be written");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Written {
    id: String,
    source: String,
    record: BookRecord,
}

#[derive(Debug)]
struct State {
    known: Known,
    filling: bool,
    asked: bool,
    question: Option<(String, Vec<Written>)>,
    search: Option<(String, Vec<Written>)>,
}

fn state(db: &Connection, book: Book<'_>) -> rusqlite::Result<Option<State>> {
    let read = |id: Option<String>, text: Option<String>| {
        id.zip(text)
            .map(|(id, text)| (id, serde_json::from_str(&text).unwrap_or_default()))
    };
    db.query_row_cached(
        "SELECT state, filling, asked, question_id, question, search_id, search FROM book_lookup
         WHERE connection_id=? AND book=?",
        [book.connection, book.id],
        |r| {
            Ok(State {
                known: Known::named(&r.get::<_, String>(0)?).unwrap_or(Known::Unknown),
                filling: r.get(1)?,
                asked: r.get(2)?,
                question: read(r.get(3)?, r.get(4)?),
                search: read(r.get(5)?, r.get(6)?),
            })
        },
    )
    .optional()
}

pub(super) fn left(db: &Connection, book: Book<'_>) -> rusqlite::Result<bool> {
    Ok(state(db, book)?.is_some_and(|state| state.known == Known::Left))
}

pub(super) fn begin(db: &Connection, book: Book<'_>) -> rusqlite::Result<()> {
    db.prepare_cached(
        "INSERT INTO book_lookup(connection_id, book, state) VALUES(?,?,'looking') ON CONFLICT DO NOTHING",
    )?
    .execute([book.connection, book.id])?;
    Ok(())
}

pub(super) fn waiting(
    db: &Connection,
    connection: &str,
    books: &[String],
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Vec<String>> {
    let awake = awake(db, sources, now)?;
    let mut answers: HashMap<String, HashMap<String, i64>> = HashMap::new();
    let mut known = db.prepare_cached("SELECT book, source, again_at FROM book_answer WHERE connection_id=?")?;
    let mut rows = known.query([connection])?;
    while let Some(row) = rows.next()? {
        answers.entry(row.get(0)?).or_default().insert(row.get(1)?, row.get(2)?);
    }
    let named = |state: Known| -> rusqlite::Result<HashSet<String>> {
        db.prepare_cached("SELECT book FROM book_lookup WHERE connection_id=? AND state=?")?
            .query_map([connection, state.name()], |r| r.get(0))?
            .collect()
    };
    let (looking, left) = (named(Known::Looking)?, named(Known::Left)?);
    let waits = |book: &&String| {
        let known = answers.get(*book);
        let asks = |source: &&Introduction| {
            let again = known.and_then(|known| known.get(&source.id));
            again.is_none_or(|again| *again <= now)
        };
        looking.contains(*book) || (!left.contains(*book) && awake.iter().any(asks))
    };
    Ok(books.iter().filter(waits).cloned().collect())
}

fn offered(rows: &[Held], order: &[String]) -> Vec<Written> {
    let mut offered: Vec<Written> = Vec::new();
    for id in order {
        let doubtful = rows
            .iter()
            .filter(|row| row.source == *id && row.outcome == Outcome::Unsure);
        for record in doubtful.flat_map(|row| &row.records) {
            let new = offered.iter().all(|known| !share_a_number(&known.record, record));
            if new && offered.len() < MOST_OFFERED {
                offered.push(Written {
                    id: format!("r{}", offered.len() + 1),
                    source: id.clone(),
                    record: record.clone(),
                });
            }
        }
    }
    offered
}

fn text(books: &[Written]) -> Result<String> {
    serde_json::to_string(books).map_err(|_| UNREADABLE)
}

fn unreached(db: &Connection, book: Book<'_>, sources: &[&Introduction], now: i64) -> rusqlite::Result<Vec<Held>> {
    let (rows, on) = (held(db, book)?, order::enabled(db, Subject::Books)?);
    let mut missed = false;
    for source in sources.iter().filter(|source| source.books.is_some()) {
        let new = rows.iter().all(|row| row.source != source.id);
        if new && on.contains(&source.id) && order::allowance(db, source, now)? == 0 {
            let kept = Kept {
                source: &source.id,
                version: "",
                outcome: Outcome::Failed,
                records: &[],
                chosen: false,
                tried: false,
                again_at: now,
            };
            keep(db, book, &kept, now)?;
            missed = true;
        }
    }
    if missed { held(db, book) } else { Ok(rows) }
}

pub(super) fn settle(
    db: &Connection,
    book: Book<'_>,
    sources: &[&Introduction],
    may_ask: bool,
    now: i64,
) -> Result<Known> {
    begin(db, book)?;
    let Some(before) = state(db, book)?.filter(|state| state.known != Known::Left) else {
        return Ok(Known::Left);
    };
    let rows = unreached(db, book, sources, now)?;
    let more = !to_ask(&rows, &awake(db, sources, now)?, now).is_empty();
    let offers = offered(&rows, &order::enabled(db, Subject::Books)?);
    let open = before.question.is_some();
    let known = if !findings(db, book)?.is_empty() {
        Known::Certain
    } else if more {
        Known::Looking
    } else if !offers.is_empty() && (open || (may_ask && !before.asked)) {
        Known::Asking
    } else {
        Known::Unknown
    };
    let question = match before.question {
        _ if known != Known::Asking => None,
        Some(same) if same.1 == offers => Some(same),
        _ => Some((uuid()?, offers)),
    };
    let (id, written) = match &question {
        Some((id, offers)) => (Some(id), Some(text(offers)?)),
        None => (None, None),
    };
    db.prepare_cached(
        "UPDATE book_lookup SET state=?3, filling=?4, asked=max(asked, ?5), question_id=?6, question=?7
         WHERE connection_id=?1 AND book=?2",
    )?
    .execute(params![
        book.connection,
        book.id,
        known.name(),
        known == Known::Certain && more,
        question.is_some(),
        id,
        written,
    ])?;
    Ok(known)
}

pub(super) fn names(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare_cached("SELECT source, name FROM source_state")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

fn named(db: &Connection, books: Vec<Written>) -> rusqlite::Result<Vec<Offered>> {
    let names: HashMap<String, String> = names(db)?.into_iter().collect();
    let known = |written: Written| {
        let name = names.get(&written.source)?.clone();
        Some(Offered {
            id: written.id,
            name,
            source: written.source,
            record: written.record,
        })
    };
    Ok(books.into_iter().filter_map(known).collect())
}

pub(super) fn lookup(db: &Connection, book: Book<'_>) -> rusqlite::Result<Option<Lookup>> {
    let Some(state) = state(db, book)? else {
        return Ok(None);
    };
    let question = match state.question {
        Some((id, books)) => Some(Offer {
            id,
            books: named(db, books)?,
        }),
        None => None,
    };
    let (rows, on) = (held(db, book)?, order::enabled(db, Subject::Books)?);
    let quiet = |id: &String| {
        rows.iter()
            .any(|row| row.source == *id && row.outcome == Outcome::Failed)
    };
    let names: HashMap<String, String> = names(db)?.into_iter().collect();
    let silent: Vec<String> = on
        .iter()
        .filter(|id| quiet(id))
        .filter_map(|id| names.get(id).cloned())
        .collect();
    let heard = |row: &Held| !matches!(row.outcome, Outcome::Failed | Outcome::NoWay);
    Ok(Some(Lookup {
        nobody_answered: !silent.is_empty() && !rows.iter().any(heard),
        silent,
        known: state.known,
        filling: state.filling,
        asked: state.asked,
        question,
    }))
}

pub(super) fn offer(db: &Connection, book: Book<'_>, found: Vec<(String, Vec<BookRecord>)>) -> Result<Offer> {
    begin(db, book)?;
    let mut books: Vec<Written> = Vec::new();
    for (source, records) in found {
        for record in records {
            books.push(Written {
                id: format!("r{}", books.len() + 1),
                source: source.clone(),
                record,
            });
        }
    }
    let id = uuid()?;
    db.prepare_cached("UPDATE book_lookup SET search_id=?3, search=?4 WHERE connection_id=?1 AND book=?2")?
        .execute(params![book.connection, book.id, id, text(&books)?])?;
    let books = named(db, books)?;
    Ok(Offer { id, books })
}

pub(super) fn choose(db: &Connection, book: Book<'_>, offer: &str, chosen: Option<&str>, now: i64) -> Result<Choice> {
    let Some(state) = state(db, book)? else {
        return Ok(Choice::NoSuchOffer);
    };
    let is_question = state.question.as_ref().is_some_and(|(id, _)| id == offer);
    let offers = [state.question, state.search].into_iter().flatten();
    let Some((_, books)) = offers.into_iter().find(|(id, _)| id == offer) else {
        return Ok(Choice::NoSuchOffer);
    };
    let next = match chosen {
        Some(id) => {
            let Some(taken) = books.into_iter().find(|one| one.id == id) else {
                return Ok(Choice::NotOffered);
            };
            take(db, book, taken, now)?;
            Known::Looking
        }
        None if is_question => {
            db.prepare_cached(
                "UPDATE book_answer SET outcome='nothing', records='[]' WHERE connection_id=? AND book=? AND outcome='unsure'",
            )?
            .execute([book.connection, book.id])?;
            Known::Unknown
        }
        None => {
            db.prepare_cached("UPDATE book_lookup SET search_id=NULL, search=NULL WHERE connection_id=? AND book=?")?
                .execute([book.connection, book.id])?;
            return Ok(Choice::Done);
        }
    };
    db.prepare_cached(
        "UPDATE book_lookup SET state=?3, filling=0, asked=max(asked, ?4), question_id=NULL, question=NULL,
            search_id=NULL, search=NULL WHERE connection_id=?1 AND book=?2",
    )?
    .execute(params![book.connection, book.id, next.name(), is_question])?;
    Ok(Choice::Done)
}

fn take(db: &Connection, book: Book<'_>, taken: Written, now: i64) -> rusqlite::Result<()> {
    db.prepare_cached("DELETE FROM book_answer WHERE connection_id=? AND book=?")?
        .execute([book.connection, book.id])?;
    let kept = Kept {
        source: &taken.source,
        version: "",
        outcome: Outcome::Candidate,
        records: &[taken.record],
        chosen: true,
        tried: false,
        again_at: now,
    };
    keep(db, book, &kept, now)
}

pub(super) fn again(db: &Connection, book: Book<'_>, everything: bool) -> rusqlite::Result<()> {
    db.prepare_cached(
        "UPDATE book_answer SET again_at=0, tried=0 WHERE connection_id=?1 AND book=?2 AND (?3 OR outcome<>'found')",
    )?
    .execute(params![book.connection, book.id, everything])?;
    db.prepare_cached(
        "UPDATE book_lookup SET state='looking', filling=0, asked=CASE state WHEN 'asking' THEN 0 ELSE asked END,
            question_id=NULL, question=NULL
         WHERE connection_id=?1 AND book=?2 AND (state IN ('asking', 'unknown') OR (?3 AND state='left'))",
    )?
    .execute(params![book.connection, book.id, everything])?;
    Ok(())
}

pub(super) fn leave(db: &Connection, book: Book<'_>) -> rusqlite::Result<()> {
    db.prepare_cached("DELETE FROM book_answer WHERE connection_id=? AND book=?")?
        .execute([book.connection, book.id])?;
    db.prepare_cached(
        "INSERT INTO book_lookup(connection_id, book, state) VALUES(?,?,'left')
         ON CONFLICT DO UPDATE SET state='left', filling=0, question_id=NULL, question=NULL, search_id=NULL, search=NULL",
    )?
    .execute([book.connection, book.id])?;
    Ok(())
}

pub(super) fn answered_books(db: &Connection, connection: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT book FROM book_lookup WHERE connection_id=? ORDER BY book")?
        .query_map([connection], |r| r.get(0))?
        .collect()
}

pub(super) fn keep_only(db: &Connection, connection: &str, books: &[String]) -> rusqlite::Result<()> {
    let books = serde_json::json!(books).to_string();
    db.prepare_cached(
        "DELETE FROM book_answer WHERE connection_id=? AND book NOT IN (SELECT value FROM json_each(?))",
    )?
    .execute([connection, books.as_str()])?;
    db.prepare_cached(
        "DELETE FROM book_lookup WHERE connection_id=? AND book NOT IN (SELECT value FROM json_each(?))",
    )?
    .execute([connection, books.as_str()])?;
    Ok(())
}
