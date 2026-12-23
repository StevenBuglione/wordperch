#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Listening {
    Off,
    Until(i64),
    On,
}

#[derive(Debug)]
pub(super) struct Microphone {
    live: bool,
    interrupts: bool,
    listening: Listening,
    answering: bool,
    turn: u32,
}

impl Microphone {
    pub(super) const fn new(live: bool, interrupts: bool) -> Self {
        Self {
            live,
            interrupts,
            listening: Listening::Off,
            answering: false,
            turn: 0,
        }
    }

    pub(super) const fn live(&self) -> bool {
        self.live
    }

    pub(super) const fn open(&mut self, until: i64) {
        self.answering = false;
        self.listening = if self.live {
            Listening::On
        } else {
            Listening::Until(until)
        };
    }

    pub(super) const fn close(&mut self) {
        self.listening = Listening::Off;
    }

    pub(super) const fn finish(&mut self) {
        self.answering = false;
        if !self.live {
            self.close();
        }
    }

    pub(super) const fn answering(&mut self, answering: bool) {
        self.answering = answering;
    }

    pub(super) const fn hears(&self) -> bool {
        match self.listening {
            Listening::Off => false,
            Listening::Until(_) => true,
            Listening::On => self.interrupts || !self.answering,
        }
    }

    pub(super) const fn closes_at(&self) -> i64 {
        match self.listening {
            Listening::Until(at) => at,
            Listening::Off | Listening::On => i64::MAX,
        }
    }

    pub(super) const fn expired(&self, at: i64) -> bool {
        matches!(self.listening, Listening::Until(until) if until <= at)
    }

    pub(super) const fn begun(&self) -> u32 {
        self.turn
    }

    pub(super) const fn begins(&mut self, turn: u32) -> bool {
        let begins = turn > self.turn;
        if begins {
            self.turn = turn;
        }
        begins
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_heard_before_the_reader_starts_or_after_they_mute() {
        for live in [false, true] {
            let mut microphone = Microphone::new(live, true);
            assert!(!microphone.hears(), "live: {live}");
            microphone.open(30);
            assert!(microphone.hears(), "live: {live}");
            microphone.close();
            assert!(!microphone.hears(), "live: {live}");
        }
    }

    #[test]
    fn a_window_closes_with_the_turn_and_a_live_microphone_does_not() {
        let mut window = Microphone::new(false, true);
        window.open(30);
        assert!(!window.expired(29) && window.expired(30));
        assert_eq!(window.closes_at(), 30);
        window.finish();
        assert!(!window.hears());

        let mut live = Microphone::new(true, true);
        live.open(30);
        live.finish();
        assert!(live.hears() && !live.expired(i64::MAX));
        assert_eq!(live.closes_at(), i64::MAX);
    }

    #[test]
    fn an_agent_that_cannot_be_interrupted_hears_nothing_while_it_answers() {
        let mut polite = Microphone::new(true, false);
        polite.open(0);
        polite.answering(true);
        assert!(!polite.hears());
        polite.answering(false);
        assert!(polite.hears());
        polite.answering(true);
        polite.finish();
        assert!(polite.hears(), "Stop gives the turn back");
        polite.answering(true);
        polite.open(0);
        assert!(
            polite.hears(),
            "so does listening again after an answer that never ended"
        );

        let mut open = Microphone::new(true, true);
        open.open(0);
        open.answering(true);
        assert!(open.hears());
    }

    #[test]
    fn a_turn_begins_once_and_late_words_of_an_older_one_begin_nothing() {
        let mut microphone = Microphone::new(true, true);
        assert!(microphone.begins(1) && !microphone.begins(1));
        assert!(microphone.begins(2) && !microphone.begins(1));
    }
}
