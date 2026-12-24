mod service;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::java;
use wordperch_store::{Error, Result};

use crate::grants;
pub use wordperch_study_api::metadata::{
    AdminJob, AdminJobs, Batch, Batches, Deleted, Item, Job, NewBatch, NewSchedule, Schedule, Update, Zoned,
};

const JOB: &str = "id, batch_id, series_id, edition_id, pinned_source_sha256, recipe, language, visibility,
    provider_profile, state, attempt, completed_stages, total_stages, reason, created_at, updated_at";

fn job_row(r: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        batch_id: r.get(1)?,
        series_id: r.get(2)?,
        edition_id: r.get(3)?,
        pinned_source_sha256: r.get(4)?,
        recipe: r.get(5)?,
        language: r.get(6)?,
        visibility: r.get(7)?,
        provider_profile: r.get(8)?,
        state: r.get(9)?,
        attempt: r.get(10)?,
        completed_stages: r.get(11)?,
        total_stages: r.get(12)?,
        reason: r.get(13)?,
        created_at: r.get(14)?,
        updated_at: r.get(15)?,
    })
}

pub fn batch(db: &Connection, principal: &str, id: &str) -> Result<Batch> {
    type Head = (String, String, String, String, Option<String>, i64);
    let head: Head = db
        .query_row(
            "SELECT recipe, language, visibility, provider_profile, schedule_id, created_at
            FROM metadata_batch WHERE id=? AND principal_id=?",
            [id, principal],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?
        .ok_or(Error::Failure("metadata_batch_not_found"))?;
    let jobs: Vec<Job> = db
        .prepare(&format!(
            "SELECT {JOB} FROM metadata_job WHERE batch_id=? AND principal_id=? ORDER BY created_at, id"
        ))?
        .query_map([id, principal], job_row)?
        .collect::<rusqlite::Result<_>>()?;
    let count = |states: &[&str]| jobs.iter().filter(|j| states.contains(&j.state.as_str())).count();
    Ok(Batch {
        id: id.to_owned(),
        completed: count(&["succeeded"]),
        partial: count(&["partial"]),
        blocked: count(&["blocked"]),
        pending: count(&["queued", "running"]),
        failed: count(&["failed"]),
        cancelled: count(&["cancelled"]),
        recipe: head.0,
        language: head.1,
        visibility: head.2,
        provider_profile: head.3,
        schedule_id: head.4,
        created_at: head.5,
        jobs,
    })
}

pub fn batches(db: &Connection, principal: &str) -> Result<Batches> {
    let ids: Vec<String> = db
        .prepare("SELECT id FROM metadata_batch WHERE principal_id=? ORDER BY created_at DESC, id LIMIT 20")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let batches = ids.iter().map(|id| batch(db, principal, id)).collect::<Result<_>>()?;
    Ok(Batches { batches })
}

pub fn job(db: &Connection, principal: &str, id: &str) -> Result<Job> {
    db.query_row(
        &format!("SELECT {JOB} FROM metadata_job WHERE id=? AND principal_id=?"),
        [id, principal],
        job_row,
    )
    .optional()?
    .ok_or(Error::Failure("metadata_job_not_found"))
}

pub fn job_owner(db: &Connection, id: &str) -> Result<String> {
    db.query_row("SELECT principal_id FROM metadata_job WHERE id=?", [id], |r| r.get(0))
        .optional()?
        .ok_or(Error::Failure("metadata_job_not_found"))
}

pub fn cancel(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Job> {
    let mut current = job(db, principal, id)?;
    if current.state != "queued" && current.state != "running" {
        return Ok(current);
    }
    db.execute(
        "UPDATE metadata_job SET state='cancelled', fence=NULL, updated_at=? WHERE id=? AND principal_id=?",
        params![now, id, principal],
    )?;
    "cancelled".clone_into(&mut current.state);
    current.updated_at = now;
    Ok(current)
}

pub fn retry(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Job> {
    let current = job(db, principal, id)?;
    if !["failed", "partial", "blocked", "cancelled"].contains(&current.state.as_str()) {
        return Err(Error::Failure("metadata_job_not_retryable"));
    }
    require_grant(
        db,
        &current.batch_id,
        principal,
        &current.provider_profile,
        &current.visibility,
    )?;
    db.execute(
        "UPDATE metadata_job SET state='queued', attempt=attempt+1, reason=NULL, fence=NULL, lease_until=NULL,
            completed_stages=0, total_stages=1, updated_at=?
        WHERE id=? AND principal_id=?",
        params![now, id, principal],
    )?;
    job(db, principal, id)
}

fn require_grant(db: &Connection, batch: &str, principal: &str, profile: &str, visibility: &str) -> Result<()> {
    let row: Option<(Option<String>, Option<String>, Option<bool>)> = db
        .query_row(
            "SELECT b.schedule_id, s.id, s.paused FROM metadata_batch b
            LEFT JOIN metadata_schedule s ON s.id=b.schedule_id AND s.principal_id=b.principal_id
              AND s.provider_profile=b.provider_profile AND s.visibility=b.visibility
            WHERE b.id=? AND b.principal_id=? AND b.provider_profile=? AND b.visibility=?",
            [batch, principal, profile, visibility],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (schedule, live, paused) = row.ok_or(Error::Failure("metadata_job_not_retryable"))?;
    let scheduled = schedule.is_some();
    if scheduled && (live.is_none() || paused == Some(true)) {
        return Err(Error::Failure("study_schedule_grant_required"));
    }
    if !grants::can_use(db, principal, profile, scheduled)? {
        return Err(Error::Failure(if scheduled {
            "study_schedule_grant_required"
        } else {
            "provider_grant_required"
        }));
    }
    if visibility == "shared" && !grants::is_curator(db, principal)? {
        return Err(Error::Failure("curator_grant_required"));
    }
    Ok(())
}

pub fn admin_jobs(db: &Connection) -> Result<AdminJobs> {
    let jobs = db
        .prepare(
            "SELECT j.id, j.series_id, COALESCE((SELECT title FROM catalog_book b WHERE b.book_id=j.series_id
                ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=b.copy_id) LIMIT 1),
                'A book no longer on the server'),
               r.name, j.visibility, j.recipe, j.state, j.attempt, j.completed_stages, j.total_stages, j.reason,
               j.created_at, j.updated_at
            FROM metadata_job j JOIN library_reader r ON r.id=j.principal_id
            ORDER BY CASE j.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END, j.updated_at DESC, j.id
            LIMIT 100",
        )?
        .query_map([], |r| {
            Ok(AdminJob {
                id: r.get(0)?,
                series_id: r.get(1)?,
                title: r.get(2)?,
                reader: r.get(3)?,
                visibility: r.get(4)?,
                recipe: r.get(5)?,
                state: r.get(6)?,
                attempt: r.get(7)?,
                completed_stages: r.get(8)?,
                total_stages: r.get(9)?,
                reason: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let count = |state: &str| -> Result<i64> {
        Ok(db.query_row("SELECT COUNT(*) FROM metadata_job WHERE state=?", [state], |r| r.get(0))?)
    };
    Ok(AdminJobs {
        jobs,
        running: count("running")?,
        queued: count("queued")?,
        failed: count("failed")?,
    })
}

pub fn expire(db: &Connection, now: i64) -> Result<()> {
    db.execute(
        "UPDATE metadata_job SET state='blocked', reason='provider_outcome_unknown', fence=NULL, updated_at=?
        WHERE state='running' AND lease_until<=?",
        [now, now],
    )?;
    Ok(())
}

pub fn schedule(db: &Connection, principal: &str, id: &str) -> Result<Zoned<Schedule>> {
    let items = db
        .prepare(
            "SELECT series_id, edition_id, pinned_source_sha256 FROM metadata_schedule_item WHERE schedule_id=?
            ORDER BY series_id",
        )?
        .query_map([id], |r| {
            Ok(Item {
                series_id: r.get(0)?,
                edition_id: r.get(1)?,
                pinned_source_sha256: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let found = db
        .query_row(
            "SELECT etag, rule, local_time, day_of_week, zone_id, recipe, language, visibility,
                provider_profile, paused, next_run_utc, skipped_missed_count, created_at, updated_at
            FROM metadata_schedule WHERE id=? AND principal_id=?",
            [id, principal],
            |r| {
                Ok(Schedule {
                    id: id.to_owned(),
                    etag: r.get(0)?,
                    rule: r.get(1)?,
                    local_time: r.get(2)?,
                    day_of_week: r.get(3)?,
                    zone_id: r.get(4)?,
                    recipe: r.get(5)?,
                    language: r.get(6)?,
                    visibility: r.get(7)?,
                    provider_profile: r.get(8)?,
                    paused: r.get::<_, i64>(9)? == 1,
                    next_run_utc: r.get(10)?,
                    next_run_local: None,
                    skipped_missed_count: r.get(11)?,
                    items,
                    created_at: r.get(12)?,
                    updated_at: r.get(13)?,
                })
            },
        )
        .optional()?;
    let mut view = found.ok_or(Error::Failure("metadata_schedule_not_found"))?;
    if let Some(next) = view.next_run_utc {
        match java::zone_of(&view.zone_id) {
            Ok(zone) => view.next_run_local = Some(zone.date_time(next)),
            Err(refusal) => return Ok(Zoned::Unreadable(refusal.message().to_owned())),
        }
    }
    Ok(Zoned::Done(view))
}

pub fn schedules(db: &Connection, principal: &str) -> Result<Zoned<Vec<Schedule>>> {
    let ids: Vec<String> = db
        .prepare("SELECT id FROM metadata_schedule WHERE principal_id=? ORDER BY created_at DESC, id")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(ids.len());
    for id in &ids {
        match schedule(db, principal, id)? {
            Zoned::Done(view) => out.push(view),
            Zoned::Unreadable(message) => return Ok(Zoned::Unreadable(message)),
        }
    }
    Ok(Zoned::Done(out))
}

pub fn next_run(rule: &str, local_time: &str, day_of_week: Option<i32>, zone: &str, after: i64) -> Result<i64> {
    let invalid = || Error::Failure("invalid_metadata_schedule");
    let zone = java::zone_of(zone).map_err(|_| invalid())?;
    let &[hour_tens, hour_ones, b':', minute_tens, minute_ones] = local_time.as_bytes() else {
        return Err(invalid());
    };
    let valid = matches!((hour_tens, hour_ones), (b'0' | b'1', b'0'..=b'9') | (b'2', b'0'..=b'3'))
        && matches!((minute_tens, minute_ones), (b'0'..=b'5', b'0'..=b'9'));
    if !valid {
        return Err(invalid());
    }
    let digits = |tens: u8, ones: u8| i64::from(tens - b'0') * 10 + i64::from(ones - b'0');
    let time = digits(hour_tens, hour_ones) * 3600 + digits(minute_tens, minute_ones) * 60;
    let mut date = zone.day_of(after);
    let step = match rule {
        "daily" => 1,
        "weekly" => {
            let target = i64::from(day_of_week.filter(|d| (1..=7).contains(d)).ok_or_else(invalid)?);
            date += (target - java::day_of_week(date)).rem_euclid(7);
            7
        }
        _ => return Err(invalid()),
    };
    for _ in 0..400 {
        if let Some(at) = zone.instant_of(date * 86_400 + time)
            && at > after
        {
            return Ok(at);
        }
        date += step;
    }
    Err(invalid())
}

pub fn update(db: &Connection, principal: &str, id: &str, change: &Update, now: i64) -> Result<Zoned<Schedule>> {
    let current = match schedule(db, principal, id)? {
        Zoned::Done(current) => current,
        Zoned::Unreadable(message) => return Ok(Zoned::Unreadable(message)),
    };
    if change.paused == Some(false) && !grants::can_use(db, principal, &current.provider_profile, true)? {
        return Err(Error::Failure("study_schedule_grant_required"));
    }
    if current.etag != change.etag {
        return Err(Error::Failure("schedule_changed"));
    }
    let paused = change.paused.unwrap_or(current.paused);
    if !paused && current.visibility == "shared" && !grants::is_curator(db, principal)? {
        return Err(Error::Failure("curator_grant_required"));
    }
    let time = change.local_time.clone().unwrap_or_else(|| current.local_time.clone());
    let day = change.day_of_week.or(current.day_of_week);
    let zone = change.zone_id.clone().unwrap_or_else(|| current.zone_id.clone());
    let next = if current.rule == "once" || paused {
        current.next_run_utc
    } else {
        Some(next_run(&current.rule, &time, day, &zone, now)?)
    };
    if next.is_some()
        && let Err(refusal) = java::zone_of(&zone)
    {
        return Ok(Zoned::Unreadable(refusal.message().to_owned()));
    }
    let etag = wordperch_store::uuid()?;
    let changed = db.execute(
        "UPDATE metadata_schedule SET etag=?, paused=?, local_time=?, day_of_week=?, zone_id=?, next_run_utc=?,
            updated_at=?
        WHERE id=? AND principal_id=? AND etag=?",
        params![
            etag,
            i32::from(paused),
            time,
            day,
            zone,
            next,
            now,
            id,
            principal,
            current.etag
        ],
    )?;
    if changed != 1 {
        return Err(Error::Failure("schedule_changed"));
    }
    if paused && !current.paused {
        db.execute(
            "UPDATE metadata_job SET state='cancelled', fence=NULL, lease_until=NULL, updated_at=?
            WHERE principal_id=? AND state IN ('queued','running')
              AND batch_id IN (SELECT id FROM metadata_batch WHERE schedule_id=?)",
            params![now, principal, id],
        )?;
    }
    schedule(db, principal, id)
}

pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<Zoned<Deleted>> {
    if let Zoned::Unreadable(message) = schedule(db, principal, id)? {
        return Ok(Zoned::Unreadable(message));
    }
    let active_jobs = db
        .prepare(
            "SELECT j.id, j.batch_id, j.series_id, j.edition_id, j.pinned_source_sha256, j.recipe, j.language,
                j.visibility, j.provider_profile, j.state, j.attempt, j.completed_stages, j.total_stages,
                j.reason, j.created_at, j.updated_at
            FROM metadata_job j JOIN metadata_batch b ON b.id=j.batch_id
            WHERE b.schedule_id=? AND j.principal_id=? AND j.state IN ('queued','running')
            ORDER BY j.created_at, j.id",
        )?
        .query_map([id, principal], job_row)?
        .collect::<rusqlite::Result<_>>()?;
    db.execute(
        "DELETE FROM metadata_schedule WHERE id=? AND principal_id=?",
        [id, principal],
    )?;
    Ok(Zoned::Done(Deleted {
        id: id.to_owned(),
        deleted: true,
        active_jobs,
    }))
}

pub fn no_provider(provider_id: Option<&str>) -> Error {
    Error::Failure(if provider_id.is_some() {
        "provider_not_found"
    } else {
        "local_provider_unavailable"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_runs_and_their_local_text_read_as_java_writes_them() {
        let after = 1_797_501_600;
        assert_eq!(
            next_run("daily", "09:30", None, "+01:00", after).unwrap(),
            1_797_582_600
        );
        assert_eq!(
            next_run("daily", "11:30", None, "+01:00", after).unwrap(),
            1_797_503_400
        );
        assert_eq!(next_run("weekly", "09:30", Some(1), "Z", after).unwrap(), 1_797_845_400);
        assert!(next_run("weekly", "09:30", None, "Z", after).is_err());
        assert!(next_run("daily", "24:00", None, "Z", after).is_err());
        let text = |zone: &str, at: i64| java::zone_of(zone).unwrap().date_time(at);
        assert_eq!(text("+01:00", 1_797_503_400), "2026-12-17T11:30+01:00");
        assert_eq!(text("UTC", 1_797_503_400), "2026-12-17T10:30Z[UTC]");
        assert_eq!(text("Z", 1_797_503_401), "2026-12-17T10:30:01Z");
    }

    #[test]
    fn new_batches_and_schedules_are_read_and_wait_for_a_provider() {
        let batch: NewBatch =
            serde_json::from_str(r#"{"operationId":"x","items":[{"seriesId":"1","editionId":null}]}"#).unwrap();
        assert_eq!(
            (
                batch.recipe.as_str(),
                batch.language.as_str(),
                batch.visibility.as_str()
            ),
            ("chapter_summary", "en", "private")
        );
        assert!(batch.provider_id.is_none() && !batch.consent && !batch.remote_consent);
        let schedule: NewSchedule = serde_json::from_str(
            r#"{"items":[],"rule":"once","localTime":"09:30","runAtUtc":1,"zoneId":"Europe/Paris","providerId":"p"}"#,
        )
        .unwrap();
        assert_eq!(schedule.provider_id.as_deref(), Some("p"));
        for refused in [
            r#"{"operationId":"x","items":[],"extra":1}"#,
            r#"{"operationId":"x","items":[{"seriesId":"1","other":1}]}"#,
            r#"{"operationId":"x","items":[],"recipe":null}"#,
            r#"{"items":[]}"#,
        ] {
            assert!(serde_json::from_str::<NewBatch>(refused).is_err(), "{refused}");
        }
        assert!(serde_json::from_str::<NewSchedule>(r#"{"items":[],"rule":"daily","localTime":"09:30"}"#).is_err());
        let code = |e: Error| match e {
            Error::Failure(code) => code,
            Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => "",
        };
        assert_eq!(code(no_provider(None)), "local_provider_unavailable");
        assert_eq!(code(no_provider(Some("ollama"))), "provider_not_found");
    }
}
