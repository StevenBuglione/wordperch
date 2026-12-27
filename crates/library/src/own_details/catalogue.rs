use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_content::naming::person_id;
use wordperch_store::Result;

use crate::catalog::text::{WHOLE_SERIES, sort_key};
use crate::people::FIRST_LIBRARY;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Writer {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Name {
    pub(super) name: String,
    pub(super) sort: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Numbered {
    pub(super) number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Row {
    pub(super) title: String,
    pub(super) summary: Option<String>,
    pub(super) year: Option<i64>,
    pub(super) language: Option<String>,
    pub(super) writers: Vec<Writer>,
    pub(super) only: Option<Name>,
    pub(super) place: Option<Numbered>,
}

pub(super) struct Listed {
    row: i64,
    pub(super) connection: String,
    pub(super) upstream: String,
    chapter: String,
    pub(super) series: Option<String>,
    pub(super) library: String,
    pub(super) isbn: Option<String>,
}

impl Name {
    pub(super) fn of(self, title: &str) -> Self {
        if self.name == title {
            return self;
        }
        Self {
            name: title.to_owned(),
            sort: sort_key(title),
        }
    }
}

pub(super) fn listed(db: &Connection, copy: &str) -> rusqlite::Result<Option<Listed>> {
    db.prepare_cached(
        "SELECT b.rowid,b.connection_id,b.upstream_series,b.upstream_chapter,s.name,COALESCE(m.name,?2),b.isbn13
         FROM library_copy c JOIN catalog_book b ON b.connection_id=c.connection_id AND b.upstream_series=c.upstream_series
            AND b.copy_id=c.id
         JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         LEFT JOIN folder_entry f ON c.connection_id='native-folders' AND f.id=c.upstream_chapter
         LEFT JOIN library_member m ON m.connection_id=COALESCE(f.connection_id,CASE WHEN c.connection_id='native-folders' THEN s.library_id END,c.connection_id)
         WHERE c.id=?1",
    )?
    .query_row([copy, FIRST_LIBRARY], |row| {
        let chapter: String = row.get(3)?;
        let alone = chapter == WHOLE_SERIES;
        Ok(Listed {
            row: row.get(0)?,
            connection: row.get(1)?,
            upstream: row.get(2)?,
            chapter,
            series: (!alone).then_some(row.get(4)?),
            library: row.get(5)?,
            isbn: row.get(6)?,
        })
    })
    .optional()
}

pub(super) fn only_name(db: &Connection, listed: &Listed) -> rusqlite::Result<Option<Name>> {
    if listed.series.is_some() {
        return Ok(None);
    }
    db.prepare_cached("SELECT name,sort_name FROM catalog_series WHERE connection_id=? AND upstream_id=?")?
        .query_row([&listed.connection, &listed.upstream], |row| {
            Ok(Name {
                name: row.get(0)?,
                sort: row.get(1)?,
            })
        })
        .optional()
}

pub(super) fn row(db: &Connection, listed: &Listed) -> Result<Row> {
    let writers = db
        .prepare_cached(
            "SELECT person_id,name FROM catalog_writer WHERE connection_id=? AND upstream_series=? AND upstream_chapter=?
             ORDER BY position",
        )?
        .query_map([&listed.connection, &listed.upstream, &listed.chapter], |row| {
            Ok(Writer {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let only = only_name(db, listed)?;
    Ok(db
        .prepare_cached("SELECT title,summary,release_year,language,number FROM catalog_book WHERE rowid=?")?
        .query_row([listed.row], |row| {
            Ok(Row {
                title: row.get(0)?,
                summary: row.get(1)?,
                year: row.get(2)?,
                language: row.get(3)?,
                place: Some(Numbered { number: row.get(4)? }),
                writers,
                only,
            })
        })?)
}

fn person(db: &Connection, connection: &str, name: &str, found: &[Writer]) -> rusqlite::Result<String> {
    if let Some(writer) = found.iter().find(|writer| writer.name == name) {
        return Ok(writer.id.clone());
    }
    let known = db
        .prepare_cached("SELECT person_id FROM catalog_writer WHERE connection_id=? AND name=? LIMIT 1")?
        .query_row([connection, name], |row| row.get(0))
        .optional()?;
    Ok(known.unwrap_or_else(|| person_id(name)))
}

pub(super) fn write(db: &Connection, listed: &Listed, row: &Row, renamed: Option<&Vec<Writer>>) -> Result<()> {
    db.execute(
        "UPDATE catalog_book SET title=?,sort_title=?,summary=?,release_year=?,language=?,number=CASE WHEN ? THEN ? ELSE number END
         WHERE rowid=?",
        params![
            row.title,
            sort_key(&row.title),
            row.summary,
            row.year,
            row.language,
            row.place.is_some(),
            row.place.and_then(|place| place.number),
            listed.row
        ],
    )?;
    if let Some(only) = &row.only {
        rename(db, listed, &only.clone().of(&row.title))?;
    }
    let mut writers = row.writers.clone();
    if let Some(found) = renamed {
        for writer in &mut writers {
            writer.id = person(db, &listed.connection, &writer.name, found)?;
        }
    }
    credit(db, listed, &writers)
}

pub(super) fn rename(db: &Connection, listed: &Listed, name: &Name) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_series SET name=?,sort_name=? WHERE connection_id=? AND upstream_id=?",
        [&name.name, &name.sort, &listed.connection, &listed.upstream],
    )?;
    Ok(())
}

fn credit(db: &Connection, listed: &Listed, writers: &[Writer]) -> Result<()> {
    let at = params![listed.connection, listed.upstream, listed.chapter];
    db.execute(
        "DELETE FROM catalog_writer WHERE connection_id=? AND upstream_series=? AND upstream_chapter=?",
        at,
    )?;
    db.execute("UPDATE catalog_search SET writers='' WHERE rowid=?", [listed.row])?;
    db.execute("UPDATE catalog_book SET author_key=NULL WHERE rowid=?", [listed.row])?;
    for (position, writer) in writers.iter().enumerate() {
        db.execute(
            "INSERT OR IGNORE INTO catalog_writer VALUES(?,?,?,?,?,?)",
            params![
                listed.connection,
                listed.upstream,
                listed.chapter,
                writer.id,
                writer.name,
                i64::try_from(position).unwrap_or(i64::MAX)
            ],
        )?;
    }
    db.execute(
        "UPDATE catalog_series SET author=(SELECT w.name FROM catalog_writer w JOIN catalog_book b
            ON b.connection_id=w.connection_id AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
            WHERE w.connection_id=?1 AND w.upstream_series=?2
            GROUP BY w.person_id ORDER BY count(*) DESC,min(w.position),min(b.position) LIMIT 1)
         WHERE connection_id=?1 AND upstream_id=?2",
        [&listed.connection, &listed.upstream],
    )?;
    Ok(())
}
