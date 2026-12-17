//! A reader's study questions made in the background (Kotlin `study/StudyJobs.kt`): reading one, the latest for a
//! section, cancelling one, and the sweep that ends abandoned runs. Queueing and running a job need the local model,
//! which stays in Kotlin.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};

/// `StudyPrompt`: a question about a passage the reader has read, grounded in a quote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyPrompt {
    pub question: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// `StudyJobStatus`, as Ktor's `json()` writes it: every field, `null` included.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub state: String,
    pub result: Option<StudyPrompt>,
    pub reason: Option<String>,
    pub run_at: Option<i64>,
}

/// A stored prompt, as Kotlin's `Json.decodeFromString<StudyPrompt>` reads the row it wrote.
pub(crate) fn prompt(text: &str) -> Result<StudyPrompt> {
    serde_json::from_str(text).map_err(|_| Error::Internal("a stored study prompt doesn't read"))
}

/// `studyJob`: one of the reader's jobs in this edition that hasn't expired.
pub fn job(db: &Connection, user: &str, edition: &str, id: &str, now: i64) -> Result<Status> {
    let row = db
        .query_row(
            "SELECT state,result,reason,scheduled_at FROM study_prompt_job WHERE id=? AND principal_id=? AND edition_id=? AND expires_at>?",
            params![id, user, edition, now],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()?;
    let (state, result, reason, run_at) = row.ok_or(Error::Failure("study_job_not_found"))?;
    Ok(Status {
        id: id.to_owned(),
        state,
        result: result.as_deref().map(prompt).transpose()?,
        reason,
        run_at,
    })
}

/// `latestStudyJob`: the reader's newest job for a section, if one hasn't expired.
pub fn latest(db: &Connection, user: &str, edition: &str, href: &str, now: i64) -> Result<Option<Status>> {
    let id: Option<String> = db
        .query_row(
            "SELECT id FROM study_prompt_job
            WHERE principal_id=? AND edition_id=? AND href=? AND expires_at>?
            ORDER BY created_at DESC,rowid DESC LIMIT 1",
            params![user, edition, href, now],
            |r| r.get(0),
        )
        .optional()?;
    id.map(|id| job(db, user, edition, &id, now)).transpose()
}

/// `cancelStudyJob`: a waiting or running job stops; any other answers as it is.
pub fn cancel(db: &Connection, user: &str, edition: &str, id: &str, now: i64) -> Result<Status> {
    let mut previous = job(db, user, edition, id, now)?;
    if previous.state != "queued" && previous.state != "running" {
        return Ok(previous);
    }
    db.execute(
        "UPDATE study_prompt_job SET state='cancelled',fence=NULL WHERE id=?",
        [id],
    )?;
    "cancelled".clone_into(&mut previous.state);
    Ok(previous)
}

/// `expireStudyJobs`: expired jobs go, and a run whose lease ran out fails with its outcome unknown.
pub fn expire(db: &Connection, now: i64) -> Result<()> {
    db.execute("DELETE FROM study_prompt_job WHERE expires_at<=?", [now])?;
    db.execute(
        "UPDATE study_prompt_job SET state='failed',reason='provider_outcome_unknown',fence=NULL
        WHERE state='running' AND lease_until<=?",
        [now],
    )?;
    Ok(())
}
