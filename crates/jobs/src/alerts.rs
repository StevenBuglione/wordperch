use rusqlite::{Connection, OptionalExtension as _, params};

use wordperch_jobs_api::alerts::{AlertKind, Finding, KnownRelease, Round};

pub fn settle(db: &Connection, round: &Round) -> rusqlite::Result<Vec<Finding>> {
    for (kind, subject) in kept(db)? {
        let same = |found: AlertKind, about: &str| found.name() == kind && about == subject;
        let stands = round.found.iter().any(|found| same(found.kind, &found.subject))
            || round.unsure.iter().any(|(found, about)| same(*found, about));
        if !stands {
            db.execute("DELETE FROM server_alert WHERE kind=? AND subject=?", [&kind, &subject])?;
        }
    }
    let mut started = Vec::new();
    for found in &round.found {
        let new = db.execute(
            "INSERT OR IGNORE INTO server_alert(kind, subject, name, since) VALUES(?,?,?,?)",
            params![found.kind.name(), found.subject, found.name, found.since],
        )? == 1;
        if new {
            started.push(found.clone());
        } else {
            db.execute(
                "UPDATE server_alert SET name=? WHERE kind=? AND subject=?",
                params![found.name, found.kind.name(), found.subject],
            )?;
        }
    }
    Ok(started)
}

fn kept(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare("SELECT kind, subject FROM server_alert")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

pub fn standing(db: &Connection, now: i64) -> rusqlite::Result<Vec<Finding>> {
    findings(db, now, false)
}

pub fn set_aside(db: &Connection, now: i64) -> rusqlite::Result<Vec<Finding>> {
    findings(db, now, true)
}

fn findings(db: &Connection, now: i64, put_off: bool) -> rusqlite::Result<Vec<Finding>> {
    let rows: Vec<(String, String, String, i64)> = db
        .prepare(
            "SELECT kind, subject, name, since FROM server_alert WHERE (COALESCE(snoozed_until, 0) > ?1) = ?2
             ORDER BY since, kind, subject",
        )?
        .query_map(params![now, put_off], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(kind, subject, name, since)| {
            Some(Finding {
                kind: AlertKind::parse(&kind)?,
                subject,
                name,
                since,
            })
        })
        .collect())
}

pub fn snooze(db: &Connection, kind: AlertKind, subject: &str, until: i64) -> rusqlite::Result<bool> {
    Ok(db.execute(
        "UPDATE server_alert SET snoozed_until=? WHERE kind=? AND subject=?",
        params![until, kind.name(), subject],
    )? == 1)
}

pub fn failed_backup(db: &Connection) -> rusqlite::Result<Option<i64>> {
    let last: Option<(String, i64)> = db
        .query_row(
            "SELECT state, finished_at FROM server_job WHERE kind='backup' AND state IN ('done','failed')
             AND finished_at IS NOT NULL ORDER BY finished_at DESC, state LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(last.filter(|(state, _)| state == "failed").map(|(_, at)| at))
}

pub fn finished_backup(db: &Connection) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "SELECT max(finished_at) FROM server_job WHERE kind='backup' AND state='done'",
        [],
        |row| row.get(0),
    )
}

pub fn tried_nightly(db: &Connection) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "SELECT max(finished_at) FROM server_job WHERE kind='backup' AND subject='nightly'",
        [],
        |row| row.get(0),
    )
}

pub fn release(db: &Connection) -> rusqlite::Result<Option<KnownRelease>> {
    db.query_row(
        "SELECT version, notes_url, checked_at FROM server_release WHERE singleton=1",
        [],
        |row| {
            Ok(KnownRelease {
                version: row.get(0)?,
                notes: row.get(1)?,
                checked_at: row.get(2)?,
            })
        },
    )
    .optional()
}

pub fn keep_release(db: &Connection, release: &KnownRelease) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO server_release(singleton, version, notes_url, checked_at) VALUES(1,?,?,?)
         ON CONFLICT(singleton) DO UPDATE SET version=excluded.version, notes_url=excluded.notes_url,
           checked_at=excluded.checked_at",
        params![release.version, release.notes, release.checked_at],
    )?;
    Ok(())
}
