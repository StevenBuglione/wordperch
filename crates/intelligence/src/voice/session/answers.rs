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

#[cfg(test)]
mod tests {
    use super::*;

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
}
