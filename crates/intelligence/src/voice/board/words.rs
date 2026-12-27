use wordperch_core::utf16;
use wordperch_voice_api::Said;

const EARLIER: usize = 4_000;
const TYPED: u32 = u32::MAX;

#[derive(Debug, Clone, Default)]
pub(super) struct Words {
    now: Vec<(u32, String)>,
    before: String,
    question: String,
    answer: u32,
    over: bool,
    unsure: bool,
}

fn last(text: &str, most: usize) -> String {
    let more = utf16::utf16_len(text).saturating_sub(most);
    let mut skipped = 0;
    let rest = text.char_indices().find(|(_, c)| {
        let here = skipped >= more;
        skipped += c.len_utf16();
        here
    });
    rest.and_then(|(at, _)| text.get(at..)).unwrap_or_default().to_owned()
}

impl Words {
    fn joined(&self) -> String {
        let said: Vec<&str> = self.now.iter().map(|(_, text)| text.as_str()).collect();
        said.join("\n")
    }

    fn go_on(&mut self) {
        if std::mem::take(&mut self.over) {
            self.before = last(&format!("{}\n{}", self.before, self.joined()), EARLIER);
            self.now.clear();
        }
    }

    pub(super) fn heard(&mut self, turn: u32, text: &str, last: bool) {
        self.unsure = !last;
        let text = utf16::trim(text);
        if text.is_empty() {
            return;
        }
        if let Some((_, said)) = self.now.iter_mut().find(|(known, _)| *known == turn) {
            if last || text.starts_with(said.as_str()) {
                text.clone_into(said);
            } else {
                *said = format!("{said} {text}");
            }
            return;
        }
        self.go_on();
        self.now.push((turn, text.to_owned()));
    }

    pub(super) fn typed(&mut self, text: &str) {
        self.go_on();
        self.unsure = false;
        self.now.push((TYPED, text.to_owned()));
    }

    pub(super) fn answered(&mut self, answer: u32, text: &str, last: bool) {
        if answer != self.answer {
            self.answer = answer;
            self.question.clear();
        }
        if !last || self.question.is_empty() {
            self.question.push_str(text);
        }
    }

    pub(super) const fn rests(&mut self) {
        self.over = true;
    }

    pub(super) const fn worked(&mut self, working: bool) {
        self.over = !working;
    }

    pub(super) fn stopped(&mut self) {
        self.over = true;
        self.unsure = false;
        self.go_on();
    }

    pub(super) fn latest(&self) -> Option<(u32, &str)> {
        let spoken = self.now.iter().rfind(|(_, text)| !text.is_empty());
        spoken.map(|(turn, text)| (*turn, text.as_str()))
    }

    pub(super) const fn sure(&self) -> bool {
        !self.unsure
    }

    pub(super) fn said(&self) -> Said {
        Said {
            now: self.joined(),
            before: self.before.clone(),
            question: self.question.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_belong_to_one_piece_of_work_until_it_is_over() {
        let mut words = Words::default();
        words.heard(1, "Write that", false);
        assert!(!words.sure());
        words.heard(1, "Write that Mara lied.", true);
        words.answered(1, "One ", false);
        words.answered(1, "moment.", false);
        words.answered(1, "One moment.", true);
        words.rests();
        words.worked(true);
        assert_eq!(words.said().now, "Write that Mara lied.");
        words.heard(2, "And that", false);
        words.heard(2, "Jory", false);
        assert!(words.said().now.ends_with("And that Jory"));
        words.heard(2, "And that Jory knew.", true);
        assert_eq!(words.said().now, "Write that Mara lied.\nAnd that Jory knew.");
        words.worked(false);
        assert_eq!(words.said().now, "Write that Mara lied.\nAnd that Jory knew.");
        words.heard(3, "Who is Corvane?", true);
        let said = words.said();
        assert_eq!(said.now, "Who is Corvane?");
        assert_eq!(said.before.trim(), "Write that Mara lied.\nAnd that Jory knew.");
        assert_eq!(said.question, "One moment.");
    }

    #[test]
    fn nothing_said_before_a_stop_can_ask_for_anything_after_it() {
        let mut words = Words::default();
        words.heard(1, "Write that Mara lied.", true);
        words.worked(true);
        words.stopped();
        assert_eq!(words.said().now, "");
        words.typed("Undo that.");
        assert_eq!(words.said().now, "Undo that.");
    }

    #[test]
    fn only_the_end_of_a_long_talk_is_kept() {
        assert_eq!(last("abc\u{1f600}de", 3), "de");
        assert_eq!(last("abc", 5), "abc");
    }
}
