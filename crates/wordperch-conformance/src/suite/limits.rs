//! Rate limits: keeping the windows of two servers in step, and the sign-in bucket running out.
//!
//! The server's limiter (and so the contract) gives each bucket one installation-wide window per process. A window starts
//! at the first request after the last one ended and lasts a minute; every request to the route counts, refused or
//! not. Two servers in a comparison run each scenario one after the other, so their windows start a little apart.
//! [`Context::pace`] keeps them comparable: when a window is about to end, or has too little room left, both
//! servers wait for their own to end, so the next request starts a new one on each.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::ensure;
use serde_json::json;

use super::{Context, Scenario, refused};
use crate::client::As;

/// How close to its end a window may be and still be used. Each scenario takes far less.
const MARGIN: f64 = 20.0;

/// Each bucket's requests per window, as the contract describes it.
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

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

impl Context<'_> {
    /// Makes room for `needed` requests to a bucket and returns how many the current window still allows.
    ///
    /// The first server of a comparison decides whether to wait for a new window; the second does the same, so
    /// both count the scenario's requests from the same point. When the first's window has already ended, the
    /// second's, which started later, may not have: it waits for its own to end.
    pub(super) fn pace(&self, bucket: &'static str, needed: u32) -> anyhow::Result<u32> {
        let window = self.client.window(bucket);
        #[allow(clippy::cast_precision_loss, reason = "Unix seconds are far below 2^52")]
        let left = window.map(|w| (w.reset as f64 - now(), w.remaining));
        let mine = left.is_some_and(|(left, remaining)| left.abs() < MARGIN || (left > 0.0 && remaining < needed));
        let live = left.is_some_and(|(left, _)| left > 0.0);
        // The first server waits, or its window has already ended: either way its next request starts a new one. The
        // second server's window started later, so it may still run then; it waits for it to end too. A scenario
        // that paces more than once gets a decision for each, in order.
        let nth = self.paced.replace(self.paced.get() + 1);
        let (wait, new) = self
            .shared
            .decide(format!("{}/{bucket}/{nth}", self.scenario), (mine, mine || !live));
        if wait || (new && live) {
            if let Some(w) = window {
                // `X-RateLimit-Reset` is the window's end rounded up to a second, so it has surely ended by then.
                #[allow(clippy::cast_precision_loss, reason = "Unix seconds are far below 2^52")]
                let wait = w.reset as f64 + 0.25 - now();
                if wait > 0.0 {
                    std::thread::sleep(Duration::from_secs_f64(wait));
                }
            }
            self.client.forget_window(bucket);
        }
        #[allow(clippy::cast_precision_loss, reason = "Unix seconds are far below 2^52")]
        let left = match self.client.window(bucket) {
            Some(w) if (w.reset as f64) > now() => w.remaining,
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

/// Uses up what is left of the sign-in window with requests that are refused anyway, then one more.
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
    // Even a well-formed sign-in waits now.
    let account = cx.descriptor.account("reader")?;
    let blocked = cx.client.post(As::Nobody, path, &json!({"key": account.key}))?;
    refused(&blocked, 429, "request_rate_limited")?;
    Ok(())
}
