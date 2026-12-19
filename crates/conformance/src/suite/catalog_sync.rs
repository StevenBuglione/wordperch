use anyhow::{bail, ensure};
use serde_json::Value;

use super::{Context, Scenario, refused};
use crate::client::As;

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
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 30, |reply| {
            reply.json().is_ok_and(|jobs| {
                jobs["jobs"].as_array().is_some_and(|jobs| {
                    jobs.iter()
                        .any(|j| j["kind"] == "catalog_sync" && j["reader"] == "other" && j["state"] == "done")
                })
            })
        })?;
    let shelf = cx.client.get(As::Cookie(&other), "/api/v2/books")?.expect(200)?;
    ensure!(
        shelf.json()?["books"]
            .as_array()
            .is_some_and(|books| !books.is_empty() && books.iter().all(|b| b["library"] == "Archive")),
        "the new reader sees books outside their library: {}",
        shelf.json()?
    );
    let jobs = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs")?
        .expect(200)?;
    let open: Vec<&Value> = jobs.json()?["jobs"].as_array().map_or_else(Vec::new, |jobs| {
        jobs.iter()
            .filter(|j| j["kind"] == "catalog_sync" && j["state"] != "done" && !super::seeded(j))
            .collect()
    });
    ensure!(open.is_empty(), "a catalogue sync didn't finish: {open:?}");
    let runs = jobs.json()?["jobs"].as_array().map_or(0, |jobs| {
        jobs.iter()
            .filter(|j| j["kind"] == "catalog_sync" && j["reader"] == "other")
            .count()
    });
    ensure!(runs == 1, "the new reader's sync ran {runs} times");
    Ok(())
}
