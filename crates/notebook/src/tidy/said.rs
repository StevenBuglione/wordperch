use std::collections::HashSet;

use wordperch_core::utf16;

pub(crate) const LONGEST_NOTE: usize = 420;
pub(super) const LONGEST_STORY: usize = 1_800;
const LONGEST_TITLE: usize = 120;
const LONGEST_ASK: usize = 200;
const SENTENCES: usize = 4;
const SENTENCES_IN_A_PARAGRAPH: usize = 4;
const SENTENCES_KEPT_TOGETHER: usize = 3;
const WORDS_IN_A_QUOTE: usize = 3;
const RETELLINGS: [&str; 12] = [
    "you asked",
    "you also asked",
    "you then asked",
    "you wondered",
    "you also wondered",
    "you wonder",
    "preguntaste",
    "tambi\u{e9}n preguntaste",
    "te preguntaste",
    "tambi\u{e9}n te preguntaste",
    "te preguntas",
    "tambi\u{e9}n te preguntas",
];

fn ends(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '\u{3002}' | '\u{ff01}' | '\u{ff1f}')
}

fn asks(c: char) -> bool {
    matches!(c, '?' | '\u{ff1f}' | '\u{61f}' | '\u{37e}')
}

fn closes(word: &str) -> bool {
    let word = word.trim_end_matches(['"', '\'', ')', '\u{201d}', '\u{2019}']);
    word.ends_with(ends) && word.chars().filter(|c| c.is_alphanumeric()).count() > 2
}

fn sentences(text: &str) -> usize {
    text.split_whitespace().filter(|word| closes(word)).count().max(1)
}

pub(super) fn most_notes(scraps: usize) -> usize {
    (4 + scraps / 5).min(8)
}

pub(crate) fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn paragraphs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for paragraph in text.lines().map(line).filter(|line| !line.is_empty()) {
        if sentences(&paragraph) <= SENTENCES_IN_A_PARAGRAPH {
            out.push(paragraph);
            continue;
        }
        let (mut words, mut closed) = (Vec::new(), 0);
        for word in paragraph.split(' ') {
            words.push(word);
            closed += usize::from(closes(word));
            if closed == SENTENCES_KEPT_TOGETHER {
                out.push(words.join(" "));
                (words, closed) = (Vec::new(), 0);
            }
        }
        if !words.is_empty() {
            out.push(words.join(" "));
        }
    }
    out.join("\n\n")
}

pub(crate) fn quoted(text: &str) -> impl Iterator<Item = &str> {
    let marks = text.split(['"', '\u{201c}', '\u{201d}']).skip(1).step_by(2);
    marks.filter(|quote| quote.split_whitespace().count() >= WORDS_IN_A_QUOTE)
}

pub(super) fn asks_something(text: &str) -> bool {
    text.trim().ends_with(asks)
}

pub(super) fn shared_words(one: &str, other: &str) -> usize {
    let words = |text: &str| -> HashSet<String> {
        let words = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    words(one).intersection(&words(other)).count()
}

fn retells_a_question(sentence: &str) -> bool {
    let sentence = sentence.to_lowercase();
    RETELLINGS.iter().any(|start| {
        let rest = sentence.strip_prefix(start);
        rest.is_some_and(|rest| rest.starts_with(|c: char| !c.is_alphanumeric()))
    })
}

pub(super) fn without_a_retold_question(text: &str) -> Option<String> {
    let (mut sentences, mut words) = (Vec::new(), Vec::new());
    for word in text.split_whitespace() {
        words.push(word);
        if closes(word) {
            sentences.push(words.join(" "));
            words.clear();
        }
    }
    sentences.push(words.join(" "));
    let told = sentences.len();
    sentences.retain(|sentence| !retells_a_question(sentence));
    (sentences.len() < told).then(|| line(&sentences.join(" ")))
}

fn listed(text: &str) -> bool {
    let text = text.trim_start();
    ["- ", "* ", "\u{2022}", "# ", "1. ", "1) "]
        .iter()
        .any(|mark| text.starts_with(mark))
}

pub(crate) fn one_idea(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && !text.contains('\n')
        && !listed(text)
        && utf16::utf16_len(text) <= LONGEST_NOTE
        && sentences(text) <= SENTENCES
}

pub(crate) fn question(text: &str) -> bool {
    one_idea(text) && text.trim().ends_with(asks)
}

pub(super) fn short_question(text: &str) -> bool {
    question(text) && utf16::utf16_len(text) <= LONGEST_ASK && text.chars().filter(|c| asks(*c)).count() == 1
}

pub(crate) fn title(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && !text.contains('\n') && utf16::utf16_len(text) <= LONGEST_TITLE
}

pub(super) fn story(text: &str) -> bool {
    utf16::utf16_len(text) <= LONGEST_STORY && !listed(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_one_idea_and_not_a_list_an_essay_or_nothing() {
        assert!(one_idea(
            "Mara keeps the lamp lit for Mr. Lind. She isn't sure he will come."
        ));
        let essay = "It rained again. ".repeat(6);
        let long = "a".repeat(LONGEST_NOTE + 1);
        for text in [
            "",
            "  ",
            "- one\n- two",
            "- one",
            "One.\nTwo.",
            essay.as_str(),
            long.as_str(),
        ] {
            assert!(!one_idea(text), "{text}");
        }
    }

    #[test]
    fn a_story_is_read_in_short_paragraphs_however_it_was_sent() {
        let told = "Mara lit the lamp. She waited for Mr. Lind. ";
        assert_eq!(paragraphs(&format!("{told}\n\n{told}")).split("\n\n").count(), 2);
        let wall = told.repeat(4);
        let broken = paragraphs(&wall);
        assert_eq!(broken.split("\n\n").count(), 3);
        assert_eq!(line(&broken), line(&wall));
    }

    #[test]
    fn a_few_scraps_make_a_few_notes_and_many_make_no_more_than_eight() {
        assert_eq!([1, 4, 11, 26, 400].map(most_notes), [4, 4, 6, 8, 8]);
    }

    #[test]
    fn words_in_double_quotes_are_somebodys_and_a_single_word_is_not() {
        let text = "You wrote \"he made it all up\" beside the word \u{201c}ink\u{201d}.";
        assert_eq!(quoted(text).collect::<Vec<_>>(), ["he made it all up"]);
    }

    #[test]
    fn only_the_sentence_that_retells_a_question_is_taken_out() {
        let text = "You wrote \"So brave.\" when Pell spoke. You also asked why she gives it to him.";
        let left = without_a_retold_question(text);
        assert_eq!(left.as_deref(), Some("You wrote \"So brave.\" when Pell spoke."));
        let whole = without_a_retold_question("You asked whether Ines goes back, and marked her at the slip.");
        assert_eq!(whole.as_deref(), Some(""));
        assert_eq!(
            without_a_retold_question("Ines asks about cellars. You see it work."),
            None
        );
    }

    #[test]
    fn a_question_asks_and_a_short_one_asks_once() {
        assert!(question("Who lit the lamp?") && short_question("Who lit the lamp?"));
        assert!(!question("Someone lit the lamp."));
        assert!(!short_question("Who lit it? And why?"));
    }
}
