use rusqlite::{Connection, OptionalExtension as _};
use wordperch_store::{Error, Result};

use super::{
    CHARGES, CURRENCY, Choice, DAY, FREE_TERMS_REQUIRED, MONTH, RETENTION, SPEND_LIMITS_REQUIRED, Usage, metered,
};
use crate::preferences;
use crate::tasks::model::TaskKind;
use crate::tasks::problems::BUDGET;
use wordperch_intelligence_api::assistant::models::TIDY;

pub(super) fn stopped_by<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<Option<&'static str>> {
    let limits = <C::Permissions as wordperch_accounts_api::permissions::Permissions<wordperch_store::Sqlite>>::read(
        db, reader,
    )?;
    let (day, month): (i64, i64) = db.query_row(
        "SELECT COALESCE(SUM(started_at>?2),0), COUNT(*) FROM ai_operation
            WHERE principal_id=?1 AND started_at>?3 AND state<>'refused' AND resolution IS NULL",
        rusqlite::params![reader, now - DAY, now - MONTH],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(if limits.daily_requests.is_some_and(|d| day >= d) {
        Some("daily")
    } else if limits.monthly_requests.is_some_and(|m| month >= m) {
        Some("monthly")
    } else {
        None
    })
}

pub fn within_limits<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<()> {
    match stopped_by::<C>(db, reader, now)? {
        None => Ok(()),
        Some("daily") => Err(Error::Failure("intelligence_limit_daily")),
        Some(_) => Err(Error::Failure("intelligence_limit_monthly")),
    }
}

pub fn spent(db: &Connection, reader: &str, provider: &str, since: i64) -> Result<i64> {
    Ok(db.query_row(
        "SELECT COALESCE(SUM(CASE
            WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?3 THEN cost
            ELSE COALESCE(ceiling,0) END),0)
        FROM ai_operation
        WHERE principal_id=?1 AND provider=?2 AND started_at>?4 AND state<>'refused' AND resolution IS NULL AND charge<>'none'",
        rusqlite::params![reader, provider, CURRENCY, since],
        |r| r.get(0),
    )?)
}

pub(super) fn first(db: &Connection, reader: &str, id: &str) -> Result<i64> {
    Ok(db
        .query_row(
            "SELECT CASE WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=? THEN cost
                WHEN charge='none' OR state='refused' OR resolution IS NOT NULL THEN 0 ELSE COALESCE(ceiling,0) END
            FROM ai_operation WHERE principal_id=? AND id=?",
            rusqlite::params![CURRENCY, reader, id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

pub fn reserve(
    db: &Connection,
    reader: &str,
    provider: &str,
    since: i64,
    compares: Option<&str>,
) -> Result<Option<i64>> {
    let consent: Option<(Option<i64>, Option<i64>)> = db
        .query_row(
            "SELECT per_task,daily FROM reader_spend_consent WHERE principal_id=? AND provider=?",
            [reader, provider],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (per_task, daily) = consent.ok_or(Error::Failure("remote_provider_consent_required"))?;
    if !metered(provider).ok_or(Error::Failure("ai_provider_not_found"))? {
        return Ok(None);
    }
    let per_task = per_task.ok_or(Error::Failure("remote_provider_consent_required"))?;
    let daily = daily.ok_or(Error::Failure("remote_provider_consent_required"))?;
    let ceiling = match compares {
        None => per_task,
        Some(id) => per_task - first(db, reader, id)?,
    };
    if ceiling <= 0 {
        return Err(Error::Failure("intelligence_comparison_limit"));
    }
    if spent(db, reader, provider, since)? + ceiling > daily {
        return Err(Error::Failure("intelligence_limit_spend"));
    }
    Ok(Some(ceiling))
}

pub fn consent_required(provider: &str) -> bool {
    metered(provider).is_some()
}

pub fn quote(
    db: &Connection,
    reader: &str,
    provider: &str,
    task: &str,
    since: i64,
    compares: &str,
) -> Result<crate::study::operations::StudyCost> {
    let ceiling = reserve(db, reader, provider, since, Some(compares))?;
    let estimate = match ceiling {
        None => None,
        Some(ceiling) => db
            .query_row(
                "SELECT CAST(ROUND(AVG(cost)) AS INTEGER) FROM ai_operation WHERE principal_id=? AND provider=? AND \
                 task=? AND charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?",
                [reader, provider, task, CURRENCY],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()?
            .flatten()
            .map(|estimate| estimate.min(ceiling)),
    };
    Ok(crate::study::operations::StudyCost {
        currency: ceiling.map(|_| CURRENCY.to_owned()),
        estimate,
        ceiling,
        free: false,
    })
}

pub fn privacy(db: &Connection, reader: &str, book: Option<&str>) -> Result<(i64, bool)> {
    let Some(book) = book else {
        return Ok((0, false));
    };
    Ok(db.query_row(
        "SELECT coalesce((SELECT revision FROM ai_book_policy WHERE principal_id=?1 AND book_id=?2),0),
            EXISTS (SELECT 1 FROM ai_private_book WHERE principal_id=?1 AND book_id=?2)",
        [reader, book],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

pub fn check(db: &Connection, reader: &str, book: Option<&str>, choice: &Choice) -> Result<()> {
    let (revision, private) = privacy(db, reader, book)?;
    if preferences::read(db, reader)?.revision != choice.preferences || revision != choice.book || private {
        return Err(Error::Failure("provider_grant_required"));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Record<'a> {
    pub reader: &'a str,
    pub book: Option<&'a str>,
    pub task: &'a str,
    pub model: &'a str,
    pub id: &'a str,
    pub destination: &'a str,
    pub provider: Option<&'a str>,
    pub charge: &'a str,
    pub compares: Option<&'a str>,
    pub free_terms: bool,
}

pub fn record<C: crate::Config>(db: &Connection, r: &Record<'_>, now: i64) -> Result<Option<i64>> {
    if !CHARGES.contains(&r.charge) {
        return Err(Error::Internal("Failed requirement."));
    }
    within_limits::<C>(db, r.reader, now)?;
    let free = if r.free_terms {
        Some(preferences::read(db, r.reader)?.settings).filter(|s| s.open_router_free_only)
    } else {
        None
    };
    let since = now - DAY;
    let ceiling = match r.provider.filter(|p| metered(p).is_some()) {
        None => None,
        Some(_) if free.as_ref().is_some_and(|f| f.open_router_free_accepted_at.is_none()) => {
            return Err(Error::Failure(FREE_TERMS_REQUIRED));
        }
        Some(_) if free.is_some() => None,
        Some(provider) if r.free_terms => match reserve(db, r.reader, provider, since, r.compares) {
            Err(Error::Failure("remote_provider_consent_required")) => {
                return Err(Error::Failure(SPEND_LIMITS_REQUIRED));
            }
            other => other?,
        },
        Some(provider) => reserve(db, r.reader, provider, since, r.compares)?,
    };
    let inserted = db.execute(
        "INSERT OR IGNORE INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at,provider,charge,ceiling,compares)
            VALUES(?,?,?,?,?,?,'started',?,?,?,?,?)",
        rusqlite::params![
            r.reader, r.id, r.book, r.task, r.model, r.destination, now, r.provider, r.charge, ceiling, r.compares
        ],
    )?;
    if inserted != 1 {
        return Err(Error::Failure("intelligence_conflict"));
    }
    db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND started_at<?",
        rusqlite::params![r.reader, now - RETENTION],
    )?;
    Ok(ceiling)
}

pub(super) const ABANDONED: i64 = 15 * 60;

pub fn expire_receipts(db: &Connection, now: i64) -> Result<()> {
    db.execute("DELETE FROM voice_bookmark_turn WHERE expires_at<=?", [now])?;
    db.execute(
        "
            UPDATE ai_operation SET state='unknown',finished_at=?,charge=CASE WHEN charge='none' THEN 'none' ELSE 'unknown' END
            WHERE (destination IN ('local','companion-practice','notes-sample','openai') OR provider IS NOT NULL)
                AND finished_at IS NULL AND started_at<=?
        ",
        rusqlite::params![now, now - ABANDONED],
    )?;
    db.execute(
        "DELETE FROM ai_operation WHERE started_at<? AND finished_at IS NOT NULL",
        [now - RETENTION],
    )?;
    Ok(())
}

pub fn reference(db: &Connection, reader: &str, id: &str, reference: &str) -> Result<()> {
    db.execute(
        "UPDATE ai_operation SET reference=? WHERE principal_id=? AND id=? AND reference IS NULL",
        rusqlite::params![wordperch_core::utf16::take(reference, 200), reader, id],
    )?;
    Ok(())
}

pub fn report(db: &Connection, reader: &str, id: &str, end: Option<(&str, i64)>, usage: &Usage) -> Result<bool> {
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT charge,model FROM ai_operation WHERE principal_id=? AND id=?",
            [reader, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((charge, model)) = row else {
        return Ok(false);
    };
    let settled = match charge.as_str() {
        "none" | "allowance" => charge.as_str(),
        _ if usage.cost.is_none() || usage.currency.is_none() => "unknown",
        _ if usage.estimated => "estimate",
        _ => "confirmed",
    };
    let known = settled != "unknown";
    let take = |t: &Option<String>| t.as_deref().map(|t| wordperch_core::utf16::take(t, 200).into_owned());
    let changed = db.execute(
        "UPDATE ai_operation SET state=COALESCE(?,state),finished_at=COALESCE(?,finished_at),charge=?,input_units=?,
            output_units=?,cost=?,currency=?,reference=?,reported_model=?
        WHERE principal_id=? AND id=? AND resolution IS NULL AND (finished_at IS NULL OR state='unknown')",
        rusqlite::params![
            end.map(|(s, _)| s),
            end.map(|(_, at)| at),
            settled,
            usage.input_units,
            usage.output_units,
            usage.cost.filter(|_| known),
            usage.currency.as_deref().filter(|_| known),
            take(&usage.reference),
            take(&usage.model).filter(|m| *m != model),
            reader,
            id
        ],
    )?;
    Ok(changed == 1)
}

pub fn withdraw(db: &Connection, reader: &str, id: &str) -> Result<bool> {
    Ok(db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND id=? AND finished_at IS NULL",
        [reader, id],
    )? == 1)
}

pub fn refuse(db: &Connection, reader: &str, id: &str, now: i64) -> Result<bool> {
    Ok(db.execute(
        "UPDATE ai_operation SET state='refused',charge='none',finished_at=? WHERE principal_id=? AND id=? AND finished_at IS NULL",
        rusqlite::params![now, reader, id],
    )? == 1)
}

pub fn settle(db: &Connection, reader: &str, id: &str, state: &str, now: i64) -> Result<bool> {
    Ok(db.execute(
        "UPDATE ai_operation SET state=?,finished_at=?,charge=CASE WHEN charge='none' THEN 'none' WHEN ?='unknown' THEN 'unknown' ELSE charge END
            WHERE principal_id=? AND id=? AND finished_at IS NULL",
        rusqlite::params![state, now, state, reader, id],
    )? == 1)
}

pub fn failed_state(reason: &str, stopped: bool) -> &'static str {
    if stopped {
        return "cancelled";
    }
    match reason {
        "local_provider_unavailable" | "provider_outcome_unknown" | BUDGET => "unknown",
        "study_job_fenced"
        | "metadata_job_fenced"
        | "study_schedule_grant_required"
        | "provider_grant_required"
        | "provider_task_unsupported"
        | "curator_grant_required" => "cancelled",
        _ => "failed",
    }
}

pub fn kind(task: &str, compares: bool) -> TaskKind {
    if compares {
        return TaskKind::Compare;
    }
    match task {
        "ask" => TaskKind::Ask,
        "explain" => TaskKind::Explain,
        "recap" => TaskKind::Recap,
        "quiz" => TaskKind::Quiz,
        "word" => TaskKind::Word,
        "xray" => TaskKind::Describe,
        "study_prompt" => TaskKind::StudyPrompt,
        "chapter_summary" => TaskKind::PrepareBooks,
        TIDY => TaskKind::Tidy,
        _ => TaskKind::Other,
    }
}

pub const fn title(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Ask => "Question",
        TaskKind::Explain => "Explain",
        TaskKind::Recap => "Recap",
        TaskKind::Quiz => "Quiz",
        TaskKind::Compare => "Compare with a second model",
        TaskKind::Word => "Word",
        TaskKind::Describe => "Describe",
        TaskKind::Talk => "Talk",
        TaskKind::PrepareBooks => "Chapter summaries",
        TaskKind::HomeEdition => "Home edition",
        TaskKind::StudyPrompt => "Study question",
        TaskKind::Tidy => "Tidy notes",
        TaskKind::Preview => "Preview",
        TaskKind::Other => "AI task",
    }
}
