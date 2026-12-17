//! The owner's controls and the queue's upkeep (Kotlin `Jobs.control`, `Jobs.move`, `Jobs.prune`).
//!
//! A control is a change to the row only. A run that is paused or cancelled, in either process, finds its token
//! gone at its next [`crate::report`] and stops there; the process that runs it needs no message.

use rusqlite::{Connection, OptionalExtension as _, params};

use crate::kinds::Registered;

/// What the owner can ask of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pause,
    Resume,
    Cancel,
    Up,
    Down,
}

impl Action {
    /// The action a route's `{action}` names, or `None` (`job_action_unknown`).
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "cancel" => Self::Cancel,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }
}

/// What a control did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controlled {
    /// Done; `stop` when it ended a running run, which stops at its next report.
    Done { stop: bool },
    /// Not possible in the job's state (`job_action_unavailable`), or no such job.
    Unavailable,
}

/// Pauses, resumes, cancels or moves job `id` as `Jobs.control` does. `db` should be a transaction, as Kotlin's is.
pub fn control(
    db: &Connection,
    id: &str,
    action: Action,
    registered: Registered,
    now: i64,
) -> rusqlite::Result<Controlled> {
    let row: Option<(String, String)> = db
        .query_row("SELECT kind, state FROM server_job WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let Some((kind, state)) = row else {
        return Ok(Controlled::Unavailable);
    };
    let set = |sql: &str| -> rusqlite::Result<bool> { Ok(db.execute(sql, [id])? == 1) };
    let stop = match (action, state.as_str()) {
        (Action::Pause, "queued") => {
            set("UPDATE server_job SET state='paused' WHERE id=? AND state='queued'")?;
            false
        }
        (Action::Pause, "running") if registered.pausable(&kind) => {
            set("UPDATE server_job SET state='paused', run_token=NULL WHERE id=? AND state='running'")?
        }
        (Action::Cancel, "queued" | "running" | "paused" | "failed") => {
            let changed = db.execute(
                "UPDATE server_job SET state='cancelled', run_token=NULL, finished_at=? WHERE id=?",
                params![now, id],
            )? == 1;
            changed && state == "running"
        }
        (Action::Resume, "paused" | "failed") => {
            let resumed = set("UPDATE server_job SET state='queued', failure=NULL, finished_at=NULL,
                     attempts=CASE WHEN state='failed' THEN 0 ELSE attempts END WHERE id=?");
            // A newer job on the same work is already waiting (the one open job per subject).
            if resumed.is_err() {
                return Ok(Controlled::Unavailable);
            }
            false
        }
        (Action::Up | Action::Down, "queued" | "paused") => {
            if !move_job(db, id, action == Action::Up)? {
                return Ok(Controlled::Unavailable);
            }
            false
        }
        _ => return Ok(Controlled::Unavailable),
    };
    Ok(Controlled::Done { stop })
}

/// Swaps job `id` with its neighbour among the waiting jobs; false when it is already first or last (`Jobs.move`).
fn move_job(db: &Connection, id: &str, up: bool) -> rusqlite::Result<bool> {
    let waiting: Vec<(String, i64)> = db
        .prepare(
            "SELECT id, position FROM server_job WHERE state IN ('queued','paused') ORDER BY position, created_at",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let Some(at) = waiting.iter().position(|(w, _)| w == id) else {
        return Ok(false);
    };
    let other = if up { at.checked_sub(1) } else { Some(at + 1) };
    let Some(other) = other.and_then(|o| waiting.get(o)) else {
        return Ok(false);
    };
    let mine = &waiting[at];
    // Equal positions can't be swapped apart; give the pair the two smallest distinct values in their order.
    let (first, second) = if mine.1 != other.1 {
        (mine.1, other.1)
    } else if up {
        (other.1, other.1 + 1)
    } else {
        (mine.1 + 1, mine.1)
    };
    let mut update = db.prepare("UPDATE server_job SET position=? WHERE id=?")?;
    update.execute(params![second, mine.0])?;
    update.execute(params![first, other.0])?;
    Ok(true)
}

/// Finished jobs are kept a week, failures a month (`Jobs.prune`). Either process may run it. Returns how many
/// went.
pub fn prune(db: &Connection, now: i64) -> rusqlite::Result<usize> {
    db.execute(
        "DELETE FROM server_job WHERE (state IN ('done','cancelled') AND finished_at < ?) OR (state='failed' AND finished_at < ?)",
        params![now - 7 * 86_400, now - 30 * 86_400],
    )
}
