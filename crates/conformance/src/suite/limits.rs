use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::ensure;
use serde_json::json;

use super::{Context, Scenario, refused};
use crate::client::{As, Client, Window};

const MARGIN: f64 = 20.0;
const SETTLE: f64 = 0.25;

fn limit(bucket: &str) -> u32 {
    match bucket {
        "reader-sign-in" => 15,
        "display-pairing" => 180,
        "oidc-sign-in" => 60,
        "reading-apps" => 600,
        "agents" => 300,
        _ => u32::MAX,
    }
}

fn reset_at(window: Window) -> f64 {
    Duration::from_secs(window.reset).as_secs_f64()
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

#[derive(Debug, Clone, Copy)]
struct Left {
    seconds: f64,
    requests: u32,
}

impl Left {
    fn of(client: &Client, bucket: &str) -> Option<Self> {
        client.window(bucket).map(|window| Self {
            seconds: reset_at(window) - now(),
            requests: window.remaining,
        })
    }

    fn lasts(self, needed: u32) -> bool {
        self.seconds >= MARGIN && self.requests >= needed
    }
}

fn until_new(windows: &[Option<Left>]) -> f64 {
    windows
        .iter()
        .flatten()
        .filter(|left| left.seconds > 0.0)
        .fold(0.0, |longest, left| longest.max(left.seconds + SETTLE))
}

fn renewal(windows: &[Option<Left>], needed: u32) -> Option<f64> {
    let last = windows
        .iter()
        .all(|window| window.is_some_and(|left| left.lasts(needed)));
    (!last).then(|| until_new(windows))
}

impl Context<'_> {
    pub(super) fn pace(&self, bucket: &'static str, needed: u32) -> anyhow::Result<u32> {
        let (nth, first) = {
            let mut paced = self.paced.borrow_mut();
            let first = !paced.contains(&bucket);
            paced.push(bucket);
            (paced.len(), first)
        };
        let key = format!("{}/{bucket}/{nth}", self.scenario);
        let mut windows = vec![Left::of(self.client, bucket)];
        let wait = if let Some(renew) = self.shared.renewed(&key) {
            renew.then(|| until_new(&windows))
        } else {
            windows.extend(self.other.filter(|_| first).map(|other| Left::of(other, bucket)));
            let wait = renewal(&windows, needed);
            self.shared.renew(key, wait.is_some());
            wait
        };
        if let Some(wait) = wait {
            self.shared.wait(Duration::from_secs_f64(wait));
            self.client.forget_window(bucket);
        }
        let left = match self.client.window(bucket) {
            Some(w) if reset_at(w) > now() => w.remaining,
            _ => limit(bucket),
        };
        ensure!(left >= needed, "{bucket} has {left} requests left, {needed} needed");
        Ok(left)
    }
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "sign-in runs out after fifteen a minute",
        run: exhaustion,
    }]
}

fn exhaustion(cx: &Context<'_>) -> anyhow::Result<()> {
    let left = cx.pace("reader-sign-in", 1)?;
    let path = "/api/v2/auth/kavita";
    let malformed = json!({"key": "x"});
    for _ in 0..left {
        let reply = cx.client.post(As::Nobody, path, &malformed)?;
        refused(&reply, 422, "invalid_key_format")?;
    }
    let window = cx.client.window("reader-sign-in");
    ensure!(
        window.is_some_and(|w| w.remaining == 0 && w.limit == limit("reader-sign-in")),
        "the window should be used up: {window:?}"
    );
    let over = cx.client.post(As::Nobody, path, &malformed)?;
    refused(&over, 429, "request_rate_limited")?;
    let retry: u64 = over
        .header_values("retry-after")
        .first()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| anyhow::anyhow!("a 429 without Retry-After seconds"))?;
    ensure!((1..=60).contains(&retry), "Retry-After {retry} is outside the window");
    let account = cx.descriptor.account("reader")?;
    let blocked = cx.client.post(As::Nobody, path, &json!({"key": account.key}))?;
    refused(&blocked, 429, "request_rate_limited")?;
    Ok(())
}

#[cfg(test)]
mod tests;
