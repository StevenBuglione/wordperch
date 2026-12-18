//! Admin → Jobs and a reader's own jobs (#267): who may see and change them, the owner's controls on the jobs
//! `serve.py` seeded (`Seeded: …`, of a kind no server runs, so nothing moves them but the owner), and a backup the
//! owner starts, run by whichever process runs backups (the front door, once Kotlin's `backup-runs` is off).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario, coded, refused, seeded};
use crate::client::{As, Reply};

/// The scenarios whose replies show a backup that may still wait or already run (`compare::open_backup`).
pub const BACKUP: &str = "a backup";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "jobs are the owner's to change",
            run: permissions,
        },
        Scenario {
            name: "the owner holds back, reorders and cancels jobs",
            run: controls,
        },
        Scenario {
            name: "a reader and their TV see their own jobs",
            run: readers,
        },
        Scenario {
            name: "a backup from Admin → Jobs",
            run: backup,
        },
    ]
}

fn owner(cx: &Context<'_>) -> String {
    cx.owner_cookie()
}

/// The owner's job, by ID.
fn job<'r>(reply: &'r Reply, id: &str) -> anyhow::Result<&'r Value> {
    reply.json()?["jobs"]
        .as_array()
        .and_then(|jobs| jobs.iter().find(|j| j["id"] == id))
        .with_context(|| format!("no job {id} in {}", reply.json().unwrap_or(&Value::Null)))
}

/// The seeded jobs, in the order the list shows them.
fn seeded_order(reply: &Reply) -> anyhow::Result<Vec<String>> {
    Ok(reply.json()?["jobs"]
        .as_array()
        .context("no jobs")?
        .iter()
        .filter(|j| seeded(j))
        .filter_map(|j| j["id"].as_str().map(str::to_owned))
        .collect())
}

fn act(cx: &Context<'_>, id: &str, action: &str) -> anyhow::Result<Reply> {
    cx.client.post(
        As::Cookie(&owner(cx)),
        &format!("/api/v2/admin/jobs/{id}/{action}"),
        &json!({}),
    )
}

/// Nobody, a reader, and the owner from another site are refused before anything changes; so are an action that
/// doesn't exist and one the job's state doesn't allow.
fn permissions(cx: &Context<'_>) -> anyhow::Result<()> {
    let empty = json!({});
    for who in [As::Nobody, cx.reader()] {
        let listed = cx.client.get(who, "/api/v2/admin/jobs")?;
        ensure!(
            matches!(listed.status, 401 | 403),
            "the owner's jobs were shown: {}",
            listed.status
        );
        coded(&listed, listed.status)?;
        for path in ["/api/v2/admin/jobs/backup", "/api/v2/admin/jobs/seeded-first/pause"] {
            let reply = cx.client.post(who, path, &empty)?;
            coded(&reply, listed.status)?;
        }
    }
    let owner = owner(cx);
    for path in ["/api/v2/admin/jobs/backup", "/api/v2/admin/jobs/seeded-first/cancel"] {
        let reply = cx.client.send(
            Method::POST,
            As::Cookie(&owner),
            path,
            Some(&empty),
            &[("Origin", "https://elsewhere.example")],
        )?;
        coded(&reply, 403)?;
    }
    refused(&act(cx, "seeded-first", "explode")?, 404, "job_action_unknown")?;
    refused(&act(cx, "missing", "explode")?, 404, "job_action_unknown")?;
    refused(&act(cx, "missing", "pause")?, 409, "job_action_unavailable")?;
    refused(&act(cx, "seeded-other", "pause")?, 409, "job_action_unavailable")?;
    refused(&act(cx, "seeded-first", "up")?, 409, "job_action_unavailable")?;
    refused(&act(cx, "seeded-third", "down")?, 409, "job_action_unavailable")?;
    signed_out(cx, &Method::GET, "/api/v2/jobs", None)?;
    signed_out(cx, &Method::GET, "/api/v2/display/jobs", None)
}

/// Failures say what to do; waiting jobs move, pause and resume; a failure resumes as new.
fn controls(cx: &Context<'_>) -> anyhow::Result<()> {
    let listed = cx
        .client
        .get(As::Cookie(&owner(cx)), "/api/v2/admin/jobs")?
        .expect(200)?;
    let advice = |id: &str| -> anyhow::Result<String> {
        Ok(job(&listed, id)?["advice"].as_str().unwrap_or_default().to_owned())
    };
    ensure!(
        advice("seeded-backup")?.starts_with("The server couldn't write")
            && advice("seeded-other")?.contains("5 times"),
        "failures don't say what to do: {}",
        listed.json()?
    );
    ensure!(
        job(&listed, "seeded-first")?["actions"] == json!(["pause", "cancel", "down"]),
        "the first waiting job offers {}",
        job(&listed, "seeded-first")?["actions"]
    );
    act(cx, "seeded-third", "up")?.expect(200)?;
    let moved = act(cx, "seeded-first", "down")?.expect(200)?;
    let order = seeded_order(&moved)?;
    let waiting: Vec<&str> = order
        .iter()
        .map(String::as_str)
        .filter(|id| ["seeded-first", "seeded-second", "seeded-third"].contains(id))
        .collect();
    ensure!(
        waiting == ["seeded-third", "seeded-first", "seeded-second"],
        "the jobs didn't move: {order:?}"
    );
    act(cx, "seeded-first", "pause")?.expect(200)?;
    refused(&act(cx, "seeded-first", "pause")?, 409, "job_action_unavailable")?;
    act(cx, "seeded-second", "resume")?.expect(200)?;
    let resumed = act(cx, "seeded-other", "resume")?.expect(200)?;
    let other = job(&resumed, "seeded-other")?;
    ensure!(
        other["state"] == "queued" && other["failure"].is_null() && other["finishedAt"].is_null(),
        "the failure didn't resume: {other}"
    );
    Ok(())
}

/// A reader sees their own jobs and the server's, without names or controls, and so does their paired TV.
fn readers(cx: &Context<'_>) -> anyhow::Result<()> {
    let mine = cx.client.get(cx.reader(), "/api/v2/jobs")?.expect(200)?;
    let jobs = mine.json()?["jobs"].as_array().context("no jobs")?;
    ensure!(
        jobs.iter().any(|j| j["id"] == "seeded-second")
            && jobs.iter().all(|j| j["reader"].is_null() && j["actions"] == json!([])),
        "a reader's jobs: {}",
        mine.json()?
    );
    pair_tv(cx, cx.reader(), "jobs-tv", "jobs-tv-id")?;
    let tv = cx.state.get("jobs-tv").context("no TV paired")?;
    let shown = cx.client.get(As::Cookie(&tv), "/api/v2/display/jobs")?.expect(200)?;
    ensure!(
        shown.json()? == mine.json()?,
        "the TV sees other jobs: {}",
        shown.json()?
    );
    let id = cx.state.get("jobs-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv), "/api/v2/display/jobs")?,
        401,
        "sign_in_required",
    )?;
    // The owner cancels what waits, paused or failed, so a backup is the only job that can wait. Jobs that end in
    // one second list by when they were made: newest first, so they list alike however the seconds fall.
    next_second();
    for id in [
        "seeded-third",
        "seeded-second",
        "seeded-first",
        "seeded-other",
        "seeded-pages",
        "seeded-sync",
    ] {
        act(cx, id, "cancel")?.expect(200)?;
    }
    refused(&act(cx, "seeded-first", "resume")?, 409, "job_action_unavailable")?;
    refused(&act(cx, "seeded-first", "cancel")?, 409, "job_action_unavailable")
}

/// Sleeps into the next second, so what ends next ends after everything before, on both servers.
pub(super) fn next_second() {
    let into = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    std::thread::sleep(Duration::from_millis(1_050).saturating_sub(Duration::from_nanos(into.into())));
}

/// The owner starts a backup and resumes the one that failed; each runs to the end, one at a time. While it waits
/// or runs depends on when the runner wakes, which the comparison masks (`compare::open_backup`).
fn backup(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    next_second();
    let started = cx
        .client
        .post(As::Cookie(&owner), "/api/v2/admin/jobs/backup", &json!({}))?
        .expect(200)?;
    let new = started.json()?["jobs"]
        .as_array()
        .and_then(|jobs| jobs.iter().find(|j| j["kind"] == "backup" && !seeded(j)))
        .and_then(|j| j["id"].as_str())
        .context("no backup was queued")?
        .to_owned();
    finished(cx, &new)?;
    act(cx, "seeded-backup", "resume")?.expect(200)?;
    finished(cx, "seeded-backup")?;
    let listed = cx.client.get(As::Cookie(&owner), "/api/v2/admin/jobs")?.expect(200)?;
    for id in [new.as_str(), "seeded-backup"] {
        let done = job(&listed, id)?;
        ensure!(
            done["done"] == done["total"] && done["failure"].is_null() && done["actions"] == json!([]),
            "the backup didn't finish cleanly: {done}"
        );
    }
    Ok(())
}

/// Waits for backup `id` to end, and fails unless it is done.
fn finished(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    let owner = owner(cx);
    cx.client
        .wait_for(As::Cookie(&owner), "/api/v2/admin/jobs", 60, |reply| {
            job(reply, id).is_ok_and(|j| !matches!(j["state"].as_str(), Some("queued" | "running")))
        })?;
    let listed = cx.client.unrecorded()?.get(As::Cookie(&owner), "/api/v2/admin/jobs")?;
    let job = job(&listed, id)?;
    ensure!(job["state"] == "done", "the backup ended {job}");
    Ok(())
}
