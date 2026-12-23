#[derive(Debug, Default)]
pub(super) struct Answers {
    muted: bool,
    newest: u32,
    stopped: u32,
    sounding: u32,
}

impl Answers {
    pub(super) const fn ask(&mut self) {
        self.muted = false;
    }

    pub(super) const fn stop(&mut self) -> u32 {
        self.muted = true;
        self.stopped = self.newest;
        self.stopped
    }

    pub(super) const fn talked_over(&mut self) -> u32 {
        self.muted = false;
        self.stopped = self.newest;
        self.stopped
    }

    pub(super) fn wanted(&mut self, answer: u32) -> bool {
        self.newest = self.newest.max(answer);
        if self.muted {
            self.stopped = self.newest;
        }
        answer > self.stopped
    }

    pub(super) const fn begins(&mut self, answer: u32) -> bool {
        let begins = self.sounding != answer;
        self.sounding = answer;
        begins
    }
}

#[derive(Debug, Default)]
pub(super) struct Questions(Option<u32>);

impl Questions {
    pub(super) fn ends(&mut self, turn: u32) -> bool {
        let ends = self.0.is_none_or(|before| turn > before);
        if ends {
            self.0 = Some(turn);
        }
        ends
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_arrive_late_never_end_the_next_question() {
        let mut questions = Questions::default();
        assert!(questions.ends(0) && questions.ends(1));
        assert!(!questions.ends(1) && !questions.ends(0));
        assert!(questions.ends(2));
    }

    #[test]
    fn a_stopped_answer_is_never_wanted_again() {
        let mut answers = Answers::default();
        assert!(answers.wanted(1) && answers.begins(1) && !answers.begins(1));
        assert_eq!(answers.stop(), 1);
        assert!(
            !answers.wanted(1) && !answers.wanted(2),
            "stopped, or on its way when stopped"
        );
        answers.ask();
        assert!(!answers.wanted(1) && !answers.wanted(2) && answers.wanted(3));
        assert!(answers.begins(3));
    }

    #[test]
    fn talking_over_an_answer_drops_it_and_lets_the_next_one_through() {
        let mut answers = Answers::default();
        assert_eq!(answers.talked_over(), 0, "nothing had been said");
        assert!(answers.wanted(1));
        assert_eq!(answers.talked_over(), 1);
        assert_eq!(answers.talked_over(), 1, "talked over again before the next answer");
        assert!(!answers.wanted(1) && answers.wanted(2));
        answers.stop();
        assert!(!answers.wanted(3), "stopped before it was heard");
        assert_eq!(answers.talked_over(), 3);
        assert!(answers.wanted(4), "the reader's next words end the stop");
    }
}
