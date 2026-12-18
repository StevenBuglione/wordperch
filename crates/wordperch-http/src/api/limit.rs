//! Installation-wide request limits, as Ktor's `RateLimit` plugin with `rateLimiter(limit, refillPeriod)` applies
//! them: one bucket per name for every caller, filled whole at the first request after its window ends.
//!
//! Each server keeps its own buckets. While a group of routes moves, the routes left in Kotlin keep Kotlin's bucket
//! of the same name, so together they allow up to twice the limit; the limits guard against floods, not a count.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::Response;

use super::support::private_json;

/// One named bucket.
#[derive(Debug)]
pub(crate) struct Bucket {
    limit: u32,
    period_ms: i64,
    /// Tokens left and when the window began, in milliseconds; `None` before the first request.
    state: Mutex<Option<(u32, i64)>>,
}

/// What a request may do.
pub(crate) enum Spend {
    /// Go ahead; the reply carries these headers.
    Allowed(HeaderMap),
    /// Refused with Kotlin's 429.
    Refused(Response),
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Ktor's `formatHeaderSeconds`: milliseconds rounded up to whole seconds.
fn seconds(ms: i64) -> HeaderValue {
    HeaderValue::from((ms + 999) / 1000)
}

impl Bucket {
    pub(crate) const fn new(limit: u32, period_seconds: i64) -> Self {
        Self {
            limit,
            period_ms: period_seconds * 1000,
            state: Mutex::new(None),
        }
    }

    pub(crate) fn spend(&self) -> Spend {
        self.spend_at(now_ms())
    }

    fn spend_at(&self, now: i64) -> Spend {
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (tokens, start) = match *state {
            Some((tokens, start)) if self.period_ms - (now - start) > 0 => (tokens, start),
            _ => (self.limit, now),
        };
        if tokens == 0 {
            *state = Some((tokens, start));
            // Ktor refuses with an empty 429 and Kotlin's status handler writes the body: private headers once.
            let mut reply = private_json(
                StatusCode::TOO_MANY_REQUESTS,
                &serde_json::json!({ "code": "request_rate_limited" }),
            );
            reply
                .headers_mut()
                .insert(header::RETRY_AFTER, seconds(self.period_ms - (now - start)));
            return Spend::Refused(reply);
        }
        *state = Some((tokens - 1, start));
        let mut headers = HeaderMap::new();
        headers.insert(
            HeaderName::from_static("x-ratelimit-limit"),
            HeaderValue::from(self.limit),
        );
        headers.insert(
            HeaderName::from_static("x-ratelimit-remaining"),
            HeaderValue::from(tokens - 1),
        );
        headers.insert(
            HeaderName::from_static("x-ratelimit-reset"),
            seconds(start + self.period_ms),
        );
        Spend::Allowed(headers)
    }
}

/// The headers of a bucket a request spent from before Rust handed it to Kotlin.
#[derive(Debug, Clone)]
pub(crate) struct Counted(pub(crate) HeaderMap);

/// Kotlin's reply to a request Rust counted, with Rust's headers in place of Kotlin's: Kotlin's bucket sees only the
/// requests handed to it, Rust's sees them all, as Kotlin's alone would. A 429 of Kotlin's own stays as it is.
pub(crate) fn recount(mut reply: Response, counted: &Counted) -> Response {
    if reply.status() != StatusCode::TOO_MANY_REQUESTS {
        for (name, value) in &counted.0 {
            reply.headers_mut().insert(name.clone(), value.clone());
        }
    }
    reply
}

/// Adds a bucket's headers to a reply, as Ktor's `appendIfAbsent` does.
pub(crate) fn with_headers(mut reply: Response, headers: &HeaderMap) -> Response {
    for (name, value) in headers {
        if !reply.headers().contains_key(name) {
            reply.headers_mut().insert(name.clone(), value.clone());
        }
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_whole_after_the_window() {
        let bucket = Bucket::new(2, 60);
        let Spend::Allowed(first) = bucket.spend_at(1_000) else {
            panic!()
        };
        assert_eq!(first["x-ratelimit-remaining"], "1");
        assert_eq!(first["x-ratelimit-reset"], "61");
        assert!(matches!(bucket.spend_at(1_500), Spend::Allowed(_)));
        let Spend::Refused(reply) = bucket.spend_at(1_501) else {
            panic!()
        };
        assert_eq!(reply.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(reply.headers()[header::RETRY_AFTER], "60");
        assert!(matches!(bucket.spend_at(60_999), Spend::Refused(_)));
        let Spend::Allowed(again) = bucket.spend_at(61_000) else {
            panic!()
        };
        assert_eq!(again["x-ratelimit-reset"], "121");
    }
}
