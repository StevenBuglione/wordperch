//! A steady read load and the numbers the Rust server is measured against: latency per route, throughput, and the
//! memory of the server's whole process tree (the archived Kotlin server with its children counts as one server).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::Descriptor;
use crate::client::{As, Client};
use crate::contract::Contract;

/// The read routes a reader's session makes most, by what the reader does.
fn routes(book: &str) -> Vec<(&'static str, String)> {
    vec![
        ("me", "/api/v2/me".into()),
        ("home", "/api/v2/home".into()),
        ("library", "/api/v2/books".into()),
        ("book", format!("/api/v2/books/{book}")),
        ("search", "/api/v2/search?q=lantern".into()),
        ("bookmarks", format!("/api/v2/books/{book}/bookmarks")),
        ("highlights", "/api/v2/highlights".into()),
        ("release", "/api/v2/release".into()),
    ]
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
    let routes = routes(&descriptor.book);
    let samples: Arc<Mutex<BTreeMap<&'static str, Vec<f64>>>> = Arc::default();
    let errors = Arc::new(Mutex::new(0usize));
    let deadline = Instant::now() + Duration::from_secs(seconds);
    // One warm-up pass, so the first-use work (indexes, JIT) isn't counted as latency.
    let warm = Client::new(&server.origin, Arc::clone(contract))?;
    for (_, target) in &routes {
        warm.get(As::Cookie(&descriptor.reader_cookie), target)?;
    }
    std::thread::scope(|scope| -> anyhow::Result<()> {
        let mut handles = Vec::new();
        for worker in 0..workers {
            let (routes, samples, errors) = (&routes, Arc::clone(&samples), Arc::clone(&errors));
            let client = Client::lean(&server.origin, Arc::clone(contract))?;
            let cookie = descriptor.reader_cookie.as_str();
            handles.push(scope.spawn(move || {
                let mut i = worker;
                while Instant::now() < deadline {
                    let (label, target) = &routes[i % routes.len()];
                    i += 1;
                    let start = Instant::now();
                    let ok = client.get(As::Cookie(cookie), target).is_ok_and(|r| r.status < 400);
                    let ms = start.elapsed().as_secs_f64() * 1000.0;
                    if ok {
                        samples
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .entry(label)
                            .or_default()
                            .push(ms);
                    } else {
                        *errors.lock().unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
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
    let errors = *errors.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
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
