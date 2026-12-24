use std::collections::HashMap;

use crate::client::{Exchange, bucket};

pub(super) const REMAINING: &str = "x-ratelimit-remaining";
const SECONDS: u64 = 60;

#[derive(Debug, Clone, Copy)]
struct Count {
    limit: u64,
    remaining: u64,
    reset: u64,
}

impl Count {
    fn of(exchange: &Exchange) -> Option<Self> {
        let number = |name: &str| {
            let mut values = exchange.headers.iter().filter(|(n, _)| n == name);
            let (_, only) = values.next().filter(|_| values.next().is_none())?;
            only.trim().parse::<u64>().ok()
        };
        Some(Self {
            limit: number("x-ratelimit-limit")?,
            remaining: number(REMAINING)?,
            reset: number("x-ratelimit-reset")?,
        })
    }

    fn opens_a_full_window_after(self, last: Self) -> bool {
        self.reset >= last.reset + SECONDS && self.remaining + 1 == self.limit
    }
}

#[derive(Debug, Default)]
pub(super) struct Windows {
    last: HashMap<&'static str, [Count; 2]>,
}

impl Windows {
    pub(super) fn agree(&mut self, a: &Exchange, b: &Exchange) -> Option<bool> {
        let path = a.target.split('?').next().unwrap_or_default();
        let bucket = bucket(&a.method, path)?;
        let now = [Count::of(a)?, Count::of(b)?];
        Some(agrees(self.last.insert(bucket, now), now))
    }
}

fn agrees(last: Option<[Count; 2]>, [a, b]: [Count; 2]) -> bool {
    let same = a.remaining == b.remaining;
    let Some([was_a, was_b]) = last else { return same };
    match (a.reset != was_a.reset, b.reset != was_b.reset) {
        (false, false) => a.remaining + was_b.remaining == b.remaining + was_a.remaining,
        (true, true) => same,
        (true, false) => same || (a.opens_a_full_window_after(was_a) && b.remaining < was_b.remaining),
        (false, true) => same || (b.opens_a_full_window_after(was_b) && a.remaining < was_a.remaining),
    }
}
