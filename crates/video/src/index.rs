use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{Changes, Entry, IDENTIFIERS, Identifier, Identity, Item, Kind};

use crate::{access, works};

pub(crate) fn begin(tx: &Transaction<'_>, source: &str, readers: &[String], now: i64) -> Result<()> {
    let new = tx.execute(
        "INSERT INTO video_sources(source, first_at) VALUES (?, ?) ON CONFLICT DO NOTHING",
        params![source, now],
    )?;
    if new == 1 {
        access::allow(tx, source, readers, now)?;
    }
    Ok(())
}

pub(crate) fn known(db: &Connection, source: &str) -> Result<BTreeMap<String, String>> {
    let mut query = db.prepare_cached("SELECT item, revision FROM video_items WHERE source=?")?;
    let rows = query.query_map([source], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn standard(item: &Item) -> Vec<Identifier> {
    let known = |one: &&Identifier| IDENTIFIERS.contains(&one.kind.as_str());
    let mut out: Vec<Identifier> = item.identifiers.iter().filter(known).cloned().collect();
    out.sort();
    out.dedup();
    out
}

fn identity(item: &Item) -> Identity {
    Identity {
        kind: item.kind,
        title: item.title.clone(),
        year: item.year,
        identifiers: standard(item),
    }
}

fn place(tx: &Transaction<'_>, source: &str, item: &Item, now: i64) -> Result<()> {
    let film = identity(item);
    let held: Option<String> = tx
        .query_row_cached(
            "SELECT work FROM screen_copies WHERE source=? AND item=?",
            [source, &item.id],
            |row| row.get(0),
        )
        .optional()?;
    let held = match held {
        Some(work) if !works::clash(tx, &work, &film.identifiers)? => Some(work),
        _ => None,
    };
    let known = works::known_by(tx, &film)?.map(|work| work.id);
    let work = match known.or(held) {
        Some(work) => work,
        None => match works::said_to_be(tx, &film)? {
            Some(work) if !works::clash(tx, &work.id, &film.identifiers)? => work.id,
            _ => works::create(tx, &film, now)?,
        },
    };
    works::recognise(tx, &work, &film.identifiers)?;
    if !works::has_links(tx, &work)? {
        works::rename(tx, &work, &film)?;
    }
    tx.execute(
        "INSERT INTO screen_copies(source, item, work) VALUES (?, ?, ?)
         ON CONFLICT(source, item) DO UPDATE SET work=excluded.work",
        [source, &item.id, &work],
    )?;
    Ok(())
}

fn keep(tx: &Transaction<'_>, source: &str, entry: &Entry, now: i64) -> Result<()> {
    let item = &entry.item;
    tx.execute(
        "INSERT INTO video_items(source, item, revision, kind, parent, number, title, year, section, minimum_age, clip)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(source, item) DO UPDATE SET revision=excluded.revision, kind=excluded.kind,
             parent=excluded.parent, number=excluded.number, title=excluded.title, year=excluded.year,
             section=excluded.section, minimum_age=excluded.minimum_age, clip=excluded.clip",
        params![
            source,
            item.id,
            item.revision,
            item.kind.name(),
            item.parent,
            item.number,
            item.title,
            item.year,
            item.section.as_deref().unwrap_or_default(),
            item.minimum_age,
            item.clip.map(wordperch_video_api::ClipKind::name),
        ],
    )?;
    for table in ["video_item_identifiers", "video_versions"] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE source=? AND item=?"),
            [source, &item.id],
        )?;
    }
    for one in standard(item) {
        tx.execute(
            "INSERT INTO video_item_identifiers(source, item, kind, value) VALUES (?, ?, ?, ?)",
            [source, &item.id, &one.kind, &one.value],
        )?;
    }
    for file in &entry.files {
        tx.execute(
            "INSERT INTO video_versions(source, item, version, folder, path, stamp) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT DO NOTHING",
            [
                source,
                &item.id,
                &file.version,
                &file.place.folder,
                &file.place.path,
                &file.place.stamp,
            ],
        )?;
    }
    if matches!(item.kind, Kind::Film | Kind::Series) {
        place(tx, source, item, now)?;
    } else {
        tx.execute(
            "DELETE FROM screen_copies WHERE source=? AND item=?",
            [source, &item.id],
        )?;
    }
    Ok(())
}

pub(crate) fn change(tx: &Transaction<'_>, source: &str, changes: &Changes, now: i64) -> Result<()> {
    for item in &changes.gone {
        tx.execute("DELETE FROM video_items WHERE source=? AND item=?", [source, item])?;
    }
    for entry in &changes.changed {
        keep(tx, source, entry, now)?;
    }
    Ok(())
}

pub(crate) fn finish(tx: &Transaction<'_>, source: &str, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE video_sources SET synced_at=? WHERE source=?",
        params![now, source],
    )?;
    works::drop_unused(tx)
}

pub(crate) fn keep_only(tx: &Transaction<'_>, sources: &[String]) -> Result<bool> {
    let mut query = tx.prepare_cached("SELECT DISTINCT source FROM video_items")?;
    let held: Vec<String> = query
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut changed = false;
    for source in held.iter().filter(|source| !sources.contains(source)) {
        changed = true;
        tx.execute("DELETE FROM video_items WHERE source=?", [source])?;
        tx.execute("UPDATE video_sources SET synced_at=NULL WHERE source=?", [source])?;
    }
    if changed {
        works::drop_unused(tx)?;
    }
    Ok(changed)
}
