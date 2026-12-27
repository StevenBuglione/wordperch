use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_intelligence_api::assistant::models::{PLACE, TIDY};
use wordperch_intelligence_api::tasks::problems::{NOTES_DAILY, NOTES_WAITED};
use wordperch_intelligence_api::usage::{NOTES_A_DAY, PLACES_A_DAY, Resting};
use wordperch_providers_api::codes;
use wordperch_providers_api::routes::ACCOUNT_PREFIX;
use wordperch_store::Result;

use super::{DAY, summary};
use crate::preferences;

const NEARLY: (i64, i64) = (4, 5);

const fn nearly(used: i64, most: i64) -> bool {
    used.saturating_mul(NEARLY.1) >= most.saturating_mul(NEARLY.0)
}

fn used_up(problem: &str) -> bool {
    problem.starts_with("intelligence_limit_") || matches!(codes::suffix(problem), Some("account" | "credit" | "quota"))
}

fn sent_today(db: &Connection, reader: &str, task: &str, now: i64) -> Result<i64> {
    Ok(db.query_row(
        "SELECT count(*) FROM ai_operation WHERE principal_id=? AND task=? AND started_at>?",
        params![reader, task, now - DAY],
        |row| row.get(0),
    )?)
}

fn chosen(db: &Connection, reader: &str) -> Result<Option<String>> {
    let model = preferences::read(db, reader)?.settings.default_model;
    Ok(Some(model).filter(|model| model.starts_with(ACCOUNT_PREFIX)))
}

fn refused_today(db: &Connection, reader: &str, chosen: Option<&str>, now: i64) -> Result<bool> {
    let mut statement = db.prepare_cached(
        "SELECT problem FROM ai_task WHERE principal_id=?1 AND finished_at>?2 AND problem IS NOT NULL
            AND (?3 IS NULL OR provider IS NULL OR provider->>'$.id'=?3)",
    )?;
    let mut problems = statement.query_map(params![reader, (now - DAY) * 1_000, chosen], |row| {
        row.get::<_, String>(0)
    })?;
    Ok(problems.any(|problem| problem.is_ok_and(|problem| used_up(&problem))))
}

fn almost_full(db: &Connection, reader: &str, chosen: Option<&str>, now: i64) -> Result<bool> {
    let newest: Option<(i64, Option<i64>)> = db
        .prepare_cached(
            "SELECT provider->>'$.plan.used',provider->>'$.plan.resetsAt' FROM ai_task
             WHERE principal_id=?1 AND started_at>?2 AND provider->'$.plan' IS NOT NULL
                AND (?3 IS NULL OR provider->>'$.id'=?3)
             ORDER BY started_at DESC,rowid DESC LIMIT 1",
        )?
        .query_row(params![reader, (now - DAY) * 1_000, chosen], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    Ok(newest.is_some_and(|(used, resets)| nearly(used, 100) && resets.is_none_or(|resets| resets > now)))
}

pub fn resting<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<Option<Resting>> {
    if sent_today(db, reader, TIDY, now)? >= NOTES_A_DAY {
        return Ok(Some(Resting::Daily));
    }
    Ok(near_a_limit::<C>(db, reader, now)?.then_some(Resting::Plan))
}

pub fn may_place<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<bool> {
    Ok(sent_today(db, reader, PLACE, now)? < PLACES_A_DAY
        && !answering(db, reader)?
        && !near_a_limit::<C>(db, reader, now)?)
}

fn near_a_limit<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<bool> {
    let chosen = chosen(db, reader)?;
    let used = summary::<C>(db, reader, now)?;
    let limits = [(used.day, used.limits.daily), (used.month, used.limits.monthly)];
    let requests = limits
        .into_iter()
        .any(|(used, most)| most.is_some_and(|most| nearly(used, most)));
    let money = used.spend.iter().any(|spend| {
        let theirs = chosen
            .as_ref()
            .is_none_or(|chosen| chosen.strip_prefix(ACCOUNT_PREFIX) == Some(&spend.provider));
        theirs && spend.daily > 0 && nearly(spend.spent, spend.daily)
    });
    Ok(requests
        || money
        || almost_full(db, reader, chosen.as_deref(), now)?
        || refused_today(db, reader, chosen.as_deref(), now)?)
}

pub fn set_aside(db: &Connection, reader: &str, book: &str, heading: &str) -> Result<Option<i64>> {
    let last: Option<(Option<String>, Option<i64>)> = db
        .query_row(
            "SELECT problem,finished_at FROM ai_task WHERE principal_id=? AND kind='tidy' AND book_id=? AND instr(title,?)=1
             ORDER BY started_at DESC,rowid DESC LIMIT 1",
            [reader, book, heading],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(match last {
        Some((Some(problem), Some(at))) if postponed(&problem) => Some(at / 1_000),
        _ => None,
    })
}

pub fn postponed(problem: &str) -> bool {
    [NOTES_WAITED, NOTES_DAILY].contains(&problem) || used_up(problem)
}

pub fn answering(db: &Connection, reader: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ai_task WHERE principal_id=? AND status IN ('queued','running')
            AND kind<>'tidy' AND origin='reader')",
        [reader],
        |row| row.get(0),
    )?)
}
