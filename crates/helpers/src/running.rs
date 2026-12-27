use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension as _, Row as Found, params};
use wordperch_creations_api::Creations;
use wordperch_creations_api::run::{Before, Change};
use wordperch_helpers_api::{
    Allowed, Because, Cause, Due, Ended, Fate, Helper, Message, Outcome, Refused, Run, Settle, Settled, Shelved, State,
    Undo, Undone, Usage, limits,
};
use wordperch_store::{CachedReads as _, Result, uuid};

use crate::keeping::{self, one, reader};
use crate::schedule::{self, DAY};
use crate::{diary, events, lists, shelving, stored};

fn read_due(row: &Found<'_>) -> rusqlite::Result<Due> {
    Ok(Due {
        helper: row.get(0)?,
        principal: row.get(1)?,
        rule: row.get(2)?,
        nth: row.get(3)?,
        at: row.get(4)?,
        day: row.get(5)?,
    })
}

pub(crate) fn due(db: &Connection, now: i64, most: usize) -> Result<Vec<Due>> {
    let mut found = db.prepare_cached(
        "SELECT helper_id, principal_id, rule, nth, next_at, next_day FROM helper_due INDEXED BY helper_due_look
         WHERE look_at<=? AND NOT EXISTS(SELECT 1 FROM helper_server WHERE off=1)
           AND NOT EXISTS(SELECT 1 FROM helper_reader r WHERE r.principal_id=helper_due.principal_id AND r.off=1)
         ORDER BY look_at LIMIT ?",
    )?;
    let most = i64::try_from(most).unwrap_or(i64::MAX);
    let all = found.query_map([now, most], read_due)?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn next(db: &Connection, helper: &str) -> Result<Option<Due>> {
    let sql = "SELECT helper_id, principal_id, rule, nth, next_at, next_day FROM helper_due
         WHERE helper_id=? ORDER BY next_at LIMIT 1";
    Ok(db.query_row_cached(sql, [helper], read_due).optional()?)
}

pub(crate) fn fate(db: &Connection, due: &Due, now: i64) -> Result<Fate> {
    let zone = schedule::clock(reader(db, &due.principal)?.zone.as_deref());
    Ok(schedule::fate(due, &zone, now))
}

pub(crate) fn today(db: &Connection, principal: &str, now: i64) -> Result<i64> {
    Ok(schedule::clock(reader(db, principal)?.zone.as_deref()).day_of(now))
}

pub(crate) fn later(db: &Connection, principal: &str, look_at: i64) -> Result<()> {
    db.execute(
        "UPDATE helper_due SET look_at=?1 WHERE principal_id=?2 AND look_at<?1",
        params![look_at, principal],
    )?;
    db.execute(
        "UPDATE helper_event SET look_at=?1 WHERE principal_id=?2 AND look_at<?1",
        params![look_at, principal],
    )?;
    Ok(())
}

fn advance<C: Creations>(db: &Connection, helper: &Helper, due: &Due, now: i64) -> Result<()> {
    let Ok(timed) = keeping::timed::<C>(helper) else {
        return keeping::another_day(db, due, now);
    };
    let zone = schedule::clock(reader(db, &helper.principal)?.zone.as_deref());
    let Some(timed) = timed
        .iter()
        .find(|timed| timed.rule == due.rule && timed.nth == due.nth)
    else {
        return Ok(());
    };
    let day = zone.day_of(now).max(due.day + 1);
    keeping::set_due(db, helper, timed, schedule::on_or_after(timed, &zone, day))
}

struct Written {
    ended: Ended,
    message: Option<String>,
    told: bool,
    about: Option<String>,
    before: Before,
    shelved: Vec<Shelved>,
}

const fn ended_name(ended: Ended) -> &'static str {
    match ended {
        Ended::Done => "done",
        Ended::Nothing => "nothing",
        Ended::Missed => "missed",
        Ended::Waiting => "waiting",
        Ended::Failed => "failed",
    }
}

fn said(changes: &[Change]) -> (Option<String>, Option<String>) {
    let messages = changes.iter().filter_map(|change| match change {
        Change::Message { text, book } => Some((text.as_str(), book.as_ref())),
        Change::Put { .. }
        | Change::Set { .. }
        | Change::Join { .. }
        | Change::Shelve { .. }
        | Change::Write { .. }
        | Change::Send { .. } => None,
    });
    let (texts, books): (Vec<&str>, Vec<Option<&String>>) = messages.unzip();
    let text = texts.join("\n");
    let book = books.into_iter().flatten().next().cloned();
    ((!text.is_empty()).then_some(text), book)
}

fn touched(before: &Before) -> BTreeSet<String> {
    before.rows.iter().map(|swapped| swapped.list.clone()).collect()
}

fn told_on(db: &Connection, helper: &str, day: i64) -> Result<i64> {
    let sql = "SELECT count(*) FROM helper_run WHERE helper_id=? AND day=? AND told=1";
    Ok(db.query_row_cached(sql, params![helper, day], |row| row.get(0))?)
}

fn newest(db: &Connection, helper: &str, count: i64) -> Result<Vec<String>> {
    let mut found =
        db.prepare_cached("SELECT ended FROM helper_run WHERE helper_id=? ORDER BY at DESC, rowid DESC LIMIT ?")?;
    let all = found.query_map(params![helper, count], |row| row.get(0))?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}

fn written<C: Creations>(db: &Connection, helper: &Helper, settle: &Settle<'_>, day: i64) -> Result<Written> {
    let plain = |ended| Written {
        ended,
        message: None,
        told: false,
        about: None,
        before: Before::default(),
        shelved: Vec::new(),
    };
    let pressed = matches!(settle.cause, Cause::Press { .. });
    let changes = match &settle.outcome {
        Outcome::Missed => return Ok(plain(Ended::Missed)),
        Outcome::Failed => return Ok(plain(Ended::Failed)),
        Outcome::Waiting(text) => {
            let again = newest(db, &helper.id, 1)?
                .first()
                .is_some_and(|ended| ended == "waiting");
            return Ok(Written {
                message: Some(text.clone()),
                told: !pressed && !again,
                ..plain(Ended::Waiting)
            });
        }
        Outcome::Ran(changes) if changes.is_empty() => return Ok(plain(Ended::Nothing)),
        Outcome::Ran(changes) => changes,
    };
    let mut kept = lists::kept(db, &helper.id)?;
    let mut before = C::keep(&keeping::read::<C>(helper)?, &mut kept, changes);
    let mut moved = touched(&before);
    if let Some(wrote) = &settle.wrote {
        diary::write(&mut kept, &mut before, &mut moved, wrote);
    }
    lists::write_changed(db, &helper.id, &helper.principal, &kept, &moved)?;
    let (message, about) = said(changes);
    let shelved = shelving::shelved(changes);
    let told = !pressed && message.is_some() && told_on(db, &helper.id, day)? < helper.messages;
    Ok(Written {
        ended: Ended::Done,
        message,
        told,
        about: book(&before)
            .map(str::to_owned)
            .or(about)
            .or_else(|| shelved.first().map(|one| one.book.clone())),
        before,
        shelved,
    })
}

fn trim(db: &Connection, helper: &str, now: i64) -> Result<()> {
    db.execute(
        "DELETE FROM helper_run WHERE helper_id=?1 AND (at<?2 OR rowid IN (
            SELECT rowid FROM helper_run WHERE helper_id=?1 ORDER BY at DESC, rowid DESC LIMIT -1 OFFSET ?3))",
        params![helper, now - limits::RUN_DAYS * DAY, limits::RUNS],
    )?;
    Ok(())
}

fn refused(db: &Connection, helper: &Helper, settle: &Settle<'_>, day: i64) -> Result<Option<Refused>> {
    if helper.version != settle.version || helper.state != State::On {
        return Ok(Some(Refused::Changed));
    }
    if let Cause::Time(due) = settle.cause {
        let same: bool = db.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM helper_due WHERE helper_id=? AND rule=? AND nth=? AND next_at=?)",
            params![helper.id, due.rule, due.nth, due.at],
            |row| row.get(0),
        )?;
        return Ok((!same).then_some(Refused::Changed));
    }
    let runs: i64 = db.query_row_cached(
        "SELECT count(*) FROM helper_run WHERE helper_id=? AND day=?",
        params![helper.id, day],
        |row| row.get(0),
    )?;
    Ok((runs >= limits::RUNS_A_DAY).then_some(Refused::Enough))
}

fn book(before: &Before) -> Option<&str> {
    before
        .rows
        .iter()
        .find_map(|swapped| stored::book(swapped.after.as_ref()?))
}

struct Named<'a> {
    rule: &'a str,
    because: &'static str,
    operation: String,
    day: i64,
}

fn named<'a>(db: &Connection, settle: &Settle<'a>) -> Result<Named<'a>> {
    Ok(match settle.cause {
        Cause::Time(due) => Named {
            rule: &due.rule,
            because: "time",
            operation: format!("time:{}:{}:{}", due.rule, due.nth, due.at),
            day: due.day,
        },
        Cause::Event(happened) => Named {
            rule: &happened.rule,
            because: "event",
            operation: format!("event:{}:{}:{}", happened.rule, happened.kind, happened.subject),
            day: today(db, settle.principal, settle.now)?,
        },
        Cause::Press { rule, operation } => Named {
            rule,
            because: "press",
            operation: format!("press:{operation}"),
            day: today(db, settle.principal, settle.now)?,
        },
    })
}

pub(crate) fn settle<C: Creations>(db: &Connection, settle: &Settle<'_>) -> Result<Allowed<Settled>> {
    let Some(helper) = one(db, settle.principal, settle.helper)? else {
        return Ok(Err(Refused::Gone));
    };
    let Named {
        rule,
        because,
        operation,
        day,
    } = named(db, settle)?;
    let sql = "SELECT id FROM helper_run WHERE helper_id=? AND operation=?";
    let before = db.query_row_cached(sql, [&helper.id, &operation], |row| row.get(0));
    let before = before.optional()?;
    let refused = match before {
        Some(_) => None,
        None => refused(db, &helper, settle, day)?,
    };
    if let Cause::Event(happened) = settle.cause
        && refused != Some(Refused::Changed)
    {
        events::heard(db, happened)?;
    }
    if let Some(run) = before {
        return Ok(Ok(Settled::Before { run }));
    }
    if let Some(refused) = refused {
        return Ok(Err(refused));
    }
    if matches!((settle.cause, &settle.outcome), (Cause::Event(_), Outcome::Ran(changes)) if changes.is_empty()) {
        return Ok(Ok(Settled::Quiet));
    }
    let written = written::<C>(db, &helper, settle, day)?;
    let run = uuid()?;
    db.execute(
        "INSERT INTO helper_run(id, helper_id, principal_id, version, rule, because, operation, day, at, took_ms, ended,
            message, told, book_id) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            run,
            helper.id,
            helper.principal,
            helper.version,
            rule,
            because,
            operation,
            day,
            settle.now,
            settle.took_ms,
            ended_name(written.ended),
            written.message,
            written.told,
            written.about
        ],
    )?;
    lists::remember(db, &run, &helper.principal, &written.before)?;
    shelving::remember(db, &run, &helper.principal, &written.shelved)?;
    if let Cause::Time(due) = settle.cause {
        advance::<C>(db, &helper, due, settle.now)?;
    }
    let last = newest(db, &helper.id, limits::FAILURES)?;
    let failures = i64::try_from(last.iter().filter(|ended| *ended == "failed").count()).unwrap_or(0);
    let stopped = failures >= limits::FAILURES;
    if stopped {
        keeping::stop(db, &helper.id)?;
    }
    trim(db, &helper.id, settle.now)?;
    let message = written.message.filter(|_| written.told).map(|body| Message {
        title: helper.name.clone(),
        body,
        book: written.about,
    });
    Ok(Ok(Settled::Now { run, message, stopped }))
}

fn read_run(row: &Found<'_>) -> rusqlite::Result<Run> {
    let because: String = row.get(3)?;
    let ended: String = row.get(6)?;
    let changed: bool = row.get(10)?;
    let undone: bool = row.get(9)?;
    Ok(Run {
        id: row.get(0)?,
        version: row.get(1)?,
        rule: row.get(2)?,
        because: match because.as_str() {
            "time" => Because::Time,
            "event" => Because::Event,
            _ => Because::Press,
        },
        day: row.get(4)?,
        at: row.get(5)?,
        ended: match ended.as_str() {
            "done" => Ended::Done,
            "nothing" => Ended::Nothing,
            "missed" => Ended::Missed,
            "waiting" => Ended::Waiting,
            _ => Ended::Failed,
        },
        message: row.get(7)?,
        told: row.get(8)?,
        books: Vec::new(),
        undo: match (changed, undone) {
            (_, true) => Undo::Done,
            (true, false) => Undo::Possible,
            (false, false) => Undo::Nothing,
        },
    })
}

pub(crate) fn runs(db: &Connection, principal: &str, helper: &str) -> Result<Vec<Run>> {
    let mut found = db.prepare_cached(
        "SELECT id, version, rule, because, day, at, ended, message, told, undone_at IS NOT NULL,
            EXISTS(SELECT 1 FROM helper_run_row w WHERE w.run_id=helper_run.id)
                OR EXISTS(SELECT 1 FROM helper_run_shelf s WHERE s.run_id=helper_run.id)
         FROM helper_run WHERE helper_id=? AND principal_id=? ORDER BY at DESC, rowid DESC",
    )?;
    let all = found.query_map([helper, principal], read_run)?;
    let mut all = all.collect::<rusqlite::Result<Vec<Run>>>()?;
    let mut books = db.prepare_cached(
        "SELECT book_id FROM helper_run_row WHERE run_id=? AND after IS NOT NULL AND book_id IS NOT NULL
         ORDER BY position",
    )?;
    for run in &mut all {
        let found = books.query_map([&run.id], |row| row.get(0))?;
        run.books = found.collect::<rusqlite::Result<_>>()?;
        for one in shelving::remembered(db, &run.id)? {
            if !run.books.contains(&one.book) {
                run.books.push(one.book);
            }
        }
    }
    Ok(all)
}

pub(crate) fn undo<C: Creations>(
    db: &Connection,
    principal: &str,
    helper: &str,
    run: &str,
    now: i64,
) -> Result<Allowed<Undone>> {
    let sql = "SELECT undone_at IS NOT NULL FROM helper_run WHERE id=? AND helper_id=? AND principal_id=?";
    let undone = db.query_row_cached(sql, [run, helper, principal], |row| row.get::<_, bool>(0));
    match undone.optional()? {
        None => return Ok(Err(Refused::Gone)),
        Some(true) => return Ok(Ok(Undone::default())),
        Some(false) => {}
    }
    let before = lists::remembered(db, run)?;
    let changed = touched(&before);
    let mut kept = lists::kept(db, helper)?;
    let entries = diary::entries(&before);
    let left = C::undo(&mut kept, before);
    lists::write_changed(db, helper, principal, &kept, &changed)?;
    db.execute("UPDATE helper_run SET undone_at=? WHERE id=?", params![now, run])?;
    Ok(Ok(Undone {
        left,
        shelved: shelving::remembered(db, run)?,
        entries,
    }))
}

pub(crate) fn usage(db: &Connection, since: i64) -> Result<Usage> {
    let sql = "SELECT (SELECT count(DISTINCT principal_id) FROM helper), (SELECT count(*) FROM helper),
            count(*), coalesce(sum(took_ms), 0) FROM helper_run WHERE at>=?";
    Ok(db.query_row_cached(sql, [since], |row| {
        Ok(Usage {
            readers: row.get(0)?,
            helpers: row.get(1)?,
            runs: row.get(2)?,
            took_ms: row.get(3)?,
        })
    })?)
}
