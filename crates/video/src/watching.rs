use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{Card, FINISHED_PERCENT, Kind, Report, STARTED_MS, Viewer, Watched};

use crate::contents::whole;
use crate::films::card;
use crate::works;

const MOST_PLACES: u32 = 1_000;
const MOST_HISTORY: u32 = 2_000;

fn unfinished(card: &Card) -> bool {
    card.place.as_ref().is_none_or(|place| place.going || !place.finished)
}

pub(crate) fn after(db: &Connection, viewer: Viewer<'_>, episode: &str) -> Result<Option<Card>> {
    following(db, viewer, episode, |_| true)
}

fn following(
    db: &Connection,
    viewer: Viewer<'_>,
    episode: &str,
    wanted: impl Fn(&Card) -> bool,
) -> Result<Option<Card>> {
    let mut query = db.prepare_cached(
        "SELECT e.id FROM screen_works c JOIN screen_works s ON s.id=c.parent
         JOIN screen_works n ON n.parent=s.parent AND n.kind='SEASON'
         JOIN screen_works e ON e.parent=n.id AND e.kind='EPISODE'
         WHERE c.id=? AND (n.number>s.number OR (n.id=s.id AND e.number>c.number)) AND (s.number>0 OR n.id=s.id)
         ORDER BY n.number, e.number, e.id",
    )?;
    let rows = query.query_map([episode], |row| row.get::<_, String>(0))?;
    for next in rows {
        if let Some(card) = card(db, viewer, &next?)?.filter(&wanted) {
            return Ok(Some(card));
        }
    }
    Ok(None)
}

fn first(db: &Connection, viewer: Viewer<'_>, series: &str) -> Result<Option<Card>> {
    let mut query = db.prepare_cached(
        "SELECT e.id FROM screen_works s JOIN screen_works e ON e.parent=s.id AND e.kind='EPISODE'
         WHERE s.parent=? AND s.kind='SEASON' ORDER BY s.number=0, s.number IS NULL, s.number, e.number, e.id",
    )?;
    let rows = query.query_map([series], |row| row.get::<_, String>(0))?;
    for one in rows {
        if let Some(card) = card(db, viewer, &one?)? {
            return Ok(Some(card));
        }
    }
    Ok(None)
}

fn latest(db: &Connection, reader: &str, series: &str) -> Result<Option<(String, bool)>> {
    Ok(db
        .query_row_cached(
            "SELECT p.work, p.going FROM screen_works s JOIN screen_works e ON e.parent=s.id
             JOIN watch_places p ON p.work=e.id AND p.principal_id=?1 WHERE s.parent=?2
             ORDER BY p.changed_at DESC, s.number DESC, e.number DESC LIMIT 1",
            [reader, series],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

pub(crate) fn up_next(db: &Connection, viewer: Viewer<'_>, series: &str) -> Result<Option<Card>> {
    let Some((episode, going)) = latest(db, viewer.reader, series)? else {
        return first(db, viewer, series);
    };
    if going && let Some(card) = card(db, viewer, &episode)? {
        return Ok(Some(card));
    }
    following(db, viewer, &episode, unfinished)
}

pub(crate) fn going(db: &Connection, viewer: Viewer<'_>, most: usize) -> Result<Vec<Card>> {
    if viewer.sources.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = db.prepare_cached(
        "SELECT work, going FROM watch_places WHERE principal_id=? ORDER BY changed_at DESC, work LIMIT ?",
    )?;
    let rows = query.query_map(params![viewer.reader, MOST_PLACES], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
    })?;
    let (mut seen, mut out) = (Vec::new(), Vec::new());
    for row in rows {
        let (work, going) = row?;
        let root = works::root(db, &work)?;
        if seen.contains(&root) {
            continue;
        }
        let found = if root != work {
            up_next(db, viewer, &root)?
        } else if going {
            card(db, viewer, &work)?
        } else {
            None
        };
        out.extend(found);
        if out.len() >= most {
            break;
        }
        seen.push(root);
    }
    Ok(out)
}

pub(crate) fn last_watched(db: &Connection, reader: &str, first: &str) -> Result<Option<i64>> {
    let newest = db
        .query_row_cached(
            "SELECT work, changed_at FROM watch_places WHERE principal_id=? ORDER BY changed_at DESC, work LIMIT 1",
            [reader],
            |row| Ok((row.get::<_, String>(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((work, at)) = newest else {
        return Ok(None);
    };
    Ok((works::root(db, &work)? == works::root(db, first)?).then_some(at))
}

fn begins(length: Option<u64>) -> u64 {
    length.map_or(STARTED_MS, |length| STARTED_MS.min(length / 50))
}

fn remember(tx: &Transaction<'_>, work: &str) -> Result<()> {
    let root = works::root(tx, work)?;
    works::remember_name(tx, &root)
}

pub(crate) fn report(tx: &Transaction<'_>, reader: &str, work: &str, told: &Report<'_>) -> Result<()> {
    let kind = works::find(tx, work)?.map(|work| work.kind);
    if !matches!(kind, Some(Kind::Film | Kind::Episode)) {
        return Ok(());
    }
    let length = told.duration_ms.filter(|length| *length > 0);
    let at = length.map_or(told.at_ms, |length| told.at_ms.min(length));
    let finished = length.is_some_and(|length| at.saturating_mul(100) >= length.saturating_mul(FINISHED_PERCENT));
    let kept =
        if at < begins(length) {
            tx.execute(
            "UPDATE watch_places SET at_ms=?3, changed_at=?4, said_by=?5 WHERE principal_id=?1 AND work=?2 AND going",
            params![reader, work, whole(at), told.now, told.device],
        )?
        } else {
            tx.execute(
            "INSERT INTO watch_places(principal_id, work, at_ms, duration_ms, finished_at, going, changed_at, said_by)
             VALUES (?1, ?2, ?3, ?4, CASE WHEN ?5 THEN ?6 END, NOT ?5, ?6, ?7)
             ON CONFLICT(principal_id, work) DO UPDATE SET at_ms=excluded.at_ms, duration_ms=excluded.duration_ms,
                 finished_at=COALESCE(excluded.finished_at, finished_at), going=excluded.going,
                 changed_at=excluded.changed_at, said_by=excluded.said_by",
            params![reader, work, whole(at), length.map(whole), finished, told.now, told.device],
        )?
        };
    if kept == 0 {
        return Ok(());
    }
    let new = tx.execute(
        "INSERT INTO watch_history(id, principal_id, work, started_at, ended_at) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(id) DO NOTHING",
        params![told.play, reader, work, told.started_at, told.now.max(told.started_at)],
    )?;
    if new == 0 {
        tx.execute(
            "UPDATE watch_history SET ended_at=max(ended_at, ?3) WHERE id=?1 AND principal_id=?2",
            params![told.play, reader, told.now],
        )?;
        return Ok(());
    }
    tx.execute(
        "DELETE FROM watch_history WHERE principal_id=?1 AND id IN (SELECT id FROM watch_history
             WHERE principal_id=?1 ORDER BY started_at DESC, id LIMIT -1 OFFSET ?2)",
        params![reader, MOST_HISTORY],
    )?;
    remember(tx, work)
}

pub(crate) fn mark(tx: &Transaction<'_>, reader: &str, work: &str, watched: bool, now: i64) -> Result<()> {
    if !watched {
        tx.execute(
            "DELETE FROM watch_places WHERE principal_id=?1 AND work IN (SELECT w.id FROM screen_works w
                 WHERE w.id=?2 OR w.parent=?2 OR w.parent IN (SELECT s.id FROM screen_works s WHERE s.parent=?2))",
            [reader, work],
        )?;
        return Ok(());
    }
    let marked = tx.execute(
        "INSERT INTO watch_places(principal_id, work, at_ms, duration_ms, finished_at, going, changed_at, said_by)
         SELECT ?1, w.id, 0, NULL, ?3, 0, ?3, NULL FROM screen_works w WHERE w.kind IN ('FILM', 'EPISODE')
             AND (w.id=?2 OR w.parent=?2 OR w.parent IN (SELECT s.id FROM screen_works s WHERE s.parent=?2))
         ON CONFLICT(principal_id, work) DO UPDATE SET at_ms=0, finished_at=excluded.finished_at, going=0,
             changed_at=excluded.changed_at, said_by=NULL",
        params![reader, work, now],
    )?;
    if marked > 0 { remember(tx, work) } else { Ok(()) }
}

pub(crate) fn keep_off_tv(tx: &Transaction<'_>, reader: &str, work: &str, off: bool) -> Result<()> {
    let root = works::root(tx, work)?;
    if off {
        tx.execute(
            "INSERT INTO watch_off_tv(principal_id, work) VALUES (?, ?) ON CONFLICT DO NOTHING",
            [reader, &root],
        )?;
        works::remember_name(tx, &root)?;
    } else {
        tx.execute(
            "DELETE FROM watch_off_tv WHERE principal_id=? AND work=?",
            [reader, &root],
        )?;
    }
    Ok(())
}

pub(crate) fn history(db: &Connection, viewer: Viewer<'_>, before: Option<i64>, most: usize) -> Result<Vec<Watched>> {
    let mut query = db.prepare_cached(
        "SELECT work, started_at, ended_at FROM watch_history WHERE principal_id=?1 AND (?2 IS NULL OR started_at<?2)
         ORDER BY started_at DESC, id",
    )?;
    let rows = query.query_map(params![viewer.reader, before], |row| {
        Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (work, started_at, ended_at) = row?;
        if let Some(card) = card(db, viewer, &work)? {
            out.push(Watched {
                card,
                started_at,
                ended_at,
            });
        }
        if out.len() >= most {
            break;
        }
    }
    Ok(out)
}

pub(crate) fn forget_history(tx: &Transaction<'_>, reader: &str) -> Result<()> {
    tx.execute("DELETE FROM watch_history WHERE principal_id=?", [reader])?;
    Ok(())
}
