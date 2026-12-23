use std::collections::HashSet;

const RUN: usize = 8;
const SHORTEST_NAME: usize = 3;
const NAMES_IN_A_HUNDRED: usize = 15;
const ENOUGH_WORDS: usize = 200;

#[derive(Default)]
struct Told {
    names: HashSet<String>,
    lower: HashSet<String>,
    inside: usize,
    raised: usize,
}

fn ends_a_sentence(c: char) -> bool {
    matches!(
        c,
        '.' | '!' | '?' | ':' | '\n' | '"' | '(' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{ab}' | '\u{2014}' | '*'
    )
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

impl Told {
    fn hear(&mut self, text: &str) {
        let (mut fresh, mut word) = (true, String::new());
        for c in text.chars().chain(['\n']) {
            if c.is_alphanumeric() {
                word.push(c);
                continue;
            }
            if !word.is_empty() {
                self.word(&word, fresh);
                word.clear();
                fresh = false;
            }
            fresh |= ends_a_sentence(c);
        }
    }

    fn word(&mut self, word: &str, fresh: bool) {
        let raised = word.chars().next().is_some_and(char::is_uppercase);
        if !raised {
            self.lower.insert(word.to_owned());
        } else if !fresh {
            self.names.insert(word.to_lowercase());
        }
        if !fresh {
            self.inside += 1;
            self.raised += usize::from(raised);
        }
    }

    const fn raises_every_noun(&self) -> bool {
        self.inside >= ENOUGH_WORDS && self.raised * 100 > self.inside * NAMES_IN_A_HUNDRED
    }
}

pub(super) struct Ahead {
    unread: String,
    known: String,
    known_words: HashSet<String>,
    names: HashSet<String>,
}

fn run(words: &[String]) -> String {
    format!(" {} ", words.join(" "))
}

fn lowered(text: &str) -> Vec<String> {
    words(text).map(str::to_lowercase).collect()
}

impl Ahead {
    pub(super) fn new<'a>(unread: &str, known: impl Iterator<Item = &'a str>) -> Self {
        let mut told = Told::default();
        told.hear(unread);
        let names = if told.raises_every_noun() {
            HashSet::new()
        } else {
            told.names.difference(&told.lower).cloned().collect()
        };
        let known: Vec<String> = known.flat_map(lowered).collect();
        Self {
            unread: run(&lowered(unread)),
            known: run(&known),
            known_words: known.into_iter().collect(),
            names,
        }
    }

    pub(super) fn told(&self, text: &str) -> bool {
        let named = words(text)
            .filter(|word| word.chars().next().is_some_and(char::is_uppercase))
            .filter(|word| word.chars().count() >= SHORTEST_NAME)
            .map(str::to_lowercase)
            .any(|word| self.names.contains(&word) && !self.known_words.contains(&word));
        named || self.copied(text)
    }

    fn copied(&self, text: &str) -> bool {
        lowered(text)
            .windows(RUN)
            .map(run)
            .any(|run| self.unread.contains(&run) && !self.known.contains(&run))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: &str = "Mara lit the lamp and waited for the boat.";

    #[test]
    fn a_name_the_book_has_not_said_yet_is_told_ahead() {
        let ahead = Ahead::new(
            "Then the stranger, Ilse Brandt, stole it. She ran, said Mara.",
            [READ].into_iter(),
        );
        assert!(ahead.told("Ilse will take the lamp."));
        assert!(ahead.told("The thief is called Brandt."));
        assert!(!ahead.told("Mara waits. She keeps the lamp lit. Stranger things may come."));
    }

    #[test]
    fn eight_words_in_a_row_from_unread_text_are_told_ahead() {
        let unread = "in the end the lamp was never lit again by anyone. The boat waited for the lamp and Mara lit it.";
        let ahead = Ahead::new(unread, [READ].into_iter());
        assert!(ahead.told("It seems the lamp was never lit again by anyone here."));
        assert!(!ahead.told("The lamp was never lit."));
    }

    #[test]
    fn a_language_that_raises_every_noun_is_judged_by_its_runs_alone() {
        let unread =
            "dann nahm der Mann die Lampe und ging in das Haus mit dem Garten und der Freundschaft. ".repeat(20);
        let ahead = Ahead::new(&unread, ["Mara wartet auf das Boot."].into_iter());
        assert!(!ahead.told("Es geht um Freundschaft."));
        assert!(ahead.told("Er nahm der Mann die Lampe und ging in das Haus."));
    }
}
