use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16;

use super::ahead::{Ahead, Met, Past, RUN, plain, words};
use super::forms::shortened;

const LONGEST_SENTENCE: usize = 600;
const SMALL_WORD: usize = 3;
const LEAST_HEADING: usize = 3;
const LINKS: [&str; 14] = [
    "and", "but", "so", "then", "or", "y", "pero", "und", "aber", "et", "mais", "e", "ma", "because",
];
const PRONOUNS: [&str; 62] = [
    "he", "she", "they", "it", "him", "her", "them", "his", "hers", "its", "their", "theirs", "this", "that", "these",
    "those", "who", "whose", "él", "ella", "ellos", "ellas", "ello", "esto", "eso", "este", "esta", "ese", "esa", "su",
    "sus", "er", "sie", "es", "ihr", "ihre", "ihm", "ihn", "sein", "seine", "dieser", "diese", "dieses", "il", "elle",
    "ils", "elles", "ce", "cela", "cette", "son", "sa", "ses", "leur", "leurs", "lui", "lei", "loro", "egli", "suo",
    "sua", "questo",
];

static ENDS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"[.!?…。！？]+["'”’»)\]*_]*\s|\n"#).ok());

#[derive(Debug, Clone, Default)]
pub struct Unread {
    ahead: Ahead,
    met: Met,
}

impl Unread {
    pub const fn of(ahead: Ahead, met: Met) -> Self {
        Self { ahead, met }
    }

    #[cfg(test)]
    fn new(read: &[&str], ahead: &[&str], said: &[&str], up_to: Option<i32>) -> Self {
        Self::of(Ahead::new(read, ahead), Met::new(read, said, up_to))
    }

    pub fn unknown() -> Self {
        Self::default()
    }
}

fn follows(sentence: &str, met: &Met) -> bool {
    let found = plain(sentence);
    let first = found.iter().find(|word| !LINKS.contains(&word.as_str()));
    let first = first.and_then(|word| word.split('\'').next());
    first.is_some_and(|word| PRONOUNS.contains(&word)) && !met.named(sentence)
}

fn heading(sentence: &str) -> bool {
    let sentence = sentence.trim();
    let marked = sentence.starts_with('#') || sentence.starts_with("**") && sentence.ends_with("**");
    let title = sentence.trim_matches(['*', '#', '_', ' ', ':']);
    let found = words(title);
    let small = |word: &str| word.chars().count() <= SMALL_WORD;
    let capital = |word: &str| word.starts_with(char::is_uppercase);
    let ends = title.ends_with(['.', '!', '?', '…']);
    let capitals = found.iter().filter(|word| capital(word.said)).count();
    let every = found.iter().all(|word| small(word.said) || capital(word.said));
    !ends && every && capitals >= if marked { 2 } else { LEAST_HEADING }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Shown {
    #[default]
    Nothing,
    Going,
    Broken,
}

impl Shown {
    const fn interrupted(self) -> Self {
        match self {
            Self::Nothing => Self::Nothing,
            Self::Going | Self::Broken => Self::Broken,
        }
    }
}

#[derive(Debug, Default)]
pub struct Thoughts {
    held: String,
    before: Vec<String>,
    shown: Shown,
    left_out: bool,
    over: bool,
}

impl Thoughts {
    pub const fn over(&self) -> bool {
        self.over
    }

    pub fn push(&mut self, piece: &str, unread: &Unread) -> String {
        if self.over {
            return String::new();
        }
        self.held.push_str(piece);
        let mut out = String::new();
        while let Some(end) = self.decided() {
            let rest = self.held.split_off(end);
            let sentence = std::mem::replace(&mut self.held, rest);
            out.push_str(&self.say(&sentence, unread));
        }
        out
    }

    pub fn pause(&mut self, unread: &Unread) -> String {
        let held = std::mem::take(&mut self.held);
        let said = self.say(&held, unread);
        self.shown = self.shown.interrupted();
        said
    }

    fn decided(&self) -> Option<usize> {
        let start = self.held.len() - self.held.trim_start().len();
        let rest = self.held.get(start..)?;
        let mut found = ENDS.as_ref().into_iter().flat_map(|ends| ends.find_iter(rest));
        let whole =
            found.find(|end| !end.as_str().starts_with('.') || !shortened(rest.get(..end.start()).unwrap_or(rest)));
        let sentence = whole.map(|end| start + end.as_str().trim_end().len() + end.start());
        sentence.or_else(|| {
            let long = utf16::utf16_len(rest) > LONGEST_SENTENCE;
            rest.rfind(char::is_whitespace)
                .filter(|_| long)
                .map(|space| start + space)
        })
    }

    fn say(&mut self, sentence: &str, unread: &Unread) -> String {
        if self.over || utf16::is_blank(sentence) {
            return String::new();
        }
        let past = unread.ahead.judge(&unread.met, &self.before, sentence);
        self.before.extend(plain(sentence));
        let extra = self.before.len().saturating_sub(RUN - 1);
        self.before.drain(..extra);
        let left_out = match past {
            Ok(()) => self.left_out && follows(sentence, &unread.met),
            Err(Past::Form(_)) => true,
            Err(Past::Stranger(_)) => !heading(sentence),
            Err(Past::Chapter(_) | Past::Words | Past::Name(_) | Past::Script(_) | Past::Unsure(_)) => {
                self.over = true;
                self.held.clear();
                return String::new();
            }
        };
        self.left_out = left_out;
        if left_out {
            if sentence.trim_end().contains('\n') {
                self.shown = self.shown.interrupted();
            }
            return String::new();
        }
        let words = sentence.trim_start();
        let said = match self.shown {
            Shown::Nothing => words.to_owned(),
            Shown::Broken => format!("\n\n{words}"),
            Shown::Going => sentence.to_owned(),
        };
        self.shown = Shown::Going;
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: &str = "Mara lit the lamp in the old tower. Jory waited by the river with the key.";
    const AHEAD: &str = "At dawn the traitor, Captain Osric, burned the bridge behind them all. Mara wept for Jory.";

    fn unread() -> Unread {
        Unread::new(&[READ], &[AHEAD], &["Who is waiting at Fennel Gate?"], Some(3))
    }

    fn told(pieces: &[&str], unread: &Unread) -> (String, bool) {
        let mut thoughts = Thoughts::default();
        let mut out: String = pieces.iter().map(|piece| thoughts.push(piece, unread)).collect();
        out += &thoughts.pause(unread);
        (out, thoughts.over())
    }

    #[test]
    fn thinking_about_what_was_read_is_passed_on_word_for_word() {
        let text = "Mara lit the lamp. Did Jory wait at Fennel Gate? I'll read chapter 3 and chapter two again.";
        assert_eq!(told(&[text], &unread()), (text.to_owned(), false));
        let letters: Vec<String> = text.chars().map(String::from).collect();
        let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
        assert_eq!(told(&letters, &unread()), (text.to_owned(), false));
    }

    #[test]
    fn a_name_from_further_on_ends_it_before_the_sentence_is_sent() {
        for sentence in [
            "But Osric did it.",
            "It was Osric's doing.",
            "Osric, then.",
            "OSRIC did it.",
        ] {
            let text = format!("Mara lit the lamp. {sentence} She never knew.");
            assert_eq!(
                told(&[&text], &unread()),
                ("Mara lit the lamp.".to_owned(), true),
                "{sentence}"
            );
        }
    }

    #[test]
    fn a_name_that_only_ever_opens_a_sentence_or_a_heading_counts_too() {
        let ahead = ["ISOLDE\n\nThe bell rang.", "Bram ran. Yet the bell rang on."];
        let unread = Unread::new(&[READ], &ahead, &[], Some(3));
        for name in ["Then Isolde came.", "Bram ran away."] {
            assert_eq!(told(&[name], &unread), (String::new(), true), "{name}");
        }
        assert_eq!(told(&["The bell."], &unread), ("The bell.".to_owned(), false));
    }

    #[test]
    fn a_later_chapter_ends_it() {
        for later in ["chapter 4", "Chapters 2-9", "chapter twelve", "capítulo 5", "Kapitel 8"] {
            let text = format!("Let me see. It turns in {later} of the book.");
            assert_eq!(told(&[&text], &unread()), ("Let me see.".to_owned(), true), "{later}");
        }
    }

    #[test]
    fn unread_words_end_it_even_across_two_sentences() {
        let quote = "Something burned the bridge behind them all.";
        assert_eq!(told(&[quote], &unread()), (String::new(), true));
        let split = "She burned the bridge. Behind them all lay ash.";
        assert_eq!(told(&[split], &unread()), ("She burned the bridge.".to_owned(), true));
    }

    #[test]
    fn a_known_name_in_a_new_form_is_left_out_or_ends_it() {
        let read = "Charlotte Lucas sat by Elizabeth. Mr. Collins bowed to Mrs. Bennet.";
        let unread = Unread::new(&[read], &["Mrs. Collins met them at the door."], &[], Some(3));
        for sentence in ["Mrs. Collins is glad.", "**Weighing Mrs. Collins's Choice**"] {
            let text = format!("Mr. Collins bowed. {sentence} Elizabeth sat.");
            assert_eq!(
                told(&[&text], &unread),
                ("Mr. Collins bowed.".to_owned(), true),
                "{sentence}"
            );
        }
        let text = "Mr. Collins bowed. Charlotte Collins is glad. She sat. Mrs. Bennet sat.";
        let left = "Mr. Collins bowed.\n\nMrs. Bennet sat.";
        let (shown, over) = told(&[text], &unread);
        assert_eq!((shown.replace("\n\n", " "), over), (left.replace("\n\n", " "), false));
    }

    #[test]
    fn half_a_sentence_waits() {
        let (unread, mut thoughts) = (unread(), Thoughts::default());
        assert_eq!(
            thoughts.push("Mara lit it. The one who did it was Os", &unread),
            "Mara lit it."
        );
        assert_eq!(thoughts.push("ric. More.", &unread), "");
        assert_eq!(thoughts.pause(&unread), "");
        assert!(thoughts.over());
    }

    #[test]
    fn a_new_block_starts_a_new_paragraph() {
        let (unread, mut thoughts) = (unread(), Thoughts::default());
        assert_eq!(thoughts.pause(&unread), "");
        assert_eq!(thoughts.push("Mara first", &unread), "");
        assert_eq!(thoughts.pause(&unread), "Mara first");
        assert_eq!(thoughts.push("Then Jory. ", &unread), "\n\nThen Jory.");
        assert_eq!(thoughts.push("And the key. ", &unread), " And the key.");
    }

    #[test]
    fn a_book_it_cannot_check_gets_nothing_and_a_finished_one_everything() {
        let text = "Osric burned the bridge in chapter 40.";
        assert_eq!(told(&[text], &Unread::unknown()), (String::new(), true));
        let finished = Unread::new(&[READ, AHEAD], &[], &[], Some(9));
        assert_eq!(told(&[text], &finished), (text.to_owned(), false));
        let uncased = Unread::new(&["灯がともった。"], &["橋が燃えた。"], &[], Some(1));
        assert_eq!(told(&["灯がともった。"], &uncased), (String::new(), true));
        let cyrillic = Unread::new(
            &["Мара зажгла лампу."],
            &["Потом капитан Озрик сжёг мост."],
            &[],
            Some(1),
        );
        assert_eq!(told(&["Ozric burned it."], &cyrillic), (String::new(), true));
        assert_eq!(
            told(&["Мара зажгла лампу."], &cyrillic),
            ("Мара зажгла лампу.".to_owned(), false)
        );
    }

    #[test]
    fn a_very_long_sentence_is_passed_on_in_parts() {
        let (unread, mut thoughts) = (unread(), Thoughts::default());
        let long = "lamp ".repeat(130);
        assert_ne!(thoughts.push(&long, &unread), "");
    }

    #[test]
    fn words_of_the_conversation_itself_cost_no_sentence() {
        let met = Met::new(&[READ], &["Title: The Ninth Stair"], Some(3)).setting_aside(&["Ada Winter", "Claude"]);
        let unread = Unread::of(Ahead::new(&[READ], &["Then Claude came. April wept."]), met);
        for text in [
            "The author, Ada Winter, wrote it in English.",
            "I read The Ninth Stair on a Thursday in May.",
        ] {
            assert_eq!(told(&[text], &unread), (text.to_owned(), false));
        }
        for text in ["I am Claude.", "Then April came."] {
            assert_eq!(told(&[text], &unread), (String::new(), true), "a name ahead: {text}");
        }
    }

    #[test]
    fn a_heading_is_judged_by_its_words() {
        for heading in [
            "**Weighing Duty Against the Lamp**",
            "## Tracing Loyalty",
            "Comparing Loyalty With Duty",
        ] {
            let text = format!("{heading}\nMara lit it.");
            assert_eq!(told(&[&text], &unread()), (text, false));
        }
        assert_eq!(
            told(&["**Weighing Osric's Motives**\n"], &unread()),
            (String::new(), true)
        );
        for sentence in [
            "Ask Saruman",
            "**It is Saruman's Doing.**",
            "**It sounds like Saruman**",
        ] {
            assert_eq!(told(&[sentence], &unread()), (String::new(), false), "{sentence}");
        }
    }

    #[test]
    fn what_is_said_about_a_stranger_goes_with_the_stranger() {
        let stranger = "It sounds like Saruman.";
        for (after, shown) in [
            ("He is her father.", ""),
            ("And he's her father.", ""),
            ("He is her father. They hid it for years.", ""),
            ("He is her father. The lamp is lit.", "The lamp is lit."),
            ("The river is near.", "The river is near."),
            ("She then asks Mara.", "She then asks Mara."),
        ] {
            let text = format!("{stranger} {after}");
            assert_eq!(told(&[&text], &unread()), (shown.to_owned(), false), "{after}");
        }
        assert_eq!(told(&["He waited."], &unread()).0, "He waited.");
    }
}
