use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params, params_from_iter};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{Film, Found, Identity, Link, Named, Relation, Saved, Subject, Wanted};

use crate::works::{self, COLUMNS, Work};

const COUNTS: &str = "(SELECT count(*) FROM screen_copies c WHERE c.work=w.id),
    (SELECT count(*) FROM screen_copies c JOIN video_items t ON t.source=c.source AND t.parent=c.item
     WHERE c.work=w.id AND t.kind='CLIP' AND t.clip='TRAILER')";
const MOST_SUGGESTED: u32 = 3;

pub(crate) const ABOUT_BOOK: &str = "l.book_work=?1 OR l.book_work IN (SELECT alias FROM work_alias WHERE work_id=?1)";
pub(crate) const ABOUT_SERIES: &str = "l.connection_id=?1 AND l.book_series=?2";

type Counted = (Work, u32, u32);

fn counted(row: &Row<'_>) -> rusqlite::Result<Counted> {
    Ok((works::work(row)?, row.get(4)?, row.get(5)?))
}

fn film(db: &Connection, (work, copies, trailers): Counted) -> Result<Film> {
    Ok(Film {
        identity: Identity {
            kind: work.kind,
            title: work.title,
            year: work.year,
            identifiers: works::identifiers(db, &work.id)?,
        },
        id: work.id,
        copies,
        trailers,
    })
}

fn films(db: &Connection, query: &str, values: Vec<Value>) -> Result<Vec<Film>> {
    let mut query = db.prepare_cached(query)?;
    let rows: Vec<Counted> = query
        .query_map(params_from_iter(values), counted)?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter().map(|row| film(db, row)).collect()
}

fn suggested(db: &Connection, found: &Film) -> Result<Vec<Film>> {
    if found.copies > 0 {
        return Ok(Vec::new());
    }
    let query = format!(
        "SELECT {COLUMNS}, {COUNTS} FROM screen_works w WHERE w.name=?1 AND w.kind=?2 AND w.id<>?3
         AND (?4 IS NULL OR w.year IS NULL OR w.year=?4) AND EXISTS(SELECT 1 FROM screen_copies c WHERE c.work=w.id)
         ORDER BY w.year DESC, w.id LIMIT ?5"
    );
    let values = vec![
        works::name(&found.identity.title).into(),
        found.identity.kind.name().to_owned().into(),
        found.id.clone().into(),
        found.identity.year.map(i64::from).into(),
        i64::from(MOST_SUGGESTED).into(),
    ];
    films(db, &query, values)
}

fn about(subject: &Subject) -> (&'static str, Vec<String>) {
    match subject {
        Subject::Book(book) => (ABOUT_BOOK, vec![book.clone()]),
        Subject::Series { connection, series } => (ABOUT_SERIES, vec![connection.clone(), series.clone()]),
    }
}

pub(crate) fn works_of(db: &Connection, subject: &Subject) -> Result<Vec<(String, Relation, Work)>> {
    let (about, values) = about(subject);
    let mut query = db.prepare_cached(&format!(
        "SELECT {COLUMNS}, l.id, l.relation FROM screen_links l JOIN screen_works w ON w.id=l.work
         WHERE ({about}) AND l.state='CONFIRMED' ORDER BY l.decided_at, l.id"
    ))?;
    let rows = query.query_map(params_from_iter(values), |row| {
        let relation: String = row.get(5)?;
        let relation = Relation::named(&relation).unwrap_or(Relation::Adaptation);
        Ok((row.get(4)?, relation, works::work(row)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn of(db: &Connection, subjects: &[Subject]) -> Result<Vec<Link>> {
    let mut out = Vec::new();
    for subject in subjects {
        for (id, relation, work) in works_of(db, subject)? {
            let query = format!("SELECT {COLUMNS}, {COUNTS} FROM screen_works w WHERE w.id=?");
            let film = film(db, db.query_row_cached(&query, [&work.id], counted)?)?;
            out.push(Link {
                id,
                subject: subject.clone(),
                relation,
                suggested: suggested(db, &film)?,
                film,
            });
        }
    }
    Ok(out)
}

pub(crate) fn search(db: &Connection, words: &str, most: u32) -> Result<Found> {
    let name = works::name(words);
    let words: Vec<&str> = name.split(' ').filter(|word| !word.is_empty()).take(8).collect();
    let mut values: Vec<Value> = vec![(i64::from(most) + 1).into()];
    let mut matching = String::new();
    for (index, word) in words.iter().enumerate() {
        let place = (index + 2).to_string();
        matching.extend([" AND instr(w.name || ' ' || COALESCE(w.year, ''), ?", &place, ")>0"]);
        values.push((*word).to_owned().into());
    }
    let query = format!(
        "SELECT {COLUMNS}, {COUNTS} FROM screen_works w WHERE w.kind IN ('FILM', 'SERIES'){matching}
         ORDER BY w.name, w.year, w.id LIMIT ?1"
    );
    let mut films = films(db, &query, values)?;
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let more = films.len() > most;
    films.truncate(most);
    Ok(Found { films, more })
}

fn chosen(tx: &Transaction<'_>, wanted: &Wanted, now: i64) -> Result<Option<String>> {
    match &wanted.film {
        Named::Known(id) => {
            let Some(work) = works::find(tx, id)? else {
                return Ok(None);
            };
            works::remember_name(tx, &work.id)?;
            Ok(Some(work.id))
        }
        Named::Typed(film) => {
            let Some(work) = works::known_by(tx, film)? else {
                return works::create(tx, film, now).map(Some);
            };
            if !works::has_copies(tx, &work.id)? {
                works::rename(tx, &work.id, film)?;
                works::forget_identifiers(tx, &work.id)?;
            }
            if !works::clash(tx, &work.id, &film.identifiers)? {
                works::recognise(tx, &work.id, &film.identifiers)?;
            }
            Ok(Some(work.id))
        }
    }
}

fn taken(tx: &Transaction<'_>, subject: &Subject, work: &str, but: Option<&str>) -> Result<bool> {
    let mut linked = works_of(tx, subject)?.into_iter();
    Ok(linked.any(|(id, _, other)| other.id == work && but != Some(id.as_str())))
}

pub(crate) fn add(
    tx: &Transaction<'_>,
    id: &str,
    subject: &Subject,
    wanted: &Wanted,
    by: &str,
    now: i64,
) -> Result<Saved> {
    let Some(work) = chosen(tx, wanted, now)? else {
        return Ok(Saved::NoSuchFilm);
    };
    if taken(tx, subject, &work, None)? {
        return Ok(Saved::Already);
    }
    let (book, connection, series) = match subject {
        Subject::Book(book) => (Some(book), None, None),
        Subject::Series { connection, series } => (None, Some(connection), Some(series)),
    };
    tx.execute(
        "INSERT INTO screen_links(id, book_work, connection_id, book_series, work, relation, said_by, state,
             decided_by, decided_at)
         VALUES (?, ?, ?, ?, ?, ?, 'admin', 'CONFIRMED', ?, ?)",
        params![id, book, connection, series, work, wanted.relation.name(), by, now],
    )?;
    Ok(Saved::Link(id.to_owned()))
}

fn stored(db: &Connection, id: &str) -> Result<Option<(Subject, String)>> {
    let found = db.query_row_cached(
        "SELECT book_work, connection_id, book_series, work FROM screen_links WHERE id=?",
        [id],
        |row| {
            let subject = match row.get(0)? {
                Some(book) => Subject::Book(book),
                None => Subject::Series {
                    connection: row.get(1)?,
                    series: row.get(2)?,
                },
            };
            Ok((subject, row.get(3)?))
        },
    );
    Ok(found.optional()?)
}

pub(crate) fn relink(tx: &Transaction<'_>, id: &str, wanted: &Wanted, by: &str, now: i64) -> Result<Saved> {
    let Some((subject, before)) = stored(tx, id)? else {
        return Ok(Saved::NoSuchLink);
    };
    let Some(work) = chosen(tx, wanted, now)? else {
        return Ok(Saved::NoSuchFilm);
    };
    if taken(tx, &subject, &work, Some(id))? {
        return Ok(Saved::Already);
    }
    if matches!(wanted.film, Named::Known(_)) && work != before && !works::has_copies(tx, &before)? {
        let typed = works::identifiers(tx, &before)?;
        if !works::clash(tx, &work, &typed)? {
            works::recognise(tx, &work, &typed)?;
        }
    }
    tx.execute(
        "UPDATE screen_links SET work=?2, relation=?3, said_by='admin', state='CONFIRMED', decided_by=?4, decided_at=?5
         WHERE id=?1",
        params![id, work, wanted.relation.name(), by, now],
    )?;
    works::drop_unused(tx)?;
    Ok(Saved::Link(id.to_owned()))
}

pub(crate) fn remove(tx: &Transaction<'_>, id: &str) -> Result<bool> {
    let removed = tx.execute("DELETE FROM screen_links WHERE id=?", [id])? == 1;
    works::drop_unused(tx)?;
    Ok(removed)
}
