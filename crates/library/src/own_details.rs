mod catalogue;
mod series;
mod service;
mod values;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_library_api::own_covers::Seen;
use wordperch_library_api::own_details::{Details, EDITABLE, Edit, Field, Place, Source};
use wordperch_store::{Error, Result};

use crate::works::canonical;
use catalogue::{Listed, Numbered, Row};
pub(crate) use series::{clear, is_ours, settle};

const UNREADABLE: Error = Error::Internal("a kept detail can't be read");
const MISSING: Error = Error::Failure("book_not_found");

struct Own {
    field: String,
    value: Value,
    by: Option<String>,
}

fn copies(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Vec<Place>> {
    let mut places = db
        .prepare_cached(
            "SELECT c.id,CASE WHEN a.connection_id IS NOT NULL THEN f.id END,COALESCE(p.owner_id=?2,0)
             FROM library_copy c LEFT JOIN private_copy p ON p.id=c.id
             LEFT JOIN folder_entry f ON c.connection_id='native-folders' AND f.id=c.upstream_chapter
             LEFT JOIN added_library a ON a.connection_id=f.connection_id
             WHERE c.id=?3 OR ((c.work_id=?1 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?1))
                AND (p.id IS NULL OR p.owner_id=?2)
                AND EXISTS (SELECT 1 FROM catalog_book b WHERE b.connection_id=c.connection_id
                    AND b.upstream_series=c.upstream_series AND b.copy_id=c.id))
             ORDER BY COALESCE(p.owner_id=?2,0) DESC,c.id=?3 DESC,c.id",
        )?
        .query_map(params![canonical(db, seen.book)?, seen.principal, seen.copy], |row| {
            Ok(Place {
                copy: row.get(0)?,
                entry: row.get(1)?,
                private: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if places.first().is_some_and(|first| first.private) {
        places.truncate(1);
    }
    Ok(places)
}

fn own(db: &Connection, copy: &str) -> Result<Vec<Own>> {
    db.prepare_cached("SELECT field,value,edited_by FROM own_detail WHERE copy_id=?")?
        .query_map([copy], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get(2)?))
        })?
        .map(|row| {
            let (field, value, by) = row?;
            let value = serde_json::from_str(&value).map_err(|_| UNREADABLE)?;
            Ok(Own { field, value, by })
        })
        .collect()
}

fn found(db: &Connection, copy: &str) -> Result<Option<Row>> {
    db.prepare_cached("SELECT fields FROM found_detail WHERE copy_id=?")?
        .query_row([copy], |row| row.get::<_, String>(0))
        .optional()?
        .map(|fields| serde_json::from_str(&fields).map_err(|_| UNREADABLE))
        .transpose()
}

fn keep(db: &Connection, copy: &str, row: &Row) -> Result<()> {
    let fields = serde_json::to_string(row).map_err(|_| UNREADABLE)?;
    db.execute(
        "INSERT INTO found_detail(copy_id,fields) VALUES(?,?) ON CONFLICT(copy_id) DO UPDATE SET fields=excluded.fields",
        [copy, &fields],
    )?;
    Ok(())
}

fn details(db: &Connection, copy: &str) -> Result<Details> {
    let listed = catalogue::listed(db, copy)?.ok_or(MISSING)?;
    let row = match found(db, copy)? {
        Some(row) => row,
        None => catalogue::row(db, &listed)?,
    };
    let own = own(db, copy)?;
    let mut fields = EDITABLE
        .iter()
        .map(|&field| {
            let changed = own.iter().find(|own| own.field == field);
            Field {
                field: field.to_owned(),
                value: changed.map_or_else(|| values::told(&row, field), |own| own.value.clone()),
                source: changed.map_or(Source::Connection, |own| Source::Person(own.by.clone())),
            }
        })
        .collect::<Vec<_>>();
    if let Some(series) = fields.iter_mut().find(|field| field.field == "series") {
        let named = match &series.source {
            Source::Connection => listed.series,
            Source::Person(_) if series.value.is_null() => None,
            Source::Person(_) => series::shown_name(db, copy)?.or(listed.series),
        };
        if let Some(named) = named {
            series.value = Value::from(named);
        }
        if series.value.is_null() && matches!(series.source, Source::Person(_)) {
            fields
                .iter_mut()
                .filter(|field| field.field == "number")
                .for_each(|number| number.value = Value::Null);
        }
    }
    Ok(Details {
        library: listed.library,
        isbn: listed.isbn,
        fields,
    })
}

fn show(db: &Connection, listed: &Listed, found: &Row, own: &[Own]) -> Result<()> {
    let mut row = found.clone();
    for change in own {
        values::apply(&mut row, &change.field, &change.value);
    }
    let told = |field: &str| own.iter().find(|own| own.field == field);
    if told("series").is_some_and(|series| series.value.is_null() || (told("number").is_none() && found.only.is_some()))
    {
        row.place = Some(Numbered { number: None });
    }
    let writers = own.iter().any(|own| own.field == "authors").then_some(&found.writers);
    catalogue::write(db, listed, &row, writers)
}

fn edit(db: &Connection, edit: Edit<'_>) -> Result<()> {
    let value = values::accepted(edit.field, edit.value).ok_or(Error::Failure("invalid_metadata"))?;
    let listed = catalogue::listed(db, edit.copy)?.ok_or(MISSING)?;
    let found = match found(db, edit.copy)? {
        Some(found) if found.place.is_some() => found,
        known => {
            let row = catalogue::row(db, &listed)?;
            let row = known.map_or_else(
                || row.clone(),
                |known| Row {
                    place: row.place,
                    ..known
                },
            );
            keep(db, edit.copy, &row)?;
            row
        }
    };
    db.execute(
        "INSERT INTO own_detail(copy_id,field,value,edited_by,edited_at) VALUES(?,?,?,?,?)
         ON CONFLICT(copy_id,field) DO UPDATE SET value=excluded.value,edited_by=excluded.edited_by,
            edited_at=excluded.edited_at",
        params![edit.copy, edit.field, value.to_string(), edit.by, edit.now],
    )?;
    show(db, &listed, &found, &own(db, edit.copy)?)?;
    if edit.field == "series" {
        series::leave(db, edit.copy)?;
        settle(db, &listed.connection)?;
        clear(db, &listed.connection)?;
    }
    Ok(())
}

fn take_back(db: &Connection, copy: &str, field: &str) -> Result<()> {
    let Some(found) = found(db, copy)? else { return Ok(()) };
    db.execute("DELETE FROM own_detail WHERE copy_id=? AND field=?", [copy, field])?;
    let own = own(db, copy)?;
    if let Some(listed) = catalogue::listed(db, copy)? {
        show(db, &listed, &found, &own)?;
        if field == "series" {
            series::leave(db, copy)?;
            settle(db, &listed.connection)?;
            clear(db, &listed.connection)?;
        }
    }
    if own.is_empty() {
        db.execute("DELETE FROM found_detail WHERE copy_id=?", [copy])?;
    }
    Ok(())
}

fn forget(db: &Connection, principal: &str) -> rusqlite::Result<()> {
    db.execute("UPDATE own_detail SET edited_by=NULL WHERE edited_by=?", [principal])?;
    Ok(())
}

pub(crate) fn books_synced(db: &Connection, connection: &str, series: &str) -> Result<()> {
    let changed = db
        .prepare_cached(
            "SELECT copy_id FROM catalog_book b WHERE b.connection_id=? AND b.upstream_series=?
             AND EXISTS (SELECT 1 FROM found_detail f WHERE f.copy_id=b.copy_id)",
        )?
        .query_map([connection, series], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for copy in changed {
        let listed = catalogue::listed(db, &copy)?.ok_or(MISSING)?;
        let mut row = catalogue::row(db, &listed)?;
        if let Some(name) = found(db, &copy)?.and_then(|before| before.only) {
            catalogue::rename(db, &listed, &name)?;
            row.only = listed.series.is_none().then(|| name.of(&row.title));
        }
        keep(db, &copy, &row)?;
        show(db, &listed, &row, &own(db, &copy)?)?;
    }
    Ok(())
}

pub(crate) fn series_listed(db: &Connection, connection: &str, series: &[String]) -> Result<()> {
    let changed = db
        .prepare_cached(
            "SELECT o.copy_id FROM own_detail o JOIN library_copy c ON c.id=o.copy_id
             WHERE o.field='title' AND c.connection_id=?",
        )?
        .query_map([connection], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for copy in changed {
        let (Some(listed), Some(mut row)) = (catalogue::listed(db, &copy)?, found(db, &copy)?) else {
            continue;
        };
        let Some(name) = catalogue::only_name(db, &listed)?.filter(|_| series.contains(&listed.upstream)) else {
            continue;
        };
        row.title.clone_from(&name.name);
        row.only = Some(name);
        keep(db, &copy, &row)?;
        show(db, &listed, &row, &own(db, &copy)?)?;
    }
    Ok(())
}
