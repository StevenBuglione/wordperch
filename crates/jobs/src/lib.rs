pub mod alerts;
pub mod backup;
pub mod control;
mod service;
pub mod view;

pub use control::{control, prune};
pub use service::Jobs;
pub use view::{for_reader, list};
pub use wordperch_jobs_api::kinds::{self, Kind, Registered};
pub use wordperch_jobs_api::{Action, Controlled};
pub use wordperch_jobs_api::{MAX_ATTEMPTS, Run, Share, Submission};
pub use wordperch_jobs_api::{ServerJob, ServerJobs};

use workspace_hack as _;

use rusqlite::{Connection, OptionalExtension as _, params};

const CLOCK_SLACK: i64 = 3_600;
const SHARE_WHERE: &str = "kind=?1 AND substr(subject, 1, length(?2))=?2";

pub fn waiting(db: &Connection, share: Share<'_>) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            &format!("SELECT 1 FROM server_job WHERE state='queued' AND {SHARE_WHERE} LIMIT 1"),
            params![share.kind, share.prefix],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn under_way(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM server_job WHERE state IN ('queued','running'))",
        [],
        |row| row.get(0),
    )
}

pub fn queued(db: &Connection) -> rusqlite::Result<u32> {
    db.query_row("SELECT count(*) FROM server_job WHERE state='queued'", [], |row| {
        row.get(0)
    })
}

pub fn claim(db: &Connection, share: Share<'_>, token: &str, now: i64) -> rusqlite::Result<Option<Run>> {
    let row = db
        .query_row(
            &format!(
                "SELECT id, subject, principal_id, checkpoint, done FROM server_job WHERE state='queued' AND {SHARE_WHERE}
                 ORDER BY position, created_at LIMIT 1"),
            params![share.kind, share.prefix],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((id, subject, principal, checkpoint, done)) = row else {
        return Ok(None);
    };
    db.execute(
        "UPDATE server_job SET state='running', run_token=?, started_at=?, run_done=done, attempts=attempts+1, failure=NULL
         WHERE id=? AND state='queued'",
        params![token, now, id],
    )?;
    Ok(Some(Run {
        id,
        subject,
        principal,
        checkpoint,
        done,
        token: token.to_owned(),
    }))
}

pub fn report(
    db: &Connection,
    run: &Run,
    done: i64,
    total: Option<i64>,
    checkpoint: Option<&str>,
) -> rusqlite::Result<bool> {
    Ok(db.execute(
        "UPDATE server_job SET done=?, total=coalesce(?, total), checkpoint=coalesce(?, checkpoint)
         WHERE id=? AND run_token=? AND state='running'",
        params![done.max(0), total, checkpoint, run.id, run.token],
    )? == 1)
}

pub fn finish(db: &Connection, run: &Run, state: &str, failure: Option<&str>, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE server_job SET state=?, failure=?, finished_at=?, run_token=NULL,
             done=CASE WHEN ?='done' AND total IS NOT NULL THEN total ELSE done END
         WHERE id=? AND run_token=?",
        params![state, failure, now, state, run.id, run.token],
    )?;
    Ok(())
}

pub fn release(db: &Connection, run: &Run) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE server_job SET state='queued', run_token=NULL, attempts=max(attempts - 1, 0) WHERE id=? AND run_token=? AND state='running'",
        params![run.id, run.token],
    )?;
    Ok(())
}

pub fn recover(db: &Connection, now: i64) -> rusqlite::Result<usize> {
    db.execute(
        "UPDATE server_job SET run_token=NULL,
             state=CASE WHEN attempts >= ?1 THEN 'failed' ELSE 'queued' END,
             failure=CASE WHEN attempts >= ?1 THEN 'interrupted_repeatedly' END,
             finished_at=CASE WHEN attempts >= ?1 THEN ?2 END
         WHERE state='running'",
        params![MAX_ATTEMPTS, now],
    )
}

pub fn open_state(db: &Connection, kind: &str, subject: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT state FROM server_job WHERE kind=? AND subject=? AND state IN ('queued','running','paused')",
        params![kind, subject],
        |r| r.get(0),
    )
    .optional()
}

pub fn submit(
    db: &Connection,
    Submission {
        id,
        kind,
        subject,
        title,
        principal,
    }: Submission<'_>,
    now: i64,
) -> rusqlite::Result<String> {
    let open: Option<(String, String)> = db
        .query_row(
            "SELECT id, state FROM server_job WHERE kind=? AND subject=? AND state IN ('queued','running','paused')",
            params![kind, subject],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((open, _)) = open {
        return Ok(open);
    }
    db.execute(
        "INSERT INTO server_job(id, kind, subject, principal_id, title, state, position, created_at)
                VALUES(?,?,?,?,?,'queued',(SELECT coalesce(max(position), 0) + 1 FROM server_job),?)",
        params![id, kind, subject, principal, title, now],
    )?;
    Ok(id.to_owned())
}

fn finished_within(db: &Connection, kind: &str, subject: &str, within: i64, now: i64) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM server_job WHERE kind=? AND subject=? AND finished_at BETWEEN ? AND ? LIMIT 1",
            params![kind, subject, now - within, now + CLOCK_SLACK],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn wants(db: &Connection, kind: &str, subject: &str, within: i64, now: i64) -> rusqlite::Result<bool> {
    Ok(open_state(db, kind, subject)?.is_none() && !finished_within(db, kind, subject, within, now)?)
}

pub fn submit_unless_finished(
    db: &Connection,
    job: Submission<'_>,
    within: i64,
    now: i64,
) -> rusqlite::Result<Option<String>> {
    if open_state(db, job.kind, job.subject)?.is_none() && finished_within(db, job.kind, job.subject, within, now)? {
        return Ok(None);
    }
    submit(db, job, now).map(Some)
}
