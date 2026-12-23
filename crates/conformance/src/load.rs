use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use serde::Serialize;

use crate::Descriptor;
use crate::client::{As, Client};
use crate::contract::Contract;
use crate::json::Lookup as _;

enum Step {
    Read(&'static str, String),
    Bookmark { made: String, href: String },
}

impl Step {
    const fn kind(&self) -> &'static str {
        match self {
            Self::Read(kind, _) => kind,
            Self::Bookmark { .. } => "bookmark",
        }
    }
}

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

fn opened(client: &Client, cookie: &str, book: &str) -> anyhow::Result<(String, String, String)> {
    client.wait_for(As::Cookie(cookie), "/api/v2/books", 90, |reply| {
        reply.status == 200 && reply.json().is_ok_and(|b| b.at("counts").is_object())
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
    let edition = copy
        .json()?
        .at("editionId")
        .as_str()
        .context("the prepared copy has no edition")?
        .to_owned();
    let manifest = client
        .get(As::Cookie(cookie), &format!("/api/v2/editions/{edition}/manifest"))?
        .expect(200)?;
    let first = manifest.json()?.at("blocks").at(0);
    let href = first
        .at("href")
        .as_str()
        .context("the manifest has no block")?
        .to_owned();
    let block = first.at("id").as_str().context("the first block has no id")?.to_owned();
    Ok((edition, href, block))
}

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
                .and_then(|j| j.at("id").as_str().map(str::to_owned));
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

pub fn replay(
    descriptor: &Descriptor,
    name: Option<&str>,
    contract: &Arc<Contract>,
    passes: usize,
    only: Option<&str>,
) -> anyhow::Result<usize> {
    let server = descriptor.server(name)?;
    let client = Client::lean_json(&server.origin, Arc::clone(contract))?;
    let cookie = descriptor.reader_cookie.as_str();
    let (edition, href, block) = opened(&client, cookie, &descriptor.book)?;
    let mut steps = steps(&descriptor.book, &edition, &href, &block);
    steps.retain(|step| only.is_none_or(|kind| step.kind() == kind));
    anyhow::ensure!(
        !steps.is_empty(),
        "no replayed request is called {}",
        only.unwrap_or_default()
    );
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

#[derive(Debug, Serialize)]
pub struct Latency {
    pub count: usize,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

type Samples = Mutex<BTreeMap<&'static str, Vec<f64>>>;

type Errors = Mutex<BTreeMap<&'static str, usize>>;

fn tally(timed: &mut Vec<(&'static str, Option<f64>)>, samples: &Samples, errors: &Errors) {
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

#[derive(Clone, Copy)]
struct Load<'a> {
    cookie: &'a str,
    steps: &'a [Step],
    deadline: Instant,
    samples: &'a Samples,
    errors: &'a Errors,
}

fn hammer(client: &Client, load: Load<'_>, worker: usize) {
    let mut i = worker;
    let mut timed = Vec::new();
    while Instant::now() < load.deadline {
        let Some(step) = load.steps.get(i % load.steps.len()) else {
            break;
        };
        perform(client, load.cookie, step, worker, &mut timed);
        i += 1;
        tally(&mut timed, load.samples, load.errors);
    }
}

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
    let samples: Arc<Samples> = Arc::default();
    let errors: Arc<Errors> = Arc::default();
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
                let load = Load {
                    cookie,
                    steps,
                    deadline,
                    samples: &samples,
                    errors: &errors,
                };
                hammer(&client, load, worker);
            }));
        }
        for handle in handles {
            drop(handle.join());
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
    let per_second = counted(requests) / Duration::from_secs(seconds).as_secs_f64();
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

fn counted(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

fn rank_index(rank: f64) -> usize {
    Duration::try_from_secs_f64(rank).map_or(0, |whole| usize::try_from(whole.as_secs()).unwrap_or(usize::MAX))
}

pub(crate) fn latency(ms: &mut [f64]) -> Latency {
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let i = rank_index(((counted(ms.len()) - 1.0) * q).round());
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

fn tree_rss_kib(root: u32) -> Option<u64> {
    let mut parents: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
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

#[cfg(test)]
mod tests {
    use super::{counted, latency, rank_index};

    #[test]
    fn ranks_round_to_the_sample_they_name() {
        assert_eq!(rank_index(-1.0), 0);
        assert_eq!(rank_index(-0.0), 0);
        assert_eq!(rank_index(0.0), 0);
        assert_eq!(rank_index(9.0), 9);
        assert!((counted(40) - 40.0).abs() < f64::EPSILON);
        let mut ms: Vec<f64> = (1..=100).map(f64::from).collect();
        let shown = latency(&mut ms);
        assert_eq!(shown.count, 100);
        assert!((shown.p50 - 51.0).abs() < f64::EPSILON);
        assert!((shown.p95 - 95.0).abs() < f64::EPSILON);
        assert!((shown.p99 - 99.0).abs() < f64::EPSILON);
        assert!(latency(&mut []).p50.abs() < f64::EPSILON);
    }
}
