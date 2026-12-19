use unicode_general_category::{GeneralCategory as G, get_general_category};

pub(crate) fn letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

pub(crate) fn number(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::DecimalNumber | G::LetterNumber | G::OtherNumber
    )
}

pub(crate) fn char_letter(c: char) -> bool {
    c.len_utf16() == 1 && letter(c)
}

pub(crate) fn char_letter_or_digit(c: char) -> bool {
    c.len_utf16() == 1 && (letter(c) || get_general_category(c) == G::DecimalNumber)
}

pub(crate) const fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

pub(crate) fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if java_space(c) {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}
