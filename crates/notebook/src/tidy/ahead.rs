use std::collections::HashSet;

const RUN: usize = 8;
const SHORTEST_NAME: usize = 3;
const NAMES_IN_A_HUNDRED: usize = 15;
const ENOUGH_NOUNS: usize = 20;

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

    fn raises_every_noun(&self) -> bool {
        self.names.len() >= ENOUGH_NOUNS && self.raised * 100 > self.inside * NAMES_IN_A_HUNDRED
    }
}

pub(crate) struct Ahead {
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
    pub(crate) fn new<'a>(unread: &str, known: impl Iterator<Item = &'a str>) -> Self {
        let known: Vec<&str> = known.collect();
        let (mut told, mut whole) = (Told::default(), Told::default());
        told.hear(unread);
        known.iter().copied().chain([unread]).for_each(|text| whole.hear(text));
        let names = if whole.raises_every_noun() {
            HashSet::new()
        } else {
            told.names.difference(&told.lower).cloned().collect()
        };
        let known: Vec<String> = known.into_iter().flat_map(lowered).collect();
        Self {
            unread: run(&lowered(unread)),
            known: run(&known),
            known_words: known.into_iter().collect(),
            names,
        }
    }

    pub(crate) fn told(&self, text: &str) -> bool {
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
    fn a_text_that_says_few_names_often_still_keeps_them_to_itself() {
        let unread = "today Mara lost the lantern to Corvane. ".repeat(80);
        let read = "today Jory Vale rang the bell for Mara. ".repeat(80);
        assert!(Ahead::new(&unread, [read.as_str()].into_iter()).told("Corvane will take it."));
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
        let read = "Mara wartet auf das Boot. Jeden Abend stellt sie die Lampe in das Fenster, legt das Brot auf den \
            Tisch und hört den Wind im Schornstein. Der Nachbar bringt Holz, die Tante eine Decke und der Junge aus dem \
            Dorf einen Brief. In dem Brief steht nichts von der Reise, nur ein Gruß und ein Wort über das Wetter. Sie \
            faltet das Papier, nimmt den Schlüssel vom Haken und geht über die Brücke zum Hafen.";
        let unread = "dann nahm der Mann die Lampe und ging in das Haus mit dem Garten und der Freundschaft.";
        let ahead = Ahead::new(unread, [read].into_iter());
        assert!(!ahead.told("Es geht um Freundschaft."));
        assert!(ahead.told("Er nahm der Mann die Lampe und ging in das Haus."));
    }
}
