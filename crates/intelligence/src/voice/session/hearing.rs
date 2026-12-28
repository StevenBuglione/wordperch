use std::time::Instant;

use serde_json::json;

use super::{Live, StepKind, Wire};

const ENOUGH: usize = 4;
const CLOSED: [char; 8] = ['.', '?', '!', '…', '。', '？', '！', '؟'];
const UNSPACED: [(char, char); 4] = [
    ('\u{0E00}', '\u{0EFF}'),
    ('\u{1000}', '\u{109F}'),
    ('\u{1780}', '\u{17FF}'),
    ('\u{2E80}', '\u{9FFF}'),
];

fn unspaced(letter: char) -> bool {
    letter.is_alphanumeric() && UNSPACED.iter().any(|(from, to)| (*from..=*to).contains(&letter))
}

fn cut(text: &str) -> bool {
    let words = text.trim_end_matches(|c: char| !c.is_alphanumeric() && !CLOSED.contains(&c));
    let spoken = text.chars().any(char::is_alphanumeric);
    let letters = words.chars().filter(|letter| unspaced(*letter)).count();
    let many = letters.max(words.split_whitespace().count());
    spoken && many < ENOUGH && !words.ends_with(CLOSED)
}

fn started(text: &str) -> String {
    format!("{}…", text.trim_end_matches(|c: char| !c.is_alphanumeric()))
}

impl Live<'_> {
    pub(super) async fn listened<C: crate::Config>(
        &mut self,
        socket: &impl Wire,
        (turn, text, last): (u32, &str, bool),
    ) {
        if self.microphone.live() && self.board.moves_on(turn, text) {
            self.moved_on();
        }
        let answered = self.actions.heard::<C>(turn, text, last);
        if !answered.is_empty() {
            self.board.spends(turn);
        }
        self.board.heard(turn, text, last);
        self.timings.heard(turn, text, Instant::now());
        if let Some(opens) = &mut self.opens {
            opens.heard(text, last, Instant::now());
        }
        self.task.step(StepKind::Listening, "Listening", None);
        if last {
            self.thinking.said(text);
        }
        if last && self.questions.ends(turn) {
            self.microphone.finish();
        }
        self.heard(socket, turn, text, last).await;
        for frame in answered {
            socket.text(&frame).await;
        }
    }

    async fn heard(&mut self, socket: &impl Wire, turn: u32, text: &str, last: bool) {
        let mut frame = json!({"type": "heard", "text": text, "final": last});
        if self.microphone.live() {
            if self.microphone.begins(turn) {
                let answer = self.answers.talked_over();
                self.saver.cut(answer, Instant::now());
                self.saver.begins(turn, Instant::now());
                socket
                    .text(&json!({"type": "speech", "turn": turn, "answer": answer}))
                    .await;
            }
            if let Some(fields) = frame.as_object_mut() {
                fields.insert("turn".to_owned(), turn.into());
            }
            let cut = last && self.cuts && cut(text);
            if let Some(fields) = frame.as_object_mut().filter(|_| cut) {
                fields.insert("cut".to_owned(), true.into());
            }
            let kept = if cut { started(text) } else { text.to_owned() };
            self.saver.hears(turn, &kept, last, Instant::now());
        }
        if last || !text.is_empty() {
            socket.text(&frame).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{cut, started};

    #[test]
    fn a_short_line_without_an_end_may_be_only_the_start() {
        for start in ["What happens", "Who is the", "Who is the-", "Quién", "第一"] {
            assert!(cut(start), "{start}");
        }
        for whole in [
            "What happens?",
            "Go back.",
            "\"Why?\"",
            "Who keeps the light",
            "Is the most important person in that chapter?",
            "灯台守は誰ですか",
            "",
            "...",
        ] {
            assert!(!cut(whole), "{whole}");
        }
    }

    #[test]
    fn the_chat_keeps_it_as_an_unfinished_line() {
        assert_eq!(started("Who is the"), "Who is the…");
        assert_eq!(started("Who is the- "), "Who is the…");
    }
}
