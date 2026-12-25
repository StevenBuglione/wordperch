mod files;
mod service;
mod sources;
mod translations;

use std::collections::HashMap;

use rusqlite::{CachedStatement, Connection, OptionalExtension as _, Row, params};
use wordperch_library_api::people::{
    BIOGRAPHY_LENGTH, Biography, Choice, Details, Field, Kept, Kind, Origin, Person, Picture, Portrait, Size, Years,
};
use wordperch_library_provider_api::PersonDetail;
use wordperch_store::CachedReads as _;

use translations::Translation;

pub use files::Portraits;
pub use sources::{
    forget_source_portrait, keep_source_portrait, source_portraits, source_values, sources_said, writer_books, writers,
};

const ADMIN: &str = "admin";
const LIBRARY: &str = "library";
pub(crate) const FIRST_LIBRARY: &str = "Kavita";

pub(crate) const PREFERRED: &str = "CASE origin WHEN 'admin' THEN 0 WHEN 'library' THEN 1 ELSE 2 END, place, origin";

struct Known {
    field: String,
    origin: String,
    removed: bool,
    text: Option<String>,
    language: Option<String>,
    translations: Vec<Translation>,
    version: Option<String>,
    width: Option<i64>,
    height: Option<i64>,
    born: Option<i64>,
    died: Option<i64>,
    credit: Origin,
}

fn known(row: &Row<'_>) -> rusqlite::Result<Known> {
    let origin: String = row.get(1)?;
    let kind = match origin.as_str() {
        ADMIN => Kind::Admin,
        LIBRARY => Kind::Library,
        _ => Kind::Source,
    };
    Ok(Known {
        field: row.get(0)?,
        removed: row.get::<_, String>(2)? == "removed",
        text: row.get(3)?,
        language: row.get(4)?,
        version: row.get(5)?,
        width: row.get(6)?,
        height: row.get(7)?,
        born: row.get(8)?,
        died: row.get(9)?,
        credit: Origin {
            kind,
            name: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            link: row.get(11)?,
            licence: row.get(12)?,
            licence_link: row.get(13)?,
            creator: row.get(14)?,
        },
        translations: translations::read(row.get(15)?),
        origin,
    })
}

fn library_name(db: &Connection, connection: &str) -> rusqlite::Result<String> {
    let name = db
        .query_row_cached(
            "SELECT name FROM library_member WHERE connection_id=?",
            [connection],
            |r| r.get(0),
        )
        .optional()?;
    Ok(name.unwrap_or_else(|| FIRST_LIBRARY.to_owned()))
}

pub fn plain(text: &str) -> Option<String> {
    wordperch_content::plain::plain(text, BIOGRAPHY_LENGTH)
}

pub fn details(db: &Connection, person: Person<'_>, language: &str) -> rusqlite::Result<Details> {
    let rows = rows(db, person)?;
    chosen(db, person, language, rows)
}

pub fn found(db: &Connection, person: Person<'_>, language: &str) -> rusqlite::Result<Details> {
    let mut rows = rows(db, person)?;
    rows.retain(|row| row.origin != ADMIN);
    chosen(db, person, language, rows)
}

fn rows(db: &Connection, person: Person<'_>) -> rusqlite::Result<Vec<Known>> {
    db.prepare_cached(&format!(
        "SELECT field, origin, outcome, text, language, version, width, height, born, died, source_name, link, licence,
                licence_link, creator, translations FROM person_detail
             WHERE connection_id=? AND person_id=? AND outcome<>'nothing' ORDER BY field, {PREFERRED}"
    ))?
    .query_map([person.connection, person.id], known)?
    .collect()
}

fn chosen(db: &Connection, person: Person<'_>, language: &str, mut rows: Vec<Known>) -> rusqlite::Result<Details> {
    translations::prefer(&mut rows, language);
    let mut details = Details::default();
    let mut decided: Vec<String> = Vec::new();
    for mut row in rows {
        if decided.contains(&row.field) {
            continue;
        }
        decided.push(row.field.clone());
        if row.removed {
            continue;
        }
        if row.origin == LIBRARY {
            row.credit.name = library_name(db, person.connection)?;
        }
        show(&mut details, row);
    }
    Ok(details)
}

fn show(details: &mut Details, row: Known) {
    match row.field.as_str() {
        "biography" => {
            details.biography = row.text.map(|text| Biography {
                text,
                language: row.language,
                origin: row.credit,
            });
        }
        "portrait" => {
            if let (Some(version), Some(width), Some(height)) = (row.version, row.width, row.height) {
                details.portrait = Some(Portrait {
                    version,
                    width,
                    height,
                    origin: row.credit,
                });
            }
        }
        "years" => {
            details.years = Some(Years {
                born: row.born,
                died: row.died,
                origin: row.credit,
            });
        }
        "sort_name" => details.sort_name = row.text,
        _ => {}
    }
}

pub(crate) type ByPerson = HashMap<(String, String), String>;

pub(crate) fn portraits(db: &Connection, connections: &[&str]) -> rusqlite::Result<ByPerson> {
    let statement = db.prepare_cached(&format!(
        "SELECT person_id, CASE outcome WHEN 'value' THEN version END FROM person_detail
         WHERE connection_id=? AND field='portrait' AND outcome<>'nothing' ORDER BY person_id, {PREFERRED}"
    ))?;
    listed(statement, connections)
}

pub(crate) fn sort_names(db: &Connection, connections: &[&str]) -> rusqlite::Result<ByPerson> {
    let statement = db.prepare_cached(&format!(
        "SELECT person_id, CASE outcome WHEN 'value' THEN text END FROM person_detail
         WHERE connection_id=? AND field='sort_name' AND outcome<>'nothing' ORDER BY person_id, {PREFERRED}"
    ))?;
    listed(statement, connections)
}

fn listed(mut statement: CachedStatement<'_>, connections: &[&str]) -> rusqlite::Result<ByPerson> {
    let mut shown: HashMap<(String, String), Option<String>> = HashMap::new();
    for connection in connections {
        let mut rows = statement.query([connection])?;
        while let Some(row) = rows.next()? {
            shown
                .entry(((*connection).to_owned(), row.get(0)?))
                .or_insert(row.get(1)?);
        }
    }
    Ok(shown
        .into_iter()
        .filter_map(|(who, value)| Some((who, value?)))
        .collect())
}

pub fn library_said(db: &Connection, connection: &str, people: &[PersonDetail], now: i64) -> rusqlite::Result<()> {
    let mut keep = db.prepare_cached(
        "INSERT INTO person_detail(connection_id, person_id, field, origin, outcome, text, checked_at)
         VALUES(?,?,'biography','library','value',?,?)
         ON CONFLICT DO UPDATE SET text=excluded.text, outcome='value', checked_at=excluded.checked_at
            WHERE text IS NOT excluded.text",
    )?;
    let mut forget = db.prepare_cached(
        "DELETE FROM person_detail WHERE connection_id=? AND person_id=? AND field=? AND origin='library'",
    )?;
    for person in people {
        match person.biography.as_deref().and_then(plain) {
            Some(text) => keep.execute(params![connection, person.id, text, now])?,
            None => forget.execute([connection, person.id.as_str(), Field::Biography.name()])?,
        };
        if !person.has_portrait {
            forget.execute([connection, person.id.as_str(), Field::Portrait.name()])?;
        }
    }
    Ok(())
}

pub fn library_silent(db: &Connection, connection: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM person_detail WHERE connection_id=? AND origin='library'",
        [connection],
    )?;
    Ok(())
}

pub fn library_portraits(db: &Connection, connection: &str) -> rusqlite::Result<HashMap<String, Kept>> {
    db.prepare_cached(
        "SELECT person_id, version, checked_at FROM person_detail
         WHERE connection_id=? AND field='portrait' AND origin='library'",
    )?
    .query_map([connection], |r| {
        Ok((
            r.get(0)?,
            Kept {
                version: r.get(1)?,
                checked_at: r.get(2)?,
            },
        ))
    })?
    .collect()
}

fn keep_portrait(
    db: &Connection,
    person: Person<'_>,
    origin: &str,
    picture: Option<&Picture>,
    now: i64,
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO person_detail(connection_id, person_id, field, origin, outcome, version, width, height, checked_at)
         VALUES(?,?,'portrait',?,?,?,?,?,?)",
        params![
            person.connection,
            person.id,
            origin,
            if picture.is_some() { "value" } else { "nothing" },
            picture.map(|p| &p.version),
            picture.map(|p| p.width),
            picture.map(|p| p.height),
            now
        ],
    )?;
    Ok(())
}

pub fn keep_library_portrait(
    db: &Connection,
    person: Person<'_>,
    picture: Option<&Picture>,
    now: i64,
) -> rusqlite::Result<()> {
    keep_portrait(db, person, LIBRARY, picture, now)
}

pub fn library_portrait_checked(db: &Connection, person: Person<'_>, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE person_detail SET checked_at=?
         WHERE connection_id=? AND person_id=? AND field='portrait' AND origin='library'",
        params![now, person.connection, person.id],
    )?;
    Ok(())
}

pub fn writes_something(db: &Connection, person: Person<'_>) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM catalog_writer WHERE connection_id=? AND person_id=?)",
        [person.connection, person.id],
        |r| r.get(0),
    )
}

pub fn portrait_files(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT DISTINCT version FROM person_detail WHERE version IS NOT NULL AND origin<>'admin'")?
        .query_map([], |r| r.get(0))?
        .collect()
}

pub fn uploaded(db: &Connection, version: &str, size: Size) -> rusqlite::Result<Option<Vec<u8>>> {
    let read = |r: &Row<'_>| r.get(0);
    match size {
        Size::Small => db.query_row_cached("SELECT small FROM person_portrait WHERE version=?", [version], read),
        Size::Large => db.query_row_cached("SELECT large FROM person_portrait WHERE version=?", [version], read),
    }
    .optional()
}

fn forget_uploads(db: &Connection) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM person_portrait WHERE version NOT IN
            (SELECT version FROM person_detail WHERE version IS NOT NULL AND origin='admin')",
        [],
    )?;
    Ok(())
}

pub fn choice(db: &Connection, person: Person<'_>, field: Field) -> rusqlite::Result<Choice> {
    let outcome: Option<String> = db
        .query_row_cached(
            "SELECT outcome FROM person_detail WHERE connection_id=? AND person_id=? AND field=? AND origin='admin'",
            params![person.connection, person.id, field.name()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match outcome.as_deref() {
        None => Choice::Found,
        Some("removed") => Choice::Nothing,
        Some(_) => Choice::Own,
    })
}

pub fn choose_biography(
    db: &Connection,
    person: Person<'_>,
    text: &str,
    language: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO person_detail(connection_id, person_id, field, origin, outcome, text, language, checked_at)
         VALUES(?,?,'biography','admin','value',?,?,?)",
        params![person.connection, person.id, text, language, now],
    )?;
    Ok(())
}

pub fn choose_portrait(db: &Connection, person: Person<'_>, picture: &Picture, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO person_portrait(version, small, large) VALUES(?,?,?)",
        params![picture.version, picture.small, picture.large],
    )?;
    keep_portrait(db, person, ADMIN, Some(picture), now)?;
    forget_uploads(db)
}

pub fn show_nothing(db: &Connection, person: Person<'_>, field: Field, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO person_detail(connection_id, person_id, field, origin, outcome, checked_at)
         VALUES(?,?,?,'admin','removed',?)",
        params![person.connection, person.id, field.name(), now],
    )?;
    forget_uploads(db)
}

pub fn show_found(db: &Connection, person: Person<'_>, field: Field) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM person_detail WHERE connection_id=? AND person_id=? AND field=? AND origin='admin'",
        params![person.connection, person.id, field.name()],
    )?;
    forget_uploads(db)
}

#[cfg(test)]
mod tests;
