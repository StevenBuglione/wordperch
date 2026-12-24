use wordperch_core::utf16;

pub(crate) const LONGEST_NOTE: usize = 420;
pub(super) const LONGEST_STORY: usize = 1_800;
const LONGEST_TITLE: usize = 120;
const LONGEST_ASK: usize = 200;
const SENTENCES: usize = 4;

fn ends(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '\u{3002}' | '\u{ff01}' | '\u{ff1f}')
}

fn asks(c: char) -> bool {
    matches!(c, '?' | '\u{ff1f}' | '\u{61f}' | '\u{37e}')
}

fn sentences(text: &str) -> usize {
    let words: Vec<&str> = text.split_whitespace().collect();
    let closes = |word: &&str| {
        let word = word.trim_end_matches(['"', '\'', ')', '\u{201d}', '\u{2019}']);
        word.ends_with(ends) && word.chars().filter(|c| c.is_alphanumeric()).count() > 2
    };
    words.iter().filter(|word| closes(word)).count().max(1)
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
    fn a_question_asks_and_a_short_one_asks_once() {
        assert!(question("Who lit the lamp?") && short_question("Who lit the lamp?"));
        assert!(!question("Someone lit the lamp."));
        assert!(!short_question("Who lit it? And why?"));
    }
}
