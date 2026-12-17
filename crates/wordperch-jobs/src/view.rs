//! The jobs as Admin → Jobs and a reader's devices see them (Kotlin `Jobs.list`, `Jobs.forReader`): the order,
//! the actions each offers, the advice for a failure and the estimate of the time left.

use rusqlite::{Connection, Row, params};
use serde::Serialize;

use crate::kinds::Registered;

/// A job as the owner sees it, or a reader without names or controls (`ServerJob`). Every field is written, nulls
/// and an empty list included, as Ktor's `json()` writes Kotlin's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerJob {
    pub id: String,
    pub kind: String,
    pub title: String,
    /// The reader it works for, by name; the owner's list only.
    pub reader: Option<String>,
    pub state: String,
    pub done: i64,
    pub total: Option<i64>,
    /// Seconds left at the current run's pace.
    pub eta_seconds: Option<i64>,
    pub failure: Option<String>,
    pub advice: Option<String>,
    /// What the owner may do now: pause, resume, cancel, up, down. Empty for a reader.
    pub actions: Vec<&'static str>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// The reply of every job route (`ServerJobs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerJobs {
    pub jobs: Vec<ServerJob>,
}

/// One `server_job` row as the lists read it.
#[derive(Debug)]
struct Line {
    id: String,
    kind: String,
    title: String,
    reader: Option<String>,
    state: String,
    done: i64,
    total: Option<i64>,
    failure: Option<String>,
    created_at: i64,
    started_at: Option<i64>,
    finished_at: Option<i64>,
    run_done: i64,
}

impl Line {
    fn read(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            kind: r.get(1)?,
            title: r.get(2)?,
            reader: r.get(3)?,
            state: r.get(4)?,
            done: r.get(5)?,
            total: r.get(6)?,
            failure: r.get(7)?,
            created_at: r.get(8)?,
            started_at: r.get(9)?,
            finished_at: r.get(10)?,
            run_done: r.get(11)?,
        })
    }
}

/// The jobs for the owner: open ones first in the queue's order, then failures, then those finished in the last
/// week, at most 200 (`Jobs.list`).
pub fn list(db: &Connection, registered: Registered, now: i64) -> rusqlite::Result<Vec<ServerJob>> {
    read(db, None, registered, now)
}

/// A reader's own open jobs and those that failed in the last day, with the server's own, without names or
/// controls (`Jobs.forReader`).
pub fn for_reader(
    db: &Connection,
    principal: &str,
    registered: Registered,
    now: i64,
) -> rusqlite::Result<Vec<ServerJob>> {
    read(db, Some(principal), registered, now)
}

fn read(
    db: &Connection,
    principal: Option<&str>,
    registered: Registered,
    now: i64,
) -> rusqlite::Result<Vec<ServerJob>> {
    let filter = if principal.is_some() {
        "(j.principal_id IS NULL OR j.principal_id = ?1) AND (j.state IN ('queued','running','paused') OR (j.state='failed' AND j.finished_at > ?2))"
    } else {
        "j.state IN ('queued','running','paused','failed') OR j.finished_at > ?1"
    };
    let sql = format!(
        "SELECT j.id, j.kind, j.title, r.name, j.state, j.done, j.total, j.failure, j.created_at, j.started_at, j.finished_at,
                j.run_done, j.position
         FROM server_job j LEFT JOIN library_reader r ON r.id = j.principal_id
         WHERE {filter}
         ORDER BY CASE j.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 WHEN 'paused' THEN 1 WHEN 'failed' THEN 2 ELSE 3 END,
                  CASE WHEN j.state IN ('queued','paused') THEN j.position END, j.finished_at DESC, j.created_at
         LIMIT 200"
    );
    let mut query = db.prepare(&sql)?;
    let lines: Vec<Line> = match principal {
        Some(p) => query
            .query_map(params![p, now - 86_400], Line::read)?
            .collect::<Result<_, _>>()?,
        None => query
            .query_map(params![now - 7 * 86_400], Line::read)?
            .collect::<Result<_, _>>()?,
    };
    let waiting: Vec<&str> = lines
        .iter()
        .filter(|l| l.state == "queued" || l.state == "paused")
        .map(|l| l.id.as_str())
        .collect();
    let jobs = lines
        .iter()
        .map(|line| {
            let actions = if principal.is_some() {
                Vec::new()
            } else {
                actions(line, &waiting, registered)
            };
            ServerJob {
                id: line.id.clone(),
                kind: line.kind.clone(),
                title: line.title.clone(),
                reader: if principal.is_some() { None } else { line.reader.clone() },
                state: line.state.clone(),
                done: line.done,
                total: line.total,
                eta_seconds: eta(line, now),
                failure: line.failure.clone(),
                advice: line
                    .failure
                    .as_deref()
                    .map(|reason| registered.advice(&line.kind, reason).to_owned()),
                actions,
                created_at: line.created_at,
                started_at: line.started_at,
                finished_at: line.finished_at,
            }
        })
        .collect();
    Ok(jobs)
}

/// What the owner may do with `line` now, in Kotlin's order.
fn actions(line: &Line, waiting: &[&str], registered: Registered) -> Vec<&'static str> {
    let mut actions = Vec::new();
    match line.state.as_str() {
        "queued" => actions.extend(["pause", "cancel"]),
        "running" => {
            if registered.pausable(&line.kind) {
                actions.push("pause");
            }
            actions.push("cancel");
        }
        "paused" | "failed" => actions.extend(["resume", "cancel"]),
        _ => {}
    }
    if let Some(at) = waiting.iter().position(|id| *id == line.id) {
        if at > 0 {
            actions.push("up");
        }
        if at + 1 < waiting.len() {
            actions.push("down");
        }
    }
    actions
}

/// Seconds left at the current run's pace: none until the run has moved and run for two seconds (`Jobs.eta`).
fn eta(line: &Line, now: i64) -> Option<i64> {
    if line.state != "running" {
        return None;
    }
    let total = line.total?;
    let started = line.started_at?;
    let moved = line.done - line.run_done;
    let elapsed = now - started;
    if moved <= 0 || elapsed < 2 || total <= line.done {
        return None;
    }
    Some((elapsed * (total - line.done) + moved - 1) / moved)
}
