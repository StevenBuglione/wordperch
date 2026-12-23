use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16;

const RUN: usize = 6;
const LONGEST_SENTENCE: usize = 600;

static CHAPTER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:chapters?|ch\.|cap[ií]tulos?|chapitres?|kapitels?|capitol[oi])\s+([0-9]{1,4}|[a-z]+)(?:\s*(?:-|–|to|and)\s*([0-9]{1,4}))?")
        .ok()
});
static ENDS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"[.!?…。！？]+["'”’»)\]*_]*\s|\n"#).ok());

const NUMBERS: [&str; 20] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

#[derive(Debug, Clone, Default)]
pub struct Unread {
    names: HashSet<String>,
    runs: HashSet<u64>,
    up_to: i32,
    latin: bool,
    unknowable: bool,
    finished: bool,
}

fn joins(c: char) -> bool {
    matches!(c, '\'' | '’')
}

fn bare(word: &str) -> &str {
    let word = word.trim_matches(joins);
    word.strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    let pieces = text.split(|c: char| !c.is_alphanumeric() && !joins(c));
    pieces.map(bare).filter(|word| !word.is_empty())
}

fn titled(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters.flat_map(char::to_lowercase)).collect()
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    words(text).flat_map(|word| word.split(joins))
}

fn name(word: &str) -> Option<String> {
    let capital = word.starts_with(char::is_uppercase) && word.chars().count() > 1;
    capital.then(|| titled(word))
}

fn lowered(text: &str) -> Vec<String> {
    words(text).map(str::to_lowercase).collect()
}

fn run(words: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

fn runs(text: &str) -> HashSet<u64> {
    lowered(text).windows(RUN).map(run).collect()
}

fn letters(text: &str) -> (usize, usize, usize) {
    text.chars()
        .filter(|c| c.is_alphabetic())
        .fold((0, 0, 0), |(all, cased, latin), c| {
            (
                all + 1,
                cased + usize::from(c.is_lowercase() || c.is_uppercase()),
                latin + usize::from(c < '\u{250}'),
            )
        })
}

impl Unread {
    pub fn new(read: &[&str], ahead: &[&str], said: &[&str], up_to: Option<i32>) -> Self {
        let known = || read.iter().chain(said);
        let (mut all, mut cased, mut latin) = (0, 0, 0);
        for text in ahead {
            let (more, with_case, with_latin) = letters(text);
            all += more;
            cased += with_case;
            latin += with_latin;
        }
        let mut names: HashSet<String> = ahead.iter().flat_map(|text| parts(text)).filter_map(name).collect();
        for word in known().flat_map(|text| parts(text)) {
            names.remove(&titled(word));
        }
        for word in ahead.iter().flat_map(|text| parts(text)) {
            if word.starts_with(char::is_lowercase) {
                names.remove(&titled(word));
            }
        }
        let mut kept: HashSet<u64> = ahead.iter().flat_map(|text| runs(text)).collect();
        for text in known() {
            for known in runs(text) {
                kept.remove(&known);
            }
        }
        Self {
            names,
            runs: kept,
            up_to: up_to.unwrap_or(0),
            latin: latin * 2 > all,
            unknowable: cased * 2 < all,
            finished: all == 0 && !read.is_empty(),
        }
    }

    pub fn unknown() -> Self {
        Self {
            unknowable: true,
            ..Self::default()
        }
    }

    fn later(&self, sentence: &str) -> bool {
        let Some(chapter) = CHAPTER.as_ref() else { return true };
        chapter.captures_iter(sentence).any(|found| {
            let number = |group: usize| {
                let told = found.get(group)?.as_str().to_lowercase();
                let named = || NUMBERS.iter().position(|name| *name == told).map(|at| at + 1);
                let number = told.parse::<usize>().ok().or_else(named)?;
                i32::try_from(number).ok()
            };
            [number(1), number(2)].into_iter().flatten().any(|at| at > self.up_to)
        })
    }

    fn tells(&self, before: &[String], sentence: &str) -> bool {
        if self.finished {
            return false;
        }
        let (all, _, latin) = letters(sentence);
        if self.unknowable || self.later(sentence) || all > 0 && (latin * 2 > all) != self.latin {
            return true;
        }
        let mut said = before.to_vec();
        said.extend(lowered(sentence));
        let met = |word: &str| name(word).is_none_or(|name| !self.names.contains(&name));
        !parts(sentence).all(met) || said.windows(RUN).any(|words| self.runs.contains(&run(words)))
    }
}

#[derive(Debug, Default)]
pub struct Thoughts {
    held: String,
    before: Vec<String>,
    begun: bool,
    broken: bool,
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
        self.broken = self.begun;
        said
    }

    fn decided(&self) -> Option<usize> {
        let start = self.held.len() - self.held.trim_start().len();
        let rest = self.held.get(start..)?;
        let found = ENDS.as_ref().and_then(|ends| ends.find(rest));
        let sentence = found.map(|end| start + end.as_str().trim_end().len() + end.start());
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
        if unread.tells(&self.before, sentence) {
            self.over = true;
            self.held.clear();
            return String::new();
        }
        self.before.extend(lowered(sentence));
        let extra = self.before.len().saturating_sub(RUN - 1);
        self.before.drain(..extra);
        let words = sentence.trim_start();
        let said = match (self.begun, self.broken) {
            (false, _) => words.to_owned(),
            (true, true) => format!("\n\n{words}"),
            (true, false) => sentence.to_owned(),
        };
        (self.begun, self.broken) = (true, false);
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
}
