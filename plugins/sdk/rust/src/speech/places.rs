#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) from_ms: u32,
    pub(crate) to_ms: u32,
}

const fn is_written_without_spaces(letter: char) -> bool {
    matches!(
        letter,
        '\u{0E00}'..='\u{0EFF}'
            | '\u{1000}'..='\u{109F}'
            | '\u{1780}'..='\u{17FF}'
            | '\u{2E80}'..='\u{31FF}'
            | '\u{3400}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{3FFFF}'
    )
}

pub(crate) fn index(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

pub(crate) fn cuts_a_word(text: &[char], at: usize) -> bool {
    let joins = |letter: &char| letter.is_alphanumeric() && !is_written_without_spaces(*letter);
    let before = at.checked_sub(1).and_then(|before| text.get(before));
    before.is_some_and(joins) && text.get(at).is_some_and(joins)
}

pub(crate) fn can_follow(text: &[char], last: Option<Place>, word: Place) -> bool {
    let (end, from) = last.map_or((0, 0), |last| (last.end, last.from_ms));
    let (starts, ends) = (index(word.start), index(word.end));
    let ordered = word.start >= end && word.end > word.start && word.from_ms >= from && word.to_ms >= word.from_ms;
    let letters = text.get(starts..ends);
    ordered
        && letters.is_some_and(|word| word.iter().any(|letter| letter.is_alphanumeric()))
        && !cuts_a_word(text, starts)
        && !cuts_a_word(text, ends)
}
