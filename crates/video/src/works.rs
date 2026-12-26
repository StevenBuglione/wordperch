use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};
use wordperch_core::names::filed_title;
use wordperch_store::{CachedReads as _, Result, uuid};
use wordperch_video_api::{Identifier, Identity, Kind, NAME};

pub(crate) const COLUMNS: &str = "w.id, w.kind, w.title, w.year";

#[derive(Debug, Clone)]
pub(crate) struct Work {
    pub(crate) id: String,
    pub(crate) kind: Kind,
    pub(crate) title: String,
    pub(crate) year: Option<u16>,
}

pub(crate) fn work(row: &Row<'_>) -> rusqlite::Result<Work> {
    let kind: String = row.get(1)?;
    Ok(Work {
        id: row.get(0)?,
        kind: Kind::named(&kind).unwrap_or(Kind::Film),
        title: row.get(2)?,
        year: row.get(3)?,
    })
}

pub(crate) fn name(title: &str) -> String {
    let small = title.to_lowercase();
    let words = small.split(|letter: char| !letter.is_alphanumeric());
    let name = words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if name.is_empty() { small } else { name }
}

fn said(title: &str, year: Option<u16>) -> Identifier {
    Identifier {
        kind: NAME.to_owned(),
        value: format!(
            "{}|{}",
            name(title),
            year.map_or_else(String::new, |year| year.to_string())
        ),
    }
}

fn disagree(work: &Work, title: &str, year: Option<u16>) -> bool {
    let years = work.year.zip(year).is_some_and(|(one, other)| one != other);
    years && name(&work.title) != name(title)
}

fn having(db: &Connection, kind: Kind, identifier: &Identifier) -> Result<Vec<Work>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM screen_identifiers i JOIN screen_works w ON w.id=i.work
         WHERE i.kind=? AND i.value=? AND w.kind=?
         ORDER BY EXISTS(SELECT 1 FROM screen_links l WHERE l.work=w.id) DESC, w.added_at, w.id"
    ))?;
    let rows = query.query_map([&identifier.kind, &identifier.value, kind.name()], work)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn known_by(db: &Connection, film: &Identity) -> Result<Option<Work>> {
    for identifier in film.identifiers.iter().filter(|one| one.kind != NAME) {
        let mut works = having(db, film.kind, identifier)?.into_iter();
        if let Some(work) = works.find(|work| !disagree(work, &film.title, film.year)) {
            return Ok(Some(work));
        }
    }
    Ok(None)
}

pub(crate) fn said_to_be(db: &Connection, film: &Identity) -> Result<Option<Work>> {
    Ok(having(db, film.kind, &said(&film.title, film.year))?.into_iter().next())
}

pub(crate) fn identifiers(db: &Connection, work: &str) -> Result<Vec<Identifier>> {
    let mut query =
        db.prepare_cached("SELECT kind, value FROM screen_identifiers WHERE work=? AND kind<>? ORDER BY kind, value")?;
    let rows = query.query_map([work, NAME], |row| {
        Ok(Identifier {
            kind: row.get(0)?,
            value: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn clash(db: &Connection, work: &str, film: &[Identifier]) -> Result<bool> {
    let known = identifiers(db, work)?;
    let clash = film.iter().any(|one| {
        let mut same = known.iter().filter(|other| other.kind == one.kind).peekable();
        same.peek().is_some() && same.all(|other| other.value != one.value)
    });
    Ok(clash)
}

pub(crate) fn recognise(tx: &Transaction<'_>, work: &str, identifiers: &[Identifier]) -> Result<()> {
    for one in identifiers {
        tx.execute(
            "INSERT INTO screen_identifiers(work, kind, value) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
            [work, &one.kind, &one.value],
        )?;
    }
    Ok(())
}

pub(crate) fn remember_name(tx: &Transaction<'_>, work: &str) -> Result<()> {
    let read = |row: &Row<'_>| Ok(said(&row.get::<_, String>(0)?, row.get(1)?));
    let mut query = tx.prepare_cached(
        "SELECT title, year FROM screen_works WHERE id=?1
         UNION SELECT i.title, i.year FROM screen_copies c
         JOIN video_items i ON i.source=c.source AND i.item=c.item WHERE c.work=?1",
    )?;
    let names: Vec<Identifier> = query.query_map([work], read)?.collect::<rusqlite::Result<_>>()?;
    recognise(tx, work, &names)
}

fn filed(film: &Identity) -> Option<String> {
    matches!(film.kind, Kind::Film | Kind::Series).then(|| filed_title(&film.title).key)
}

pub(crate) fn create(tx: &Transaction<'_>, film: &Identity, now: i64) -> Result<String> {
    let id = uuid()?;
    tx.execute(
        "INSERT INTO screen_works(id, kind, title, name, filed, year, added_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![
            id,
            film.kind.name(),
            film.title,
            name(&film.title),
            filed(film),
            film.year,
            now
        ],
    )?;
    recognise(tx, &id, &film.identifiers)?;
    Ok(id)
}

pub(crate) fn rename(tx: &Transaction<'_>, work: &str, film: &Identity) -> Result<()> {
    tx.execute(
        "UPDATE screen_works SET title=?2, name=?3, filed=?4, year=?5 WHERE id=?1",
        params![work, film.title, name(&film.title), filed(film), film.year],
    )?;
    Ok(())
}

pub(crate) fn forget_identifiers(tx: &Transaction<'_>, work: &str) -> Result<()> {
    tx.execute("DELETE FROM screen_identifiers WHERE work=?", [work])?;
    Ok(())
}

pub(crate) fn has_copies(db: &Connection, work: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM screen_copies WHERE work=?)",
        [work],
        |row| row.get(0),
    )?)
}

pub(crate) fn has_links(db: &Connection, work: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM screen_links WHERE work=?)",
        [work],
        |row| row.get(0),
    )?)
}

pub(crate) fn find(db: &Connection, id: &str) -> Result<Option<Work>> {
    let query = format!("SELECT {COLUMNS} FROM screen_works w WHERE w.id=?");
    Ok(db.query_row_cached(&query, [id], work).optional()?)
}

pub(crate) fn drop_unused(tx: &Transaction<'_>) -> Result<()> {
    while tx.execute(
        "DELETE FROM screen_works AS w WHERE NOT EXISTS (SELECT 1 FROM screen_links l WHERE l.work=w.id)
         AND NOT EXISTS (SELECT 1 FROM screen_copies c WHERE c.work=w.id)
         AND NOT EXISTS (SELECT 1 FROM screen_works p WHERE p.parent=w.id)
         AND NOT EXISTS (SELECT 1 FROM watch_places p WHERE p.work=w.id)
         AND NOT EXISTS (SELECT 1 FROM watch_history h WHERE h.work=w.id)
         AND NOT EXISTS (SELECT 1 FROM watch_off_tv o WHERE o.work=w.id)",
        [],
    )? > 0
    {}
    Ok(())
}

pub(crate) fn root(db: &Connection, work: &str) -> Result<String> {
    Ok(db.query_row_cached(
        "SELECT COALESCE((SELECT COALESCE(p.parent, p.id) FROM screen_works p WHERE p.id=w.parent), w.id)
         FROM screen_works w WHERE w.id=?",
        [work],
        |row| row.get(0),
    )?)
}
