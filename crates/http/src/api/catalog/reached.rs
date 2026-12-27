use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const USUAL: Duration = Duration::from_secs(3);
const LONGEST: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_secs(1);
const REST: Duration = Duration::from_secs(5);
const LOST: Duration = Duration::from_secs(60);
const A_WHILE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, Default)]
struct Heard {
    took: Duration,
    silent_since: Option<Instant>,
    rests_until: Option<Instant>,
    asked: Option<Instant>,
}

impl Heard {
    fn way(&mut self, now: Instant) -> Way {
        if self.asked.is_some_and(|asked| now.duration_since(asked) < LOST) {
            return if self.silent_since.is_some() {
                Way::Silent
            } else {
                Way::StillAsking
            };
        }
        self.asked = None;
        let Some(rests_until) = self.rests_until else {
            return Way::Ask((self.took * 2).clamp(USUAL, LONGEST));
        };
        if rests_until > now {
            return Way::Silent;
        }
        self.asked = Some(now);
        Way::AskOnceMore(AGAIN)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    Ask(Duration),
    AskOnceMore(Duration),
    StillAsking,
    Silent,
}

#[derive(Debug, Default)]
pub(in crate::api) struct Reached(Mutex<HashMap<String, Heard>>);

impl Reached {
    fn change<T>(&self, connection: &str, change: impl FnOnce(&mut Heard) -> T) -> T {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        change(held.entry(connection.to_owned()).or_default())
    }

    pub(super) fn way(&self, connection: &str, now: Instant) -> Way {
        self.change(connection, |heard| heard.way(now))
    }

    pub(super) fn late(&self, connection: &str, asked: Instant) {
        self.change(connection, |heard| heard.asked = Some(asked));
    }

    pub(super) fn settled(&self, connection: &str) {
        self.change(connection, |heard| heard.asked = None);
    }

    pub(in crate::api) fn answered(&self, connection: &str, took: Duration) {
        self.change(connection, |heard| {
            *heard = Heard {
                took,
                ..Heard::default()
            };
        });
    }

    pub(in crate::api) fn failed(&self, connection: &str, asked: Instant, now: Instant) {
        self.change(connection, |heard| {
            heard.asked = None;
            heard.silent_since.get_or_insert(asked);
            heard.rests_until = (now.duration_since(asked) >= AGAIN).then(|| now + REST);
        });
    }

    pub(in crate::api) fn silent(&self, connection: &str) -> bool {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.get(connection).is_some_and(|heard| heard.silent_since.is_some())
    }

    pub(super) fn silent_for_a_while(&self, connection: &str, now: Instant) -> bool {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let since = held.get(connection).and_then(|heard| heard.silent_since);
        since.is_some_and(|since| now.duration_since(since) >= A_WHILE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_silent_library_is_asked_by_one_request_at_a_time_after_a_rest() {
        let reached = Reached::default();
        let asked = Instant::now();
        assert_eq!(reached.way("one", asked), Way::Ask(USUAL));
        reached.failed("one", asked, asked + 10 * SECOND);
        assert_eq!(reached.way("one", asked + 14 * SECOND), Way::Silent);
        assert_eq!(reached.way("two", asked + 14 * SECOND), Way::Ask(USUAL));
        assert_eq!(reached.way("one", asked + 15 * SECOND), Way::AskOnceMore(AGAIN));
        assert_eq!(reached.way("one", asked + 16 * SECOND), Way::Silent);
        assert_eq!((reached.silent("one"), reached.silent("two")), (true, false));
        reached.answered("one", SECOND / 10);
        assert!(!reached.silent("one"));
        assert_eq!(reached.way("one", asked + 17 * SECOND), Way::Ask(USUAL));
    }

    #[test]
    fn a_library_that_takes_long_is_given_the_time_it_took_before() {
        let reached = Reached::default();
        let asked = Instant::now();
        reached.late("one", asked);
        assert_eq!(reached.way("one", asked + 4 * SECOND), Way::StillAsking);
        reached.answered("one", 4 * SECOND);
        assert_eq!(reached.way("one", asked + 5 * SECOND), Way::Ask(8 * SECOND));
        reached.answered("one", 9 * SECOND);
        assert_eq!(reached.way("one", asked + 20 * SECOND), Way::Ask(LONGEST));
    }

    #[test]
    fn a_library_that_refuses_at_once_is_asked_every_time() {
        let reached = Reached::default();
        let asked = Instant::now();
        reached.failed("one", asked, asked + SECOND / 10);
        assert_eq!(reached.way("one", asked + SECOND), Way::Ask(USUAL));
        assert!(!reached.silent_for_a_while("one", asked + 59 * SECOND));
        reached.failed("one", asked + 60 * SECOND, asked + 60 * SECOND);
        assert!(reached.silent_for_a_while("one", asked + 60 * SECOND));
        reached.answered("one", SECOND);
        assert!(!reached.silent_for_a_while("one", asked + 90 * SECOND));
    }

    #[test]
    fn a_request_that_was_lost_does_not_keep_a_library_silent() {
        let reached = Reached::default();
        let asked = Instant::now();
        reached.late("one", asked);
        assert_eq!(reached.way("one", asked + LOST), Way::Ask(USUAL));
    }
}
