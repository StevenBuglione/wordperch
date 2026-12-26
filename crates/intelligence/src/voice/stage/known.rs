use std::collections::HashSet;

use super::book::{Book, Excerpt, Named};
use super::words::{Said, Word};

const QUOTED: usize = 6;
const LEAST_LETTERS: usize = 20;
const APART: usize = 60;
const MOST: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Subject {
    Quote(Excerpt),
    Names(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) subject: Subject,
    pub(super) at: usize,
    pub(super) sound: usize,
}

#[derive(Debug, Default)]
pub(super) struct Known {
    next: usize,
    quoted: usize,
    quoting: Option<(usize, usize)>,
    quotes: HashSet<(String, i32)>,
    names: Vec<String>,
    changed: Option<usize>,
    told: usize,
}

fn long_enough(run: &[Word]) -> bool {
    run.iter().map(|word| word.plain.chars().count()).sum::<usize>() >= LEAST_LETTERS
}

impl Known {
    fn quote(&mut self, book: &Book, said: &[Word]) -> Vec<Found> {
        let mut found = Vec::new();
        for (at, run) in said.windows(QUOTED).enumerate().skip(self.quoted) {
            self.quoted = at + 1;
            let Some(excerpt) = Some(run).filter(|run| long_enough(run)).and_then(|run| book.find(run)) else {
                continue;
            };
            let (Some(first), Some(last)) = (run.first(), run.last()) else {
                continue;
            };
            let goes_on = self.quoting == at.checked_sub(1).map(|before| (before, excerpt.passage));
            self.quoting = Some((at, excerpt.passage));
            if !goes_on && self.told < MOST && self.quotes.insert((excerpt.href.clone(), excerpt.start)) {
                self.told += 1;
                found.push(Found {
                    subject: Subject::Quote(excerpt),
                    at: first.at,
                    sound: last.sound,
                });
            }
        }
        found
    }

    fn name(&mut self, name: &str, word: &Word) -> Option<Found> {
        let settled = self.names.len() < 2 || self.changed.is_none_or(|at| word.at.saturating_sub(at) >= APART);
        if self.told >= MOST || !settled || self.names.iter().any(|known| known == name) {
            return None;
        }
        self.names = self
            .names
            .last()
            .cloned()
            .into_iter()
            .chain([name.to_owned()])
            .collect();
        self.changed = Some(word.at);
        self.told += 1;
        Some(Found {
            subject: Subject::Names(self.names.clone()),
            at: word.at,
            sound: word.sound,
        })
    }

    pub(super) fn hear(&mut self, book: &Book, said: &Said, last: bool) -> Vec<Found> {
        let mut found = self.quote(book, &said.words);
        while let Some(rest) = said.words.get(self.next..)
            && let Some(word) = rest.first()
        {
            let passed = match book.named(rest, last) {
                Named::Unfinished => break,
                Named::Nothing => 1,
                Named::Name { name, words } => {
                    found.extend(self.name(name, word));
                    words
                }
            };
            self.next += passed;
        }
        found.sort_by_key(|one| one.at);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::book::tests::{book, with};
    use super::*;

    fn told(found: Vec<Found>) -> Vec<(String, usize)> {
        let named = |subject| match subject {
            Subject::Quote(quote) => format!("quote {}", quote.chapter),
            Subject::Names(names) => names.join(" and "),
        };
        found.into_iter().map(|one| (named(one.subject), one.at)).collect()
    }

    fn hear(pieces: &[&str], whole: &str) -> Vec<(String, usize)> {
        heard(&book(), pieces, whole)
    }

    fn heard(book: &Book, pieces: &[&str], whole: &str) -> Vec<(String, usize)> {
        let (mut known, mut said) = (Known::default(), Said::default());
        let mut found = Vec::new();
        for piece in pieces {
            said.hear(piece, false);
            found.extend(known.hear(book, &said, false));
        }
        said.hear(whole, true);
        found.extend(known.hear(book, &said, true));
        told(found)
    }

    fn subjects(whole: &str) -> Vec<String> {
        hear(&[], whole).into_iter().map(|(subject, _)| subject).collect()
    }

    #[test]
    fn a_name_is_shown_once_it_is_whole_and_only_once() {
        let whole = "It was Jory's idea. He had hidden it for years before anyone thought to ask. Jory again.";
        let once = [("Jory".to_owned(), 7)];
        assert_eq!(hear(&["It was Jo", "ry's idea."], whole), once);
        assert_eq!(hear(&[], whole), once, "from a late transcript");
    }

    #[test]
    fn a_second_name_joins_the_first() {
        assert_eq!(subjects("Jory and Mara talk."), ["Jory", "Jory and Mara"]);
    }

    #[test]
    fn words_from_the_book_show_the_passage() {
        let found = hear(
            &["As it says, the tide was loud at"],
            "As it says, the tide was loud at Saltmere, and more.",
        );
        assert_eq!(found, [("quote 2".to_owned(), 12)]);
        assert_eq!(subjects("he said to her that it was"), Vec::<String>::new());
    }

    #[test]
    fn one_long_quote_from_a_long_paragraph_is_shown_once() {
        let sentence = "He hid the lamp under the narrow stair and told nobody where it was";
        let long = format!("{}{sentence}. {}", "Rain fell. ".repeat(40), "Wind rose. ".repeat(40));
        let book = with(&[&long]);
        let whole = format!("It says {sentence}.");
        assert_eq!(heard(&book, &[], &whole).len(), 1);
        let pieces: Vec<&str> = whole.split_inclusive(' ').collect();
        assert_eq!(heard(&book, &pieces, &whole).len(), 1);
    }

    #[test]
    fn a_whole_name_at_the_end_of_a_piece_is_known_at_once() {
        let gates: Vec<String> = (1..9)
            .map(|n| format!("Gate {n} was shut to Jory Vale. Jory Vale sat by the ferry bell."))
            .collect();
        let book = with(&[&gates.join("\n\n")]);
        let (mut known, mut said) = (Known::default(), Said::default());
        said.hear("Let me look at Jory Vale. ", false);
        assert_eq!(
            told(known.hear(&book, &said, false)),
            [("Jory Vale".to_owned(), 15)],
            "{:?}",
            book.names()
        );
    }

    #[test]
    fn unknown_and_ordinary_words_show_nothing() {
        assert_eq!(
            subjects("Corin may know, said the jory of the court."),
            Vec::<String>::new()
        );
    }
}
