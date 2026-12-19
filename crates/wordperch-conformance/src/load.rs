//! A steady reader load and the numbers the server is measured against: latency per route, throughput, and the
//! memory of the server's whole process tree (the server with its helper processes counts as one server).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use serde::Serialize;

use crate::Descriptor;
use crate::client::{As, Client};
use crate::contract::Contract;

/// One request a reader's session makes, by what the reader does.
enum Step {
    Read(&'static str, String),
    Bookmark { made: String, href: String },
}

/// The routes a reader's session makes most: reading and browsing, plus the bookmark it adds and removes.
fn steps(book: &str, edition: &str, href: &str, block: &str) -> Vec<Step> {
    vec![
        Step::Read("me", "/api/v2/me".into()),
        Step::Read("home", "/api/v2/home".into()),
        Step::Read("library", "/api/v2/books".into()),
        Step::Read("book", format!("/api/v2/books/{book}")),
        Step::Read("search", "/api/v2/search?query=lantern".into()),
        Step::Read("bookmarks", format!("/api/v2/books/{book}/bookmarks")),
        Step::Read("highlights", "/api/v2/highlights".into()),
        Step::Read("release", "/api/v2/release".into()),
        Step::Read("manifest", format!("/api/v2/editions/{edition}/manifest")),
        Step::Read("block", format!("/api/v2/editions/{edition}/blocks/{block}")),
        Step::Read("progress", format!("/api/v2/editions/{edition}/progress")),
        Step::Bookmark {
            made: format!("/api/v2/books/{book}/bookmarks"),
            href: href.to_owned(),
        },
    ]
}

/// The edition the reader's book opens as, its first section and that section's first block, once the reader's
/// catalogue has synced so every request takes the path a settled library does.
fn opened(client: &Client, cookie: &str, book: &str) -> anyhow::Result<(String, String, String)> {
    client.wait_for(As::Cookie(cookie), "/api/v2/books", 90, |reply| {
        reply.status == 200 && reply.json().is_ok_and(|b| b["counts"].is_object())
    })?;
    client.wait_for(As::Cookie(cookie), "/api/v2/search?query=lantern", 90, |reply| {
        reply.status == 200
    })?;
    let copy = client
        .send(
            reqwest::Method::POST,
            As::Cookie(cookie),
            &format!("/api/v2/books/{book}/prepare"),
            None,
            &[],
        )?
        .expect(200)?;
    let edition = copy.json()?["editionId"]
        .as_str()
        .context("the prepared copy has no edition")?
        .to_owned();
    let manifest = client
        .get(As::Cookie(cookie), &format!("/api/v2/editions/{edition}/manifest"))?
        .expect(200)?;
    let first = &manifest.json()?["blocks"][0];
    let href = first["href"].as_str().context("the manifest has no block")?.to_owned();
    let block = first["id"].as_str().context("the first block has no id")?.to_owned();
    Ok((edition, href, block))
}

/// Runs one step, timing each request it makes under its own label. A bookmark goes at an offset of the caller's
/// own, since adding one where another already is returns that one, which another caller may be removing.
fn perform(client: &Client, cookie: &str, step: &Step, n: usize, timed: &mut Vec<(&'static str, Option<f64>)>) {
    let ok = |reply: anyhow::Result<crate::client::Reply>| reply.ok().filter(|r| r.status < 400);
    match step {
        Step::Read(label, target) => {
            let start = Instant::now();
            let done = ok(client.get(As::Cookie(cookie), target)).map(|_| elapsed(start));
            timed.push((label, done));
        }
        Step::Bookmark { made, href } => {
            let start = Instant::now();
            let mark = serde_json::json!({"href": href, "offset": 1 + n, "excerpt": "Load"});
            let added = ok(client.post(As::Cookie(cookie), made, &mark));
            timed.push(("bookmark-add", added.as_ref().map(|_| elapsed(start))));
            let id = added
                .as_ref()
                .and_then(|r| r.json().ok())
                .and_then(|j| j["id"].as_str().map(str::to_owned));
            if let Some(id) = id {
                let start = Instant::now();
                let removed = ok(client.delete(As::Cookie(cookie), &format!("/api/v2/bookmarks/{id}")));
                timed.push(("bookmark-remove", removed.map(|_| elapsed(start))));
            }
        }
    }
}

fn elapsed(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// Makes `requests` passes through the steps on one connection, for counting the server's work per request.
pub fn replay(
    descriptor: &Descriptor,
    name: Option<&str>,
    contract: &Arc<Contract>,
    passes: usize,
) -> anyhow::Result<usize> {
    let server = descriptor.server(name)?;
    let client = Client::lean_json(&server.origin, Arc::clone(contract))?;
    let cookie = descriptor.reader_cookie.as_str();
    let (edition, href, block) = opened(&client, cookie, &descriptor.book)?;
    let steps = steps(&descriptor.book, &edition, &href, &block);
    let mut timed = Vec::new();
    for _ in 0..passes {
        for step in &steps {
            perform(&client, cookie, step, 0, &mut timed);
        }
    }
    let failed: std::collections::BTreeSet<&str> =
        timed.iter().filter(|(_, ms)| ms.is_none()).map(|(l, _)| *l).collect();
    anyhow::ensure!(failed.is_empty(), "replayed requests failed: {failed:?}");
    Ok(timed.len())
}

/// What one load run measured.
#[derive(Debug, Serialize)]
pub struct Report {
    pub server: String,
    pub kind: String,
    pub startup_ms: Option<u64>,
    pub idle_rss_kib: Option<u64>,
    pub loaded_rss_kib: Option<u64>,
    pub seconds: u64,
    pub workers: usize,
    pub requests: usize,
    pub errors: usize,
    pub failed: BTreeMap<String, usize>,
    pub per_second: f64,
    pub routes: BTreeMap<String, Latency>,
}

/// Latency of one route, in milliseconds.
#[derive(Debug, Serialize)]
pub struct Latency {
    pub count: usize,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

/// Runs `workers` threads for `seconds`, each cycling through the reader routes.
pub fn run(
    descriptor: &Descriptor,
    name: Option<&str>,
    contract: &Arc<Contract>,
    seconds: u64,
    workers: usize,
) -> anyhow::Result<Report> {
    let server = descriptor.server(name)?;
    let idle_rss_kib = server.pid.and_then(tree_rss_kib);
    let warm = Client::new(&server.origin, Arc::clone(contract))?;
    let cookie = descriptor.reader_cookie.as_str();
    let (edition, href, block) = opened(&warm, cookie, &descriptor.book)?;
    let steps = steps(&descriptor.book, &edition, &href, &block);
    let samples: Arc<Mutex<BTreeMap<&'static str, Vec<f64>>>> = Arc::default();
    let errors: Arc<Mutex<BTreeMap<&'static str, usize>>> = Arc::default();
    let mut warmed = Vec::new();
    for step in &steps {
        perform(&warm, cookie, step, workers, &mut warmed);
    }
    let deadline = Instant::now() + Duration::from_secs(seconds);
    std::thread::scope(|scope| -> anyhow::Result<()> {
        let mut handles = Vec::new();
        for worker in 0..workers {
            let (steps, samples, errors) = (&steps, Arc::clone(&samples), Arc::clone(&errors));
            let client = Client::lean_json(&server.origin, Arc::clone(contract))?;
            handles.push(scope.spawn(move || {
                let mut i = worker;
                let mut timed = Vec::new();
                while Instant::now() < deadline {
                    perform(&client, cookie, &steps[i % steps.len()], worker, &mut timed);
                    i += 1;
                    for (label, ms) in timed.drain(..) {
                        match ms {
                            Some(ms) => samples
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .entry(label)
                                .or_default()
                                .push(ms),
                            None => {
                                *errors
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .entry(label)
                                    .or_default() += 1;
                            }
                        }
                    }
                }
            }));
        }
        for handle in handles {
            let _ = handle.join();
        }
        Ok(())
    })?;
    let loaded_rss_kib = server.pid.and_then(tree_rss_kib);
    let samples = Arc::try_unwrap(samples).map_or_else(
        |shared| shared.lock().map_or_else(|_| BTreeMap::new(), |m| m.clone()),
        |m| m.into_inner().unwrap_or_default(),
    );
    let failed: BTreeMap<String, usize> = errors
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|(label, n)| ((*label).to_owned(), *n))
        .collect();
    let errors = failed.values().sum::<usize>();
    let requests = samples.values().map(Vec::len).sum::<usize>() + errors;
    #[allow(clippy::cast_precision_loss, reason = "request counts are far below 2^52")]
    let per_second = requests as f64 / seconds as f64;
    let routes = samples
        .into_iter()
        .map(|(label, mut ms)| (label.to_owned(), latency(&mut ms)))
        .collect();
    Ok(Report {
        server: server.name.clone(),
        kind: server.kind.clone(),
        startup_ms: server.startup_ms,
        idle_rss_kib,
        loaded_rss_kib,
        seconds,
        workers,
        requests,
        errors,
        failed,
        per_second,
        routes,
    })
}

fn latency(ms: &mut [f64]) -> Latency {
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "an index into the samples"
        )]
        let i = ((ms.len() as f64 - 1.0) * q).round() as usize;
        ms.get(i).copied().unwrap_or_default()
    };
    Latency {
        count: ms.len(),
        p50: at(0.50),
        p95: at(0.95),
        p99: at(0.99),
        max: ms.last().copied().unwrap_or_default(),
    }
}

/// The resident memory of a process and all its descendants, from /proc.
fn tree_rss_kib(root: u32) -> Option<u64> {
    let mut parents: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        // The command name may contain spaces; the parent pid is the second field after its closing parenthesis.
        let Some(after) = stat.rfind(')').map(|i| &stat[i + 1..]) else {
            continue;
        };
        if let Some(ppid) = after.split_whitespace().nth(1).and_then(|p| p.parse().ok()) {
            parents.entry(ppid).or_default().push(pid);
        }
    }
    let mut total = 0;
    let mut stack = vec![root];
    while let Some(pid) = stack.pop() {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        total += status
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        stack.extend(parents.get(&pid).into_iter().flatten());
    }
    Some(total)
}
