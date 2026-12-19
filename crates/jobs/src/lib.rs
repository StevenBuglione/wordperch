pub mod backup;
pub mod control;
pub mod kinds;
pub mod view;

pub use control::{Action, Controlled, control, prune};
pub use kinds::{Kind, Registered};
pub use view::{ServerJob, ServerJobs, for_reader, list};

use workspace_hack as _;

use rusqlite::{Connection, OptionalExtension as _, params};

pub const MAX_ATTEMPTS: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub subject: String,
    pub principal: Option<String>,
    pub checkpoint: Option<String>,
    pub done: i64,
    pub token: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Share<'a> {
    pub kind: &'a str,
    pub prefix: &'a str,
}

impl Share<'_> {
    const WHERE: &'static str = "kind=?1 AND substr(subject, 1, length(?2))=?2";
}

pub fn waiting(db: &Connection, share: Share<'_>) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            &format!(
                "SELECT 1 FROM server_job WHERE state='queued' AND {} LIMIT 1",
                Share::WHERE
            ),
            params![share.kind, share.prefix],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn claim(db: &Connection, share: Share<'_>, token: &str, now: i64) -> rusqlite::Result<Option<Run>> {
    let row = db
        .query_row(
            &format!(
                "SELECT id, subject, principal_id, checkpoint, done FROM server_job WHERE state='queued' AND {}
                 ORDER BY position, created_at LIMIT 1",
                Share::WHERE
            ),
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
    id: &str,
    kind: &str,
    subject: &str,
    title: &str,
    principal: Option<&str>,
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

fn finished_since(db: &Connection, kind: &str, subject: &str, since: i64) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM server_job WHERE kind=? AND subject=? AND finished_at >= ? LIMIT 1",
            params![kind, subject, since],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn wants(db: &Connection, kind: &str, subject: &str, within: i64, now: i64) -> rusqlite::Result<bool> {
    Ok(open_state(db, kind, subject)?.is_none() && !finished_since(db, kind, subject, now - within)?)
}

#[expect(clippy::too_many_arguments, reason = "`submit`'s arguments and the window")]
pub fn submit_unless_finished(
    db: &Connection,
    id: &str,
    kind: &str,
    subject: &str,
    title: &str,
    principal: Option<&str>,
    within: i64,
    now: i64,
) -> rusqlite::Result<Option<String>> {
    if open_state(db, kind, subject)?.is_none() && finished_since(db, kind, subject, now - within)? {
        return Ok(None);
    }
    submit(db, id, kind, subject, title, principal, now).map(Some)
}
