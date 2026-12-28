use unicode_general_category::{GeneralCategory as G, get_general_category};
use unicode_normalization::{UnicodeNormalization as _, char::decompose_canonical};

fn mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::NonspacingMark | G::SpacingMark | G::EnclosingMark
    )
}

fn letter_or_number(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
            | G::LetterNumber
            | G::OtherNumber
    )
}

pub fn plain(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let bare: String = text.nfkc().collect::<String>().nfd().filter(|&c| !mark(c)).collect();
    bare.to_lowercase()
}

pub fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|c| !matches!(c, '\'' | '\u{2019}' | '`')) {
        if letter_or_number(c) {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

const fn latin(c: char) -> Option<&'static str> {
    Some(match c {
        'ø' => "o",
        'ł' => "l",
        'đ' | 'ð' => "d",
        'ħ' => "h",
        'ı' => "i",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        _ => return None,
    })
}

pub(super) const fn is_plain_letter(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || (matches!(c, '\u{C0}'..='\u{17F}') && !matches!(c, '×' | '÷' | 'Ĳ' | 'ĳ' | 'Ŀ' | 'ŀ' | 'ŉ' | 'ſ'))
}

fn push_letter(out: &mut String, letter: char) {
    if letter.is_ascii() {
        out.push(letter.to_ascii_lowercase());
        return;
    }
    let mut bare = letter;
    decompose_canonical(letter, |part| {
        if part.is_ascii() {
            bare = part;
        }
    });
    for lower in bare.to_lowercase() {
        match latin(lower) {
            Some(letters) => out.push_str(letters),
            None => out.push(lower),
        }
    }
}

pub(super) fn push_plain(out: &mut String, text: &str) {
    let from = out.len();
    for c in text.chars() {
        if is_plain_letter(c) {
            push_letter(out, c);
        } else if !matches!(c, '\'' | '`') && out.len() > from && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if out.len() > from && out.ends_with(' ') {
        out.pop();
    }
}

fn fold_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    let mut apart = false;
    for letter in text.bytes() {
        if letter.is_ascii_alphanumeric() {
            if apart && !out.is_empty() {
                out.push(' ');
            }
            apart = false;
            out.push(char::from(letter.to_ascii_lowercase()));
        } else if !matches!(letter, b'\'' | b'`') {
            apart = true;
        }
    }
    if out.is_empty() { text.trim().to_owned() } else { out }
}

pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return fold_ascii(text);
    }
    if text.chars().all(|c| c.is_ascii() || is_plain_letter(c)) {
        let mut out = String::with_capacity(text.len());
        push_plain(&mut out, text);
        return if out.is_empty() { text.trim().to_owned() } else { out };
    }
    fold_fully(text)
}

pub(super) fn fold_fully(text: &str) -> String {
    let mut folded = spaced(&plain(text));
    if !folded.is_ascii() {
        let mut out = String::with_capacity(folded.len());
        for c in folded.chars() {
            match latin(c) {
                Some(letters) => out.push_str(letters),
                None => out.push(c),
            }
        }
        folded = out;
    }
    if folded.is_empty() {
        text.trim().to_owned()
    } else {
        folded
    }
}
