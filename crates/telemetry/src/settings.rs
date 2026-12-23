use rusqlite::{CachedStatement, Connection, OptionalExtension as _, params};
use wordperch_store::Sqlite;
use wordperch_telemetry_api::{Collector, DEVELOPMENT_LASTS, Mode, Named, Settings};

#[derive(Debug, Clone, Copy, Default)]
pub struct Telemetry;

fn missing_threads(
    mut found: CachedStatement<'_>,
    all: &[(String, String)],
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut gone = Vec::new();
    for (reader, thread) in all {
        if !found.exists([thread, reader])? {
            gone.push((reader.clone(), thread.clone()));
        }
    }
    Ok(gone)
}

fn missing(mut found: CachedStatement<'_>, ids: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut gone = Vec::new();
    for id in ids {
        if !found.exists([id])? {
            gone.push(id.clone());
        }
    }
    Ok(gone)
}

impl Settings<Sqlite> for Telemetry {
    fn mode(db: &Connection, reader: &str, now: i64) -> rusqlite::Result<Option<Mode>> {
        db.query_row(
            "SELECT since, until FROM development_mode WHERE principal_id=? AND until>?",
            params![reader, now],
            |row| {
                Ok(Mode {
                    since: row.get(0)?,
                    until: row.get(1)?,
                })
            },
        )
        .optional()
    }

    fn modes(db: &Connection, now: i64) -> rusqlite::Result<Vec<(String, Mode)>> {
        db.prepare("SELECT principal_id, since, until FROM development_mode WHERE until>? ORDER BY principal_id")?
            .query_map([now], |row| {
                Ok((
                    row.get(0)?,
                    Mode {
                        since: row.get(1)?,
                        until: row.get(2)?,
                    },
                ))
            })?
            .collect()
    }

    fn turn_on(db: &Connection, reader: &str, now: i64) -> rusqlite::Result<Mode> {
        let mode = Mode {
            since: now,
            until: now.saturating_add(DEVELOPMENT_LASTS),
        };
        db.query_row(
            "INSERT INTO development_mode(principal_id, since, until) VALUES(?1, ?2, ?3)
             ON CONFLICT(principal_id) DO UPDATE SET
                 since=CASE WHEN development_mode.until>?2 THEN development_mode.since ELSE excluded.since END,
                 until=excluded.until
             RETURNING since, until",
            params![reader, mode.since, mode.until],
            |row| {
                Ok(Mode {
                    since: row.get(0)?,
                    until: row.get(1)?,
                })
            },
        )
    }

    fn turn_off(db: &Connection, reader: &str) -> rusqlite::Result<bool> {
        Ok(db.execute("DELETE FROM development_mode WHERE principal_id=?", [reader])? > 0)
    }

    fn collector(db: &Connection) -> rusqlite::Result<Option<Collector>> {
        db.query_row(
            "SELECT address, sealed_key, since FROM telemetry_collector",
            [],
            |row| {
                Ok(Collector {
                    address: row.get(0)?,
                    sealed_key: row.get(1)?,
                    since: row.get(2)?,
                })
            },
        )
        .optional()
    }

    fn keep_collector(db: &Connection, collector: &Collector) -> rusqlite::Result<()> {
        db.execute(
            "INSERT INTO telemetry_collector(singleton, address, sealed_key, since) VALUES(1, ?1, ?2, ?3)
             ON CONFLICT(singleton) DO UPDATE SET
                 address=excluded.address, sealed_key=excluded.sealed_key, since=excluded.since",
            params![collector.address, collector.sealed_key, collector.since],
        )?;
        Ok(())
    }

    fn drop_collector(db: &Connection) -> rusqlite::Result<bool> {
        Ok(db.execute("DELETE FROM telemetry_collector", [])? > 0)
    }

    fn gone(db: &Connection, named: &Named) -> rusqlite::Result<Named> {
        Ok(Named {
            readers: missing(
                db.prepare_cached("SELECT 1 FROM library_reader WHERE id=?")?,
                &named.readers,
            )?,
            threads: missing_threads(
                db.prepare_cached("SELECT 1 FROM ai_thread WHERE id=? AND principal_id=?")?,
                &named.threads,
            )?,
        })
    }
}
