//! Java's character classes, for the text rules the export copies: `\p{L}` and `\p{N}` in a regular expression, and
//! `Char.isLetter()`, `Char.isLetterOrDigit()` on one UTF-16 unit.

use unicode_general_category::{GeneralCategory as G, get_general_category};

/// `\p{L}`: any letter.
pub(crate) fn letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

/// `\p{N}`: any number.
pub(crate) fn number(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::DecimalNumber | G::LetterNumber | G::OtherNumber
    )
}

/// Kotlin's `Char.isLetter()`: a letter in the Basic Multilingual Plane. A character outside it is two UTF-16 units,
/// neither of which is a letter.
pub(crate) fn char_letter(c: char) -> bool {
    c.len_utf16() == 1 && letter(c)
}

/// Kotlin's `Char.isLetterOrDigit()`: a letter or a decimal digit in the Basic Multilingual Plane.
pub(crate) fn char_letter_or_digit(c: char) -> bool {
    c.len_utf16() == 1 && (letter(c) || get_general_category(c) == G::DecimalNumber)
}

/// Java's `\s`: ASCII whitespace only.
pub(crate) const fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// `replace(Regex("\\s+"), " ")`.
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
