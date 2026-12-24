use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use wordperch_core::utf16;

#[derive(Debug, Default)]
struct Calls {
    running: HashMap<String, Instant>,
    count: usize,
    took: Duration,
}

#[derive(Debug, Default)]
pub(in crate::voice) struct Tools(Mutex<Calls>);

impl Tools {
    pub(in crate::voice) fn used(&self, call: &Value, now: Instant) {
        let Some(id) = call["callId"].as_str() else {
            return;
        };
        let mut calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let runs = matches!(call["state"].as_str(), None | Some("running"));
        match calls.running.remove(id) {
            Some(began) if runs => {
                calls.running.insert(id.to_owned(), began);
            }
            Some(began) => calls.took += now.saturating_duration_since(began),
            None => {
                calls.count += 1;
                if runs {
                    calls.running.insert(id.to_owned(), now);
                }
            }
        }
    }

    fn total(&self) -> (usize, Duration) {
        let calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (calls.count, calls.took)
    }
}

#[derive(Debug)]
pub(super) struct Timings {
    began: Instant,
    ready: Duration,
    turn: u32,
    said: Option<Instant>,
    waits: Vec<Duration>,
    asked: Option<Instant>,
    opened: Option<Duration>,
}

impl Timings {
    pub(super) fn ready(began: Instant) -> Self {
        Self {
            began,
            ready: began.elapsed(),
            turn: 0,
            said: None,
            waits: Vec::new(),
            asked: None,
            opened: None,
        }
    }

    pub(super) const fn opens(&mut self, now: Instant) {
        self.asked = Some(now);
    }

    pub(super) fn heard(&mut self, turn: u32, text: &str, now: Instant) {
        if turn > self.turn && !utf16::trim(text).is_empty() {
            self.said = Some(now);
        }
    }

    pub(super) fn answers(&mut self, turn: u32, now: Instant) {
        if let Some(asked) = self.asked.take() {
            self.opened = Some(now.saturating_duration_since(asked));
        }
        if let Some(said) = self.said.take() {
            self.turn = turn;
            self.waits.push(now.saturating_duration_since(said));
        }
    }

    fn replies(&self) -> (Option<Duration>, Option<Duration>) {
        let mut waits = self.waits.clone();
        waits.sort_unstable();
        (waits.get(waits.len() / 2).copied(), waits.last().copied())
    }

    pub(super) fn tell(&self, ending: &str, microphone: Option<Duration>, tools: &Tools) {
        let (median, worst) = self.replies();
        let (calls, took) = tools.total();
        tracing::info!(
            ending,
            seconds = self.began.elapsed().as_secs(),
            ready_ms = self.ready.as_millis(),
            opening_ms = self.opened.map(|wait| wait.as_millis()),
            replies = self.waits.len(),
            reply_median_ms = median.map(|wait| wait.as_millis()),
            reply_worst_ms = worst.map(|wait| wait.as_millis()),
            microphone_wait_ms = microphone.map(|wait| wait.as_millis()),
            tool_calls = calls,
            tools_ms = took.as_millis(),
            "a live talk ended"
        );
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_reply_is_timed_from_the_last_words_before_its_first_sound() {
        let start = Instant::now();
        let mut timings = Timings::ready(start);
        timings.answers(0, start);
        timings.heard(1, "Who is", start);
        timings.heard(1, "Who is Mara?", start + SECOND);
        timings.answers(1, start + SECOND * 3);
        timings.heard(1, "Who is Mara?", start + SECOND * 4);
        timings.answers(1, start + SECOND * 9);
        timings.heard(2, " ", start + SECOND * 10);
        timings.answers(2, start + SECOND * 11);
        assert_eq!(timings.waits, [SECOND * 2], "words written down late begin nothing");
        for (turn, wait) in [(3, 7), (4, 1)] {
            let said = start + SECOND * 20 * turn;
            timings.heard(turn, "And then?", said);
            timings.answers(turn, said + SECOND * wait);
        }
        assert_eq!(timings.replies(), (Some(SECOND * 2), Some(SECOND * 7)));
        assert_eq!(Timings::ready(start).replies(), (None, None));
    }

    #[test]
    fn a_tool_is_counted_once_and_timed_until_it_is_done() {
        let (tools, start) = (Tools::default(), Instant::now());
        let call = |id: &str, state: Option<&str>| json!({"callId": id, "tool": "show", "state": state});
        tools.used(&call("a", None), start);
        tools.used(&call("b", Some("running")), start + SECOND);
        tools.used(&call("a", Some("running")), start + SECOND);
        tools.used(&call("a", Some("done")), start + SECOND * 2);
        tools.used(&call("b", Some("failed")), start + SECOND * 5);
        tools.used(&call("c", Some("done")), start + SECOND * 6);
        tools.used(&json!({"tool": "show"}), start);
        assert_eq!(tools.total(), (3, SECOND * 6));
    }
}
