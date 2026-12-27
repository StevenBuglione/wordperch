use anyhow::{bail, ensure};
use serde_json::Value;

use super::{Context, Scenario, refused};
use crate::client::{As, Reply};
use crate::json::Lookup as _;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "a new reader's catalogue syncs",
        run: new_reader,
    }]
}

fn new_reader(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        bail!("the admission scenario admitted no second reader");
    };
    for path in ["/api/v2/series/2", "/api/v2/authors/13"] {
        refused(&cx.client.get(As::Cookie(&other), path)?, 503, "catalog_not_ready")?;
    }
    settled(cx, "other")?;
    let shelf = cx.client.get(As::Cookie(&other), "/api/v2/books")?.expect(200)?;
    ensure!(
        shelf
            .json()?
            .at("books")
            .as_array()
            .is_some_and(|books| !books.is_empty() && books.iter().all(|b| b.at("library") == "Archive")),
        "the new reader sees books outside their library: {}",
        shelf.json()?
    );
    at_rest(cx)?;
    let jobs = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs")?
        .expect(200)?;
    let open: Vec<&Value> = jobs.json()?.at("jobs").as_array().map_or_else(Vec::new, |jobs| {
        jobs.iter()
            .filter(|j| j.at("kind") == "catalog_sync" && j.at("state") != "done" && !super::seeded(j))
            .collect()
    });
    ensure!(open.is_empty(), "a catalogue sync didn't finish: {open:?}");
    let runs = jobs.json()?.at("jobs").as_array().map_or(0, |jobs| {
        jobs.iter()
            .filter(|j| j.at("kind") == "catalog_sync" && j.at("reader") == "other")
            .count()
    });
    ensure!(runs == 1, "the new reader's sync ran {runs} times");
    Ok(())
}

fn at_rest(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 60, |reply| {
            let listed = reply.json().ok().and_then(|jobs| jobs.at("jobs").as_array());
            listed.is_some_and(|jobs| {
                jobs.iter()
                    .filter(|job| !super::seeded(job))
                    .all(|job| !matches!(job.at("state").as_str(), Some("queued" | "running")))
            })
        })
}

pub(super) fn settled(cx: &Context<'_>, reader: &str) -> anyhow::Result<()> {
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 30, |reply| {
            ["catalog_sync", "cover_check"]
                .iter()
                .all(|kind| ended(reply, kind, reader))
        })
}

fn ended(jobs: &Reply, kind: &str, reader: &str) -> bool {
    let listed = jobs.json().ok().and_then(|jobs| jobs.at("jobs").as_array());
    listed.is_some_and(|jobs| {
        jobs.iter()
            .any(|j| j.at("kind") == kind && j.at("reader") == reader && j.at("state") == "done")
    })
}
