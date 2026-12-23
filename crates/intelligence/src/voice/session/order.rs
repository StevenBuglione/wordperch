use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use wordperch_intelligence_api::voice::Place;

const WRITTEN: usize = 16;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Mark {
    pub(super) nth: u64,
    pub(super) at: Option<Place>,
}

#[derive(Debug, Default)]
struct Now {
    requests: u64,
    at: Option<Place>,
    written: VecDeque<(String, Mark)>,
    turn: u64,
    reports: bool,
    working: bool,
}

#[derive(Debug, Default)]
pub(super) struct Order(Mutex<Now>);

impl Now {
    fn mark(&mut self) -> Mark {
        self.requests += 1;
        Mark {
            nth: self.requests,
            at: self.at.clone(),
        }
    }
}

impl Order {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn stands(&self, at: Option<Place>) {
        self.now().at = at;
    }

    pub(super) fn requests(&self) -> u64 {
        self.now().requests
    }

    pub(super) fn said(&self) -> Mark {
        let mut now = self.now();
        if !now.reports {
            now.turn += 1;
        }
        now.mark()
    }

    pub(super) fn wrote(&self, message: &str) {
        let mut now = self.now();
        if now.written.iter().any(|(known, _)| known == message) {
            return;
        }
        if now.written.len() >= WRITTEN {
            now.written.pop_front();
        }
        let mark = now.mark();
        now.written.push_back((message.to_owned(), mark));
    }

    pub(super) fn written(&self, message: &str) -> Mark {
        let now = self.now();
        let found = now.written.iter().find(|(known, _)| known == message);
        found.map_or_else(Mark::default, |(_, mark)| mark.clone())
    }

    pub(super) fn works(&self, working: bool) {
        let mut now = self.now();
        now.turn += 1;
        now.reports = true;
        now.working = working;
    }

    pub(super) fn turn(&self) -> u64 {
        self.now().turn
    }

    pub(super) fn answers_now(&self, turn: u64) -> bool {
        let now = self.now();
        now.turn == turn && (now.working || !now.reports)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(nth: u64, offset: i32) -> Mark {
        let href = "c1.xhtml".to_owned();
        let at = Some(Place { href, offset });
        Mark { nth, at }
    }

    #[test]
    fn a_message_keeps_the_place_it_was_written_at() {
        let order = Order::default();
        order.stands(mark(0, 1).at);
        order.wrote("m1");
        order.stands(mark(0, 2).at);
        order.wrote("m1");
        order.wrote("m2");
        assert_eq!(order.written("m1"), mark(1, 1));
        assert_eq!(order.written("m2"), mark(2, 2));
        assert_eq!(order.written("m3"), Mark::default(), "nobody saw it being written");
    }

    #[test]
    fn a_call_belongs_to_the_turn_it_was_made_in() {
        let order = Order::default();
        order.said();
        let first = order.turn();
        assert!(order.answers_now(first));
        order.said();
        assert!(!order.answers_now(first), "the reader said something else");
        assert!(order.answers_now(order.turn()));
    }

    #[test]
    fn an_agent_that_reports_its_work_acts_only_while_it_works() {
        let order = Order::default();
        order.works(true);
        let early = order.turn();
        order.said();
        assert!(order.answers_now(early), "it started just before the words arrived");
        order.works(false);
        order.said();
        assert!(!order.answers_now(early));
        assert!(!order.answers_now(order.turn()), "nobody works on the new words yet");
        order.works(true);
        assert!(!order.answers_now(early), "a call of the turn before");
        assert!(order.answers_now(order.turn()));
    }
}
