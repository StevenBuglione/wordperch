mod resolve;

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_core::names::shown;
use wordperch_folders_api::adding::{Details, Edit, LookedUp, Sought, Source};
use wordperch_folders_api::{Correction, Identifier, Metadata, NATIVE};
use wordperch_store::{Error, Result};

use resolve::{Edited, Edits, Record, resolve};

use super::items::{MISSING, UNREADABLE};
use crate::metadata::Read;

const FILE: &str = "file";
const LIBRARY: &str = "library";
const SORTS: &str = "file:sort";
const SHAPE: i64 = 1;
const INVALID: Error = Error::Failure("invalid_metadata");

fn names(authors: &[String]) -> Option<Value> {
    (!authors.is_empty()).then(|| Value::from(authors))
}

fn file_fields(read: &Read) -> BTreeMap<String, Value> {
    let Read {
        metadata: read,
        named_after_file,
        filed_as,
    } = read;
    let people = read
        .authors
        .iter()
        .map(|name| {
            let sort = filed_as.iter().find(|(known, _)| known == name);
            shown(name, sort.map(|(_, sort)| sort.as_str()), read.language.as_deref())
        })
        .collect::<Vec<_>>();
    let mut authors: Vec<String> = Vec::new();
    for person in &people {
        if !authors.contains(&person.name) {
            authors.push(person.name.clone());
        }
    }
    let sorts = people
        .into_iter()
        .filter_map(|person| Some((person.name, Value::from(person.sort?))))
        .collect::<serde_json::Map<_, _>>();
    let title = if *named_after_file { resolve::NAME } else { "title" };
    let text = |value: &Option<String>| value.clone().map(Value::from);
    [
        (title, Some(Value::from(read.title.clone()))),
        ("authors", names(&authors)),
        (SORTS, (!sorts.is_empty()).then_some(Value::Object(sorts))),
        ("series", text(&read.series)),
        ("number", read.number.map(Value::from)),
        ("description", text(&read.description)),
        ("date", text(&read.date)),
        ("language", text(&read.language)),
        ("publisher", text(&read.publisher)),
        (resolve::COVER, text(&read.cover)),
        (resolve::WORDS, Some(Value::from(read.words))),
    ]
    .into_iter()
    .filter_map(|(field, value)| Some((field.to_owned(), value?)))
    .collect()
}

pub(super) fn keep_file(db: &Connection, entry: &str, digest: &str, read: &Read, now: i64) -> Result<()> {
    let id = wordperch_store::uuid()?;
    let fields = serde_json::to_string(&file_fields(read)).map_err(|_| UNREADABLE)?;
    db.execute(
        "DELETE FROM book_record WHERE connection_id=? AND book=? AND source=?",
        params![NATIVE, entry, FILE],
    )?;
    db.execute(
        "INSERT INTO book_record(id,connection_id,book,source,reference,shape,fetched_at,fields) VALUES(?,?,?,?,?,?,?,?)",
        params![id, NATIVE, entry, FILE, digest, SHAPE, now, fields],
    )?;
    for Identifier { kind, value } in &read.metadata.identifiers {
        db.execute(
            "INSERT OR IGNORE INTO book_identifier(record_id,level,kind,value) VALUES(?,'edition',?,?)",
            params![id, kind, value],
        )?;
    }
    settle(db, entry, now)
}

fn records(db: &Connection, entry: &str) -> Result<Vec<Record>> {
    let rows = db
        .prepare_cached(
            "SELECT id,source,fields,link FROM book_record WHERE connection_id=? AND book=? ORDER BY source<>'library',source<>'file',position,source",
        )?
        .query_map([NATIVE, entry], |r| {
            let (id, source, fields): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            Ok((id, source, fields, r.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut named =
        db.prepare_cached("SELECT DISTINCT kind,value FROM book_identifier WHERE record_id=? ORDER BY kind,value")?;
    rows.into_iter()
        .map(|(id, source, fields, link)| {
            Ok(Record {
                source: match source.as_str() {
                    FILE => Source::File,
                    LIBRARY => Source::Library,
                    _ => Source::Plugin { id: source, link },
                },
                fields: serde_json::from_str(&fields).map_err(|_| UNREADABLE)?,
                identifiers: named
                    .query_map([id], |r| {
                        Ok(Identifier {
                            kind: r.get(0)?,
                            value: r.get(1)?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?,
            })
        })
        .collect()
}

fn edits(db: &Connection, entry: &str) -> Result<Edits> {
    db.prepare_cached("SELECT field,value,edited_by FROM book_edit WHERE connection_id=? AND book=?")?
        .query_map([NATIVE, entry], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?))
        })?
        .map(|row| {
            let (field, value, by) = row?;
            let value = serde_json::from_str(&value).map_err(|_| UNREADABLE)?;
            Ok((field, Edited { value, by }))
        })
        .collect()
}

fn resolved(db: &Connection, entry: &str) -> Result<resolve::Resolved> {
    Ok(resolve(&records(db, entry)?, &edits(db, entry)?))
}

pub(super) fn details(db: &Connection, entry: &str) -> Result<Details> {
    Ok(resolved(db, entry)?.details)
}

pub(super) fn metadata(db: &Connection, entry: &str) -> Result<Option<Metadata>> {
    db.prepare_cached("SELECT metadata FROM folder_entry WHERE id=? AND missing_since IS NULL")?
        .query_row([entry], |r| r.get::<_, String>(0))
        .optional()?
        .map(|text| serde_json::from_str(&text).map_err(|_| UNREADABLE))
        .transpose()
}

pub(super) fn unfitted(db: &Connection, entry: &str) -> Result<Option<Metadata>> {
    if metadata(db, entry)?.is_none() {
        return Ok(None);
    }
    let mut records = records(db, entry)?;
    records.retain(|record| record.source != Source::Library);
    Ok(Some(resolve(&records, &edits(db, entry)?).metadata))
}

pub(super) fn fitted(db: &Connection, entry: &str, fields: &[(&str, Value)], now: i64) -> Result<bool> {
    let wanted = fields
        .iter()
        .map(|(field, value)| ((*field).to_owned(), value.clone()))
        .collect::<BTreeMap<_, _>>();
    let known = records(db, entry)?
        .into_iter()
        .find(|record| record.source == Source::Library)
        .map_or_else(BTreeMap::new, |record| record.fields);
    if known == wanted {
        return Ok(false);
    }
    db.execute(
        "DELETE FROM book_record WHERE connection_id=? AND book=? AND source=?",
        params![NATIVE, entry, LIBRARY],
    )?;
    if !wanted.is_empty() {
        let fields = serde_json::to_string(&wanted).map_err(|_| UNREADABLE)?;
        db.execute(
            "INSERT INTO book_record(id,connection_id,book,source,reference,shape,fetched_at,fields)
             VALUES(?,?,?,?,'',?,?,?)",
            params![wordperch_store::uuid()?, NATIVE, entry, LIBRARY, SHAPE, now, fields],
        )?;
    }
    settle(db, entry, now)?;
    Ok(true)
}

pub(super) fn sought(db: &Connection, entry: &str) -> Result<Option<Sought>> {
    if metadata(db, entry)?.is_none() {
        return Ok(None);
    }
    let mut records = records(db, entry)?;
    records.retain(|record| record.source == Source::File);
    let edits = edits(db, entry)?;
    let named = records.iter().any(|record| record.fields.contains_key("title"));
    Ok(Some(Sought {
        named_after_file: !named && !edits.contains_key("title"),
        metadata: resolve(&records, &edits).metadata,
    }))
}

pub(super) fn drop_found(db: &Connection, entry: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM book_record WHERE connection_id=? AND book=? AND source NOT IN (?,?)")?
        .execute(params![NATIVE, entry, FILE, LIBRARY])?;
    Ok(())
}

pub(super) fn looked_up(db: &Connection, entry: &str, found: &[LookedUp], now: i64) -> Result<bool> {
    let written = |fields: &BTreeMap<String, Value>| serde_json::to_string(fields).map_err(|_| UNREADABLE);
    let before = records(db, entry)?
        .into_iter()
        .filter_map(|record| match record.source {
            Source::Plugin { id, link } => Some((id, link, record.fields, record.identifiers)),
            Source::File | Source::Library | Source::Person(_) => None,
        })
        .collect::<Vec<_>>();
    let wanted = found
        .iter()
        .map(|one| {
            let identifiers = one
                .identifiers
                .iter()
                .chain(&one.works)
                .cloned()
                .collect::<BTreeSet<_>>();
            let identifiers = identifiers.into_iter().collect::<Vec<_>>();
            (one.source.clone(), one.link.clone(), one.fields.clone(), identifiers)
        })
        .collect::<Vec<_>>();
    if before == wanted {
        return Ok(false);
    }
    drop_found(db, entry)?;
    for (position, one) in (1_i64..).zip(found) {
        let id = wordperch_store::uuid()?;
        db.prepare_cached(
            "INSERT INTO book_record(id,connection_id,book,source,source_version,reference,shape,fetched_at,fields,position,link)
             VALUES(?,?,?,?,?,?,?,?,?,?,?)",
        )?
        .execute(params![
            id,
            NATIVE,
            entry,
            one.source,
            one.version,
            one.reference,
            SHAPE,
            now,
            written(&one.fields)?,
            position,
            one.link
        ])?;
        for (level, identifiers) in [("edition", &one.identifiers), ("work", &one.works)] {
            for Identifier { kind, value } in identifiers {
                db.prepare_cached("INSERT OR IGNORE INTO book_identifier(record_id,level,kind,value) VALUES(?,?,?,?)")?
                    .execute(params![id, level, kind, value])?;
            }
        }
    }
    settle(db, entry, now)?;
    Ok(true)
}

fn settle(db: &Connection, entry: &str, now: i64) -> Result<()> {
    let metadata = serde_json::to_string(&resolved(db, entry)?.metadata).map_err(|_| UNREADABLE)?;
    let changed = db.execute(
        "UPDATE folder_entry SET metadata=?,correction=NULL,changed_at=? WHERE id=? AND missing_since IS NULL
         AND connection_id IN (SELECT connection_id FROM added_library)",
        params![metadata, now, entry],
    )?;
    if changed == 1 { Ok(()) } else { Err(MISSING) }
}

fn valid(field: &str, value: &Value) -> bool {
    let line = |value: &Value| {
        value
            .as_str()
            .is_some_and(|text| !text.trim().is_empty() && text.len() <= 512 && !text.chars().any(char::is_control))
    };
    match (field, value) {
        ("authors", Value::Array(names)) => (1..=16).contains(&names.len()) && names.iter().all(line),
        ("number", Value::Number(number)) => number.as_f64().is_some_and(|n| (0.0..=100_000.0).contains(&n)),
        ("description", Value::String(text)) => !text.trim().is_empty() && text.len() <= 32_768,
        ("authors" | "number" | "description" | "series" | "date" | "language" | "publisher", Value::Null) => true,
        ("title" | "series" | "date" | "language" | "publisher", value) => line(value),
        _ => false,
    }
}

pub(super) fn edit(db: &Connection, edit: Edit<'_>) -> Result<()> {
    if !valid(edit.field, edit.value) {
        return Err(INVALID);
    }
    write(db, &edit)?;
    settle(db, edit.entry, edit.now)
}

fn write(db: &Connection, edit: &Edit<'_>) -> Result<()> {
    db.execute(
        "INSERT INTO book_edit(connection_id,book,field,value,edited_by,edited_at) VALUES(?,?,?,?,?,?)
         ON CONFLICT(connection_id,book,field) DO UPDATE SET value=excluded.value,edited_by=excluded.edited_by,
            edited_at=excluded.edited_at",
        params![
            NATIVE,
            edit.entry,
            edit.field,
            edit.value.to_string(),
            edit.by,
            edit.now
        ],
    )?;
    Ok(())
}

fn erase(db: &Connection, entry: &str, field: &str) -> Result<()> {
    db.execute(
        "DELETE FROM book_edit WHERE connection_id=? AND book=? AND field=?",
        params![NATIVE, entry, field],
    )?;
    Ok(())
}

pub(super) fn take_back(db: &Connection, entry: &str, field: &str, now: i64) -> Result<()> {
    erase(db, entry, field)?;
    settle(db, entry, now)
}

pub(crate) fn correct(
    db: &Connection,
    connection: &str,
    entry: &str,
    correction: Option<&Correction>,
    now: i64,
) -> Result<()> {
    let known: Option<bool> = db
        .query_row(
            "SELECT 1 FROM folder_entry WHERE connection_id=? AND id=? AND missing_since IS NULL",
            [connection, entry],
            |r| r.get(0),
        )
        .optional()?;
    if known.is_none() {
        return Err(Error::Failure("book_not_found"));
    }
    let changes = correction.map(|c| {
        [
            ("title", Value::from(c.title.clone())),
            ("authors", names(&c.authors).unwrap_or(Value::Null)),
            ("series", c.series.clone().map_or(Value::Null, Value::from)),
        ]
    });
    match changes {
        None => {
            for field in ["title", "authors", "series"] {
                erase(db, entry, field)?;
            }
        }
        Some(changes) => {
            for (field, value) in changes {
                db.execute(
                    "INSERT INTO book_edit(connection_id,book,field,value,edited_at) VALUES(?,?,?,?,?)
                     ON CONFLICT(connection_id,book,field) DO UPDATE SET value=excluded.value,edited_by=NULL,
                        edited_at=excluded.edited_at",
                    params![NATIVE, entry, field, value.to_string(), now],
                )?;
            }
        }
    }
    settle(db, entry, now)
}

pub(super) fn forget(db: &Connection, library: &str) -> Result<()> {
    for table in ["book_record", "book_edit"] {
        db.execute(
            &format!("DELETE FROM {table} WHERE connection_id=? AND book IN (SELECT id FROM folder_entry WHERE connection_id=?)"),
            [NATIVE, library],
        )?;
    }
    Ok(())
}
