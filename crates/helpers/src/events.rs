use rusqlite::{Connection, params};
use wordperch_creations_api::format::{Creation, When};
use wordperch_helpers_api::{Happened, Helper};
use wordperch_store::Result;

fn kinds(creation: &Creation) -> impl Iterator<Item = (&str, &str)> {
    creation.rules.iter().flat_map(|rule| {
        rule.when.iter().filter_map(|when| match when {
            When::Event { kind, .. } => Some((rule.id.as_str(), kind.as_str())),
            When::Time { .. } | When::Press { .. } => None,
        })
    })
}

pub(crate) fn wait(db: &Connection, helper: &Helper, creation: &Creation) -> Result<()> {
    let waited = db.execute("DELETE FROM helper_waits WHERE helper_id=?", [&helper.id])?;
    if waited == 0 {
        db.execute("DELETE FROM helper_event WHERE helper_id=?", [&helper.id])?;
    }
    for (rule, kind) in kinds(creation) {
        db.execute(
            "INSERT INTO helper_waits(helper_id, principal_id, rule, kind) VALUES(?, ?, ?, ?)
             ON CONFLICT(helper_id, rule, kind) DO NOTHING",
            params![helper.id, helper.principal, rule, kind],
        )?;
    }
    Ok(())
}

pub(crate) fn rest(db: &Connection, helper: &str) -> Result<()> {
    db.execute("DELETE FROM helper_waits WHERE helper_id=?", [helper])?;
    db.execute("DELETE FROM helper_event WHERE helper_id=?", [helper])?;
    Ok(())
}

pub(crate) fn happened(db: &Connection, now: i64, most: usize) -> Result<Vec<Happened>> {
    let mut found = db.prepare_cached(
        "SELECT seq, helper_id, principal_id, rule, kind, subject, book_id, at FROM helper_event
         WHERE look_at<=?
           AND EXISTS(SELECT 1 FROM helper_waits w WHERE w.helper_id=helper_event.helper_id
                        AND w.rule=helper_event.rule AND w.kind=helper_event.kind)
           AND NOT EXISTS(SELECT 1 FROM helper_server WHERE off=1)
           AND NOT EXISTS(SELECT 1 FROM helper_reader r WHERE r.principal_id=helper_event.principal_id AND r.off=1)
         ORDER BY seq LIMIT ?",
    )?;
    let most = i64::try_from(most).unwrap_or(i64::MAX);
    let all = found.query_map([now, most], |row| {
        Ok(Happened {
            seq: row.get(0)?,
            helper: row.get(1)?,
            principal: row.get(2)?,
            rule: row.get(3)?,
            kind: row.get(4)?,
            subject: row.get(5)?,
            book: row.get(6)?,
            at: row.get(7)?,
        })
    })?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn heard(db: &Connection, happened: &Happened) -> Result<()> {
    db.execute("DELETE FROM helper_event WHERE seq=?", [happened.seq])?;
    Ok(())
}
