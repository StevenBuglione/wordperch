use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::numeric::{Approx, Saturate};
use wordperch_store::Result;

use super::{Delivery, Due, EventRow, MAX_ATTEMPTS, Outcome, config, own};

const WAIT_SECONDS: i64 = 300;

pub fn deliveries(db: &Connection, principal: &str, id: &str) -> Result<Vec<Delivery>> {
    own(db, principal, id)?;
    let mut statement = db.prepare(
        "SELECT d.event_id, e.kind, e.book_id, e.at, d.state, d.attempts, d.detail, d.finished_at, d.next_at
         FROM automation_delivery d JOIN automation_event e ON e.id=d.event_id WHERE d.automation_id=? ORDER BY d.seq DESC LIMIT 50",
    )?;
    let rows = statement.query_map([id], |r| {
        let state: String = r.get(4)?;
        let next: Option<i64> = r.get(8)?;
        Ok(Delivery {
            event: r.get(0)?,
            kind: r.get(1)?,
            book_id: r.get(2)?,
            happened_at: r.get(3)?,
            next_at: if state == "pending" {
                Some(next.unwrap_or(0))
            } else {
                None
            },
            state,
            attempts: r.get(5)?,
            detail: r.get(6)?,
            finished_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn drop_delivered_events(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_event WHERE NOT EXISTS (SELECT 1 FROM automation_delivery d WHERE d.event_id=automation_event.id)",
        [],
    )?;
    Ok(())
}

pub fn prune(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_delivery WHERE state<>'pending' AND seq NOT IN (
            SELECT seq FROM (SELECT seq, ROW_NUMBER() OVER (PARTITION BY automation_id ORDER BY seq DESC) AS n
                FROM automation_delivery WHERE state<>'pending') WHERE n<=?)",
        [100],
    )?;
    drop_delivered_events(db)
}

pub fn due(db: &Connection, now: i64, limit: i64, hooks: bool) -> Result<Vec<Due>> {
    let others = if hooks { "" } else { "AND a.target<>'hook'" };
    let mut statement = db.prepare(&format!(
        "SELECT d.seq, d.automation_id, d.event_id, d.attempts FROM automation_delivery d JOIN automation a ON a.id=d.automation_id
         WHERE d.state='pending' AND a.paused=0 AND d.next_at<=?1 {others}
           AND d.seq=(SELECT MIN(h.seq) FROM automation_delivery h JOIN automation_event e ON e.id=h.event_id
               WHERE h.automation_id=d.automation_id AND h.state='pending' AND NOT EXISTS (
                   SELECT 1 FROM automation_delivery w JOIN automation_event about ON about.id=w.event_id
                   WHERE w.automation_id=h.automation_id AND w.state='pending' AND w.attempts=0 AND w.next_at>?1
                     AND w.seq<=h.seq AND about.book_id=e.book_id))
         ORDER BY d.next_at, d.seq LIMIT ?2"
    ))?;
    let rows = statement.query_map(params![now, limit], |r| {
        Ok(Due {
            seq: r.get(0)?,
            automation: r.get(1)?,
            event: r.get(2)?,
            attempts: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn event_row(db: &Connection, id: &str) -> Result<Option<EventRow>> {
    let row = db
        .query_row(
            "SELECT id, principal_id, kind, book_id, data, at FROM automation_event WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, principal, kind, book, data, at)) = row else {
        return Ok(None);
    };
    Ok(Some(EventRow {
        id,
        principal,
        kind,
        book,
        data: config(&data)?,
        at,
    }))
}

pub fn backoff(attempts: i64, retry_after: Option<i64>, jitter: f64) -> i64 {
    let shift = (attempts - 1).clamp(0, 20);
    let base = (30_i64 << shift).min(6 * 3600);
    let jittered = base + Saturate::<i64>::saturate(Approx::<f64>::approx(base) * jitter);
    jittered.max(retry_after.unwrap_or(0).min(24 * 3600))
}

pub fn jitter() -> f64 {
    let mut bytes = [0_u8; 8];
    if wordperch_crypto::random(&mut bytes).is_err() {
        return 0.0;
    }
    let unit = Approx::<f64>::approx(u64::from_le_bytes(bytes) >> 11) / Approx::<f64>::approx(1_u64 << 53);
    unit * 0.25
}

pub fn finish(db: &Connection, item: &Due, outcome: &Outcome, now: i64, jitter: f64) -> Result<()> {
    let attempts = if matches!(outcome, Outcome::Waits(_)) {
        0
    } else {
        item.attempts + 1
    };
    let (state, next) = match outcome {
        Outcome::Delivered(_) => ("delivered", now),
        Outcome::Skipped(_) => ("skipped", now),
        Outcome::Failed(_) => ("failed", now),
        Outcome::Waits(_) => ("pending", now + WAIT_SECONDS),
        Outcome::Retry(_, after) => {
            if attempts >= MAX_ATTEMPTS {
                ("failed", now)
            } else {
                ("pending", now + backoff(attempts, *after, jitter))
            }
        }
    };
    let detail = match outcome {
        Outcome::Retry(detail, _) if state == "failed" => Some(format!("{detail} Gave up after {attempts} tries.")),
        other @ (Outcome::Delivered(_)
        | Outcome::Skipped(_)
        | Outcome::Retry(..)
        | Outcome::Waits(_)
        | Outcome::Failed(_)) => other.detail().map(str::to_owned),
    };
    let finished = (state != "pending").then_some(now);
    db.execute(
        "UPDATE automation_delivery SET state=?, attempts=?, next_at=?, detail=?, finished_at=? WHERE seq=?",
        params![state, attempts, next, detail, finished, item.seq],
    )?;
    let shown = if state == "pending" { "retrying" } else { state };
    db.execute(
        "UPDATE automation SET last_state=?, last_at=?, last_detail=? WHERE id=?",
        params![shown, now, detail, item.automation],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{backoff, jitter};

    #[test]
    fn the_backoff_doubles_from_thirty_seconds_up_to_six_hours() {
        assert_eq!(backoff(1, None, 0.0), 30);
        assert_eq!(backoff(1, None, 0.249), 37);
        assert_eq!(backoff(3, None, 0.0), 120);
        assert_eq!(backoff(30, None, 0.0), 21_600);
        assert_eq!(backoff(1, Some(600), 0.0), 600);
        assert_eq!(backoff(1, Some(999_999), 0.0), 86_400);
        assert!((0.0..0.25).contains(&jitter()));
    }
}
