const TYPED: u32 = u32::MAX;

#[derive(Debug, Clone, Default)]
pub struct ActionGate {
    offered: Vec<String>,
    newest: u32,
    finished: u32,
    turn: Option<u32>,
    before: Option<u32>,
    taken: bool,
}

impl ActionGate {
    pub fn new(offered: Vec<String>) -> Self {
        Self {
            offered,
            newest: 0,
            finished: 0,
            turn: None,
            before: None,
            taken: false,
        }
    }

    pub fn offered(&self) -> &[String] {
        &self.offered
    }

    pub const fn heard(&mut self, turn: u32, last: bool) -> bool {
        if turn < self.newest {
            self.before = None;
            return false;
        }
        if turn > self.newest {
            self.newest = turn;
            if let Some(finished) = self.turn.take() {
                self.before = Some(finished);
            }
        }
        if !last || turn == self.finished {
            return false;
        }
        self.finished = turn;
        self.turn = Some(turn);
        self.before = None;
        self.taken = false;
        true
    }

    pub const fn unheard(&mut self, turn: u32) {
        if turn == self.newest && self.turn.is_none() {
            self.turn = self.before.take();
        }
    }

    pub const fn wrote(&mut self) {
        self.turn = Some(TYPED);
        self.before = None;
        self.taken = true;
    }

    pub const fn current(&self) -> Option<u32> {
        self.turn
    }

    pub const fn take(&mut self) {
        self.taken = true;
    }

    pub const fn stopped(&mut self) {
        self.turn = None;
        self.before = None;
    }

    pub fn admits(&mut self, action: &str, turn: u32) -> bool {
        let wanted = !self.taken && self.turn == Some(turn) && self.offered.iter().any(|offered| offered == action);
        self.taken |= wanted;
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_needs_an_offer_and_a_finished_turn_and_happens_once() {
        let mut gate = ActionGate::new(vec!["bookmark".into()]);
        assert!(!gate.admits("bookmark", 1), "nobody has spoken");
        gate.heard(1, false);
        assert!(!gate.admits("bookmark", 1), "the turn isn't finished");
        gate.heard(1, true);
        assert!(!gate.admits("delete", 1), "never offered");
        assert!(!gate.admits("bookmark", 2), "another turn");
        assert!(gate.admits("bookmark", 1));
        assert!(!gate.admits("bookmark", 1), "once for a turn");
        gate.heard(1, true);
        assert!(!gate.admits("bookmark", 1), "nor when the same words arrive again");
        gate.heard(2, true);
        gate.stopped();
        gate.heard(2, true);
        assert!(!gate.admits("bookmark", 2), "the reader stopped it");
        gate.heard(3, true);
        assert!(gate.admits("bookmark", 3));
    }

    #[test]
    fn a_noise_without_words_leaves_the_request_as_it_was() {
        let mut gate = ActionGate::new(vec!["back".into()]);
        gate.heard(1, true);
        gate.heard(2, false);
        assert!(!gate.admits("back", 1), "it may still become words");
        gate.unheard(2);
        assert!(gate.admits("back", 1));
        gate.heard(3, false);
        gate.unheard(3);
        assert!(!gate.admits("back", 1), "still once");
        gate.heard(4, true);
        gate.heard(5, false);
        gate.stopped();
        gate.unheard(5);
        assert!(!gate.admits("back", 4), "the reader stopped it");
    }

    #[test]
    fn late_words_of_an_older_turn_ask_for_nothing() {
        let mut gate = ActionGate::new(vec!["back".into()]);
        gate.heard(1, false);
        gate.heard(2, false);
        assert!(!gate.heard(1, true));
        assert!(!gate.admits("back", 1));
        assert!(gate.heard(2, true) && gate.admits("back", 2));
        gate.heard(3, false);
        gate.heard(4, false);
        gate.heard(3, true);
        gate.unheard(4);
        assert!(!gate.admits("back", 2), "the reader said something since");
    }

    #[test]
    fn a_request_goes_stale_when_the_reader_speaks_again() {
        let mut gate = ActionGate::new(vec!["back".into()]);
        gate.heard(1, true);
        gate.heard(2, false);
        assert!(!gate.admits("back", 1), "the reader is saying something else");
        gate.heard(2, true);
        assert!(!gate.admits("back", 1));
        assert!(gate.admits("back", 2));
    }

    #[test]
    fn nothing_is_admitted_when_nothing_is_offered() {
        let mut gate = ActionGate::default();
        gate.heard(1, true);
        assert!(!gate.admits("bookmark", 1));
    }
}
