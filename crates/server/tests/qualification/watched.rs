use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::json;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::sandbox::Role;
use wordperch_providers::hosting::Hosting;
use wordperch_providers::opencode::{self, OpenCodeContainers, OpenCodeOutcome, Pin};
use wordperch_providers_api::AccountProvider;
use wordperch_providers_api::task::TaskRequest;

use super::programs::{self, READER};
use super::run::{Bench, Checked, explained, others, text};
use crate::contract::common::PASSAGE;

const SOON: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_secs(60);

pub(crate) async fn stops_half_way(bench: &Bench, provider: &dyn AccountProvider, runs: &AgentRuns) -> Checked {
    bench.vendor.open("endless").await?;
    let checked = stopped(bench, provider, runs).await;
    bench.vendor.close().await;
    checked
}

async fn stopped(bench: &Bench, provider: &dyn AccountProvider, runs: &AgentRuns) -> Checked {
    tokio::select! {
        answer = explained(provider) => {
            let why = answer.map_or_else(|problem| problem, |_| "it answered".to_owned());
            return Err(format!("The run ended before it could be stopped: {why}"));
        }
        begun = bench.vendor.says("begun", LONGEST) => if !begun {
            return Err("The model stand-in was never asked, so this check shows nothing".to_owned());
        }
    }
    let stopped = Instant::now();
    if !bench.vendor.says("hung-up", SOON).await {
        return Err("The request to the vendor stayed open after the task was stopped".to_owned());
    }
    let hung_up = stopped.elapsed().as_millis();
    let provider = wordperch_agents::recipes::programs::provider_of(&bench.known.id);
    while bench.runtime.count(provider, Role::Agent).await.map_err(|e| text(&e))? > 0 {
        if stopped.elapsed() > SOON {
            return Err("A container stayed after the task was stopped".to_owned());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let removed = stopped.elapsed().as_millis();
    while !runs.last(&bench.known.id).iter().any(|run| run.outcome == "stopped") {
        if stopped.elapsed() > SOON {
            let kept: Vec<_> = runs.last(&bench.known.id).into_iter().map(|run| run.outcome).collect();
            return Err(format!("The run isn't recorded as stopped, but as {kept:?}"));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(format!(
        "The request to the vendor was closed after {hung_up} ms, the containers were gone after {removed} ms, and the \
         run is recorded as stopped"
    ))
}

pub(crate) async fn stays_quiet(bench: &Bench, hosting: &Hosting, mut asked: BTreeSet<String>) -> Checked {
    if bench.known.id == opencode::PROGRAM {
        bench.vendor.open("late").await?;
        let outcome = overheard(bench, hosting).await;
        let passed_on = bench.vendor.close().await;
        let heard = outcome?.relay;
        let heard: Vec<_> = heard
            .iter()
            .filter_map(opencode::RelayLine::host)
            .map(|host| json!({"host": host}))
            .collect();
        asked.extend(others(bench, &passed_on));
        asked.extend(others(bench, &heard));
        if asked.is_empty() {
            return Ok("In a minute's wait and an answer it asked only for hosts in the recipe".to_owned());
        }
        let asked: Vec<_> = asked.into_iter().collect();
        return Err(format!(
            "It also asked for {}, which the recipe doesn't allow",
            asked.join(", ")
        ));
    }
    let hosts: Vec<_> = asked.into_iter().collect();
    Ok(match hosts.as_slice() {
        [] => "It asked only for hosts in the recipe".to_owned(),
        hosts => format!(
            "It also asked for {}, which the sandbox doesn't allow",
            hosts.join(", ")
        ),
    })
}

async fn overheard(bench: &Bench, hosting: &Hosting) -> Result<OpenCodeOutcome, String> {
    let said = |e: wordperch_agents::Error| text(&e);
    let (route, _router) = programs::route().await?;
    let mut request = TaskRequest::new(READER, "explain", vec![PASSAGE.to_owned()]);
    let desk = hosting.desk.connect(opencode::PROVIDER, &mut request).await;
    let desk = desk.map_err(said)?;
    let prepared = route.prepare(&request).await.map_err(|e| e.to_string())?;
    let facts = hosting.verified(opencode::PROGRAM).await.map_err(said)?;
    let relay = opencode::bundled_relay(Some(bench.runtime.clone()), bench.state.join("ca.pem"));
    let relay = relay().await.map_err(said)?;
    let proxy = hosting.proxy(opencode::PROVIDER).await.map_err(said)?;
    let harness = hosting.harness(opencode::PROGRAM).await.map_err(said)?;
    let runtime = hosting.runtime().map_err(said)?.clone();
    let containers = OpenCodeContainers::new(runtime, &facts.image, &relay, &proxy, harness).map_err(|e| e.detail)?;
    let body = prepared.pinned();
    let pin = Pin {
        model: &prepared.model,
        body: &body,
        limits: prepared.limits,
    };
    let ran = containers
        .of_version(facts.version)
        .run(&prepared.key, &pin, (&prepared.prompt(), &desk, &request), 180)
        .await;
    ran.map_err(|e| e.detail)
}
