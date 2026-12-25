use crate::agreement;
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_sources_api::source::Introduction;
use wordperch_sources_api::{Installed, Subject};
use wordperch_store::CachedReads as _;

const FIRST: [&str; 2] = ["wikipedia", "openlibrary"];
const DAY: i64 = 24 * 60 * 60;
const HOUR: i64 = 60 * 60;
const FAILURES_IN_A_ROW: i64 = 3;

pub(crate) fn installed(db: &Connection, installed: &[Installed]) -> rusqlite::Result<bool> {
    let mut changed = 0;
    for one in installed {
        let on = one.on && agreement::covers(db, &one.id, &one.asks)?;
        changed += db
            .prepare_cached(
                "INSERT INTO source_state(source, name, enabled) VALUES(?,?,?)
                 ON CONFLICT DO UPDATE SET name=excluded.name, enabled=excluded.enabled
                    WHERE name<>excluded.name OR enabled<>excluded.enabled",
            )?
            .execute(params![one.id, one.name, on])?;
        if !on {
            db.prepare_cached("UPDATE person_record SET portrait='waiting' WHERE source=? AND portrait='kept'")?
                .execute([&one.id])?;
        }
    }
    let known: Vec<String> = db
        .prepare_cached("SELECT source FROM source_state")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for gone in known.iter().filter(|id| !installed.iter().any(|one| one.id == **id)) {
        changed += db.execute("DELETE FROM person_record WHERE source=?", [gone])?;
        changed += db.execute("DELETE FROM source_state WHERE source=?", [gone])?;
        agreement::withdraw(db, gone)?;
    }
    Ok(changed > 0)
}

pub(crate) fn ordered(db: &Connection, subject: Subject, ids: &[String]) -> rusqlite::Result<Vec<String>> {
    let chosen: Vec<String> = db
        .prepare_cached("SELECT source FROM source_order WHERE subject=? ORDER BY position, source")?
        .query_map([subject.name()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut ids = ids.to_vec();
    ids.sort_by_cached_key(|id| {
        let chosen = chosen.iter().position(|one| one == id).unwrap_or(usize::MAX);
        let first = FIRST.iter().position(|one| one == id).unwrap_or(usize::MAX);
        (chosen, first, id.clone())
    });
    ids.dedup();
    Ok(ids)
}

pub(crate) fn set_order(db: &Connection, subject: Subject, ids: &[String]) -> rusqlite::Result<()> {
    db.execute("DELETE FROM source_order WHERE subject=?", [subject.name()])?;
    let mut keep = db.prepare_cached("INSERT INTO source_order(subject, source, position) VALUES(?,?,?)")?;
    for (position, id) in (0_i64..).zip(ids) {
        keep.execute(params![subject.name(), id, position])?;
    }
    Ok(())
}

pub(crate) fn enabled(db: &Connection, subject: Subject) -> rusqlite::Result<Vec<String>> {
    let ids: Vec<String> = db
        .prepare_cached("SELECT source FROM source_state WHERE enabled=1")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ordered(db, subject, &ids)
}

pub(crate) fn allowance(db: &Connection, source: &Introduction, now: i64) -> rusqlite::Result<u32> {
    let state: Option<(i64, i64, i64)> = db
        .query_row_cached(
            "SELECT day, requests, rest_until FROM source_state WHERE source=? AND enabled=1",
            [&source.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match (state, source.per_day) {
        (None, _) => 0,
        (Some((_, _, rest_until)), _) if rest_until > now => 0,
        (Some(_), None) => u32::MAX,
        (Some((day, requests, _)), Some(most)) if day == now / DAY => {
            most.saturating_sub(u32::try_from(requests).unwrap_or(u32::MAX))
        }
        (Some(_), Some(most)) => most,
    })
}

pub(crate) fn spent(db: &Connection, source: &str, requests: u32, now: i64) -> rusqlite::Result<()> {
    db.prepare_cached(
        "UPDATE source_state SET requests=CASE day WHEN ?2 THEN requests ELSE 0 END + ?3, day=?2 WHERE source=?1",
    )?
    .execute(params![source, now / DAY, requests])?;
    Ok(())
}

pub(crate) fn rest(db: &Connection, source: &str, until: i64) -> rusqlite::Result<()> {
    db.prepare_cached("UPDATE source_state SET rest_until=max(rest_until, ?) WHERE source=?")?
        .execute(params![until, source])?;
    Ok(())
}

pub(crate) fn worked(db: &Connection, source: &str) -> rusqlite::Result<()> {
    db.prepare_cached("UPDATE source_state SET failures=0 WHERE source=? AND failures>0")?
        .execute([source])?;
    Ok(())
}

pub(crate) fn failed(db: &Connection, source: &str, now: i64) -> rusqlite::Result<()> {
    db.prepare_cached(
        "UPDATE source_state SET failures=failures+1,
            rest_until=CASE WHEN failures+1>=?2 THEN max(rest_until, ?3) ELSE rest_until END WHERE source=?1",
    )?
    .execute(params![source, FAILURES_IN_A_ROW, now + HOUR])?;
    Ok(())
}
