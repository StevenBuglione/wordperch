use std::time::Duration;

use anyhow::{Context as _, Result};

pub(crate) fn show(time: Duration) -> String {
    let micros = time.as_secs_f64() * 1e6;
    if micros < 1_000.0 {
        format!("{micros:.1} µs")
    } else {
        format!("{:.2} ms", micros / 1_000.0)
    }
}

pub(crate) fn row(name: &str, mut times: Vec<Duration>) {
    times.sort_unstable();
    let at = |per_mille: usize| {
        let index = times.len().saturating_sub(1) * per_mille / 1_000;
        show(times.get(index).copied().unwrap_or_default())
    };
    println!(
        "{name:<66} n {:>7}  p50 {:>9}  p95 {:>9}  p99 {:>9}  max {:>9}",
        times.len(),
        at(500),
        at(950),
        at(990),
        at(1_000)
    );
}

pub(crate) fn resident() -> Result<u64> {
    let rollup = std::fs::read_to_string("/proc/self/smaps_rollup")?;
    let line = rollup.lines().find_map(|line| line.strip_prefix("Rss:"));
    Ok(line
        .context("no resident size")?
        .trim()
        .trim_end_matches(" kB")
        .parse()?)
}

pub(crate) fn processor() -> Result<Duration> {
    let stat = std::fs::read_to_string("/proc/self/stat")?;
    let fields = stat.rsplit_once(')').context("no process name")?.1;
    let ticks = fields
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(str::parse::<u64>)
        .sum::<Result<u64, _>>()?;
    Ok(Duration::from_millis(ticks * 10))
}
