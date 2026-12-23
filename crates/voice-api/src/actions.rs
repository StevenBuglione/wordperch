#[derive(Debug, Clone, Default)]
pub struct ActionGate {
    offered: Vec<String>,
    turn: Option<u32>,
    taken: bool,
}

impl ActionGate {
    pub fn new(offered: Vec<String>) -> Self {
        Self {
            offered,
            turn: None,
            taken: false,
        }
    }

    pub fn offered(&self) -> &[String] {
        &self.offered
    }

    pub fn heard(&mut self, turn: u32, last: bool) {
        if last {
            self.turn = Some(turn);
            self.taken = false;
        } else if self.turn != Some(turn) {
            self.turn = None;
        }
    }

    pub const fn stopped(&mut self) {
        self.turn = None;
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
        gate.heard(2, true);
        gate.stopped();
        assert!(!gate.admits("bookmark", 2), "the reader stopped it");
        gate.heard(3, true);
        assert!(gate.admits("bookmark", 3));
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
