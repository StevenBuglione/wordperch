//! The durable job queue and background schedules (Kotlin `jobs/Jobs.kt`), on the shared `server_job` table.
//!
//! - The queue's statements: a runner claims a queued job ([`claim`]), reports its progress ([`report`]), finishes
//!   it ([`finish`]) or puts back one it stopped ([`release`]); at start it puts back what a dead process left running
//!   ([`recover`]). Each is Kotlin's own, narrowed to the jobs the caller runs ([`Share`]: one kind, with subjects that
//!   start with a prefix), so both processes can run kinds of one queue (S14).
//! - Queuing: [`submit`], [`submit_unless_finished`], [`wants`], [`open_state`].
//! - What the owner and readers see and do: [`view`] (the lists, actions, advice and estimates) and [`control`]
//!   (pause, resume, cancel, reorder, and [`control::prune`]), against the table of [`kinds`] Kotlin registers.
//! - The [`backup`] job.
//!
//! A run started by either process is stopped by the other only through the row: a pause or cancel clears its token,
//! and the run sees that at its next report.

pub mod backup;
pub mod control;
pub mod kinds;
pub mod view;

pub use control::{Action, Controlled, control, prune};
pub use kinds::{Kind, Registered};
pub use view::{ServerJob, ServerJobs, for_reader, list};

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

use rusqlite::{Connection, OptionalExtension as _, params};

/// A run that dies this many times fails instead of going back in the queue (`Jobs.MAX_ATTEMPTS`).
pub const MAX_ATTEMPTS: i64 = 5;

/// One run of a job, under the token that proves it is still this run (`JobRun`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub subject: String,
    pub principal: Option<String>,
    pub checkpoint: Option<String>,
    pub done: i64,
    pub token: String,
}

/// The jobs a runner takes: one kind, and subjects that start with `prefix`.
#[derive(Debug, Clone, Copy)]
pub struct Share<'a> {
    pub kind: &'a str,
    pub prefix: &'a str,
}

impl Share<'_> {
    const WHERE: &'static str = "kind=?1 AND substr(subject, 1, length(?2))=?2";
}

/// Whether a job of `share` waits to run, read without a write.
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

/// Takes the first waiting job of `share` under `token`, as `Jobs.claim` does.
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

/// Records progress; false once the run was paused, cancelled or replaced (`Jobs.report`).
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

/// Ends the run as `done` or `failed` with `failure` (`Jobs.finish`).
pub fn finish(db: &Connection, run: &Run, state: &str, failure: Option<&str>, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE server_job SET state=?, failure=?, finished_at=?, run_token=NULL,
             done=CASE WHEN ?='done' AND total IS NOT NULL THEN total ELSE done END
         WHERE id=? AND run_token=?",
        params![state, failure, now, state, run.id, run.token],
    )?;
    Ok(())
}

/// Puts back a run that stopped without the owner asking, not counted as an attempt (`Jobs.release`).
pub fn release(db: &Connection, run: &Run) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE server_job SET state='queued', run_token=NULL, attempts=max(attempts - 1, 0) WHERE id=? AND run_token=? AND state='running'",
        params![run.id, run.token],
    )?;
    Ok(())
}

/// What a runner that died mid-run left running of `share` goes back in the queue, unless it keeps dying there
/// (`Jobs.recover`, for these jobs only). Returns how many.
pub fn recover(db: &Connection, share: Share<'_>, now: i64) -> rusqlite::Result<usize> {
    db.execute(
        &format!(
            "UPDATE server_job SET run_token=NULL,
                 state=CASE WHEN attempts >= ?3 THEN 'failed' ELSE 'queued' END,
                 failure=CASE WHEN attempts >= ?3 THEN 'interrupted_repeatedly' END,
                 finished_at=CASE WHEN attempts >= ?3 THEN ?4 END
             WHERE state='running' AND {}",
            Share::WHERE
        ),
        params![share.kind, share.prefix, MAX_ATTEMPTS, now],
    )
}

/// The state of the open job on `subject`: queued, running or paused (`Jobs.openState`).
pub fn open_state(db: &Connection, kind: &str, subject: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT state FROM server_job WHERE kind=? AND subject=? AND state IN ('queued','running','paused')",
        params![kind, subject],
        |r| r.get(0),
    )
    .optional()
}

/// Queues a job on `subject` unless one there is already queued, running or paused (`Jobs.submit` with no
/// `unlessFinishedWithin`), in Kotlin's statements: the open job's ID, or `id` once queued last. `db` should be a
/// transaction, as Kotlin's is.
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

/// Whether a job of `kind` on `subject` finished, failed or was cancelled at `since` or later (`finishedSince`).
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

/// Whether [`submit_unless_finished`] would queue a job: none on `subject` is open, and none ended in the last
/// `within` seconds (`Jobs.wants`).
pub fn wants(db: &Connection, kind: &str, subject: &str, within: i64, now: i64) -> rusqlite::Result<bool> {
    Ok(open_state(db, kind, subject)?.is_none() && !finished_since(db, kind, subject, now - within)?)
}

/// [`submit`] with `unlessFinishedWithin`: nothing is queued, and `None` answered, when a job on `subject` ended in
/// the last `within` seconds and none is open.
#[allow(
    clippy::too_many_arguments,
    reason = "Kotlin's `submit` with its `unlessFinishedWithin`"
)]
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
