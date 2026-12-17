//! A reader's catalogue sync: queued by a request Kotlin answers, run by whichever process runs the active library's
//! syncs (the front door, once Kotlin's `catalog-sync-runs` is off), and read back through Kotlin.

use anyhow::{bail, ensure};
use serde_json::Value;

use super::{Context, Scenario};
use crate::client::As;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "a new reader's catalogue syncs",
        run: new_reader,
    }]
}

/// The reader admitted earlier opens their books: a request queues their sync (Kotlin's), which runs, and the owner
/// sees it done in Admin → Jobs. Their library (the stand-in's Archive) is empty, so their shelf is too.
fn new_reader(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        bail!("the admission scenario admitted no second reader");
    };
    // The request that queues the sync, then the run, which each server starts on its own schedule.
    cx.client.get(As::Cookie(&other), "/api/v2/books")?.expect(200)?;
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 30, |reply| {
            reply.json().is_ok_and(|jobs| {
                jobs["jobs"].as_array().is_some_and(|jobs| {
                    jobs.iter()
                        .any(|j| j["kind"] == "catalog_sync" && j["reader"] == "other" && j["state"] == "done")
                })
            })
        })?;
    // Read once more now that nothing runs, so both servers' last replies are alike.
    let shelf = cx.client.get(As::Cookie(&other), "/api/v2/books")?.expect(200)?;
    ensure!(
        shelf.json()?["books"].as_array().is_some_and(Vec::is_empty),
        "the new reader sees books outside their library: {}",
        shelf.json()?
    );
    let jobs = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs")?
        .expect(200)?;
    let open: Vec<&Value> = jobs.json()?["jobs"].as_array().map_or_else(Vec::new, |jobs| {
        jobs.iter()
            .filter(|j| j["kind"] == "catalog_sync" && j["state"] != "done")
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
