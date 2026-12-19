use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::ensure;
use serde_json::json;

use super::{Context, Scenario, refused};
use crate::client::{As, Window};

const MARGIN: f64 = 20.0;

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

impl Context<'_> {
    pub(super) fn pace(&self, bucket: &'static str, needed: u32) -> anyhow::Result<u32> {
        let window = self.client.window(bucket);
        let left = window.map(|w| (reset_at(w) - now(), w.remaining));
        let mine = left.is_some_and(|(left, remaining)| left.abs() < MARGIN || (left > 0.0 && remaining < needed));
        let live = left.is_some_and(|(left, _)| left > 0.0);
        let nth = self.paced.replace(self.paced.get() + 1);
        let (wait, new) = self
            .shared
            .decide(format!("{}/{bucket}/{nth}", self.scenario), (mine, mine || !live));
        if wait || (new && live) {
            let wait = window.map(|w| reset_at(w) + 0.25 - now());
            if let Some(wait) = wait.filter(|wait| *wait > 0.0) {
                crate::clock::pause(Duration::from_secs_f64(wait));
            }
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
