use sha2::{Digest as _, Sha256};
use std::sync::LazyLock;

use unicode_general_category::{GeneralCategory as G, get_general_category};
use unicode_normalization::UnicodeNormalization as _;
use wordperch_core::utf16;

#[must_use]
pub fn person_id(name: &str) -> String {
    crate::blocks::hex(&Sha256::digest(name.as_bytes()))
}

#[must_use]
pub fn isbn13(raw: Option<&str>) -> Option<String> {
    let s: Vec<char> = raw?
        .chars()
        .filter(|&c| is_digit(c) || c == 'X' || c == 'x')
        .map(|c| if c == 'x' { 'X' } else { c })
        .collect();
    match s.len() {
        10 => from_isbn10(&s),
        13 => {
            let (head, _) = s.split_at_checked(3)?;
            let (last, body) = s.split_last()?;
            let prefixed = head == ['9', '7', '8'] || head == ['9', '7', '9'];
            let valid = s.iter().all(|&c| is_digit(c)) && prefixed && digit_value(*last) == check13(body);
            valid.then(|| s.iter().collect())
        }
        _ => None,
    }
}

fn from_isbn10(s: &[char]) -> Option<String> {
    let nine = s.get(..9)?;
    if !nine.iter().all(|&c| is_digit(c)) {
        return None;
    }
    let mut sum = 0;
    for (weight, &c) in (1..=10).rev().zip(s) {
        sum += weight * if c == 'X' { 10 } else { digit_value(c)? };
    }
    if sum % 11 != 0 {
        return None;
    }
    let body: Vec<char> = "978".chars().chain(nine.iter().copied()).collect();
    let check = check13(&body)?;
    Some(body.iter().collect::<String>() + &check.to_string())
}

fn is_digit(c: char) -> bool {
    c.len_utf16() == 1 && get_general_category(c) == G::DecimalNumber
}

fn digit_value(c: char) -> Option<u32> {
    if !is_digit(c) {
        return None;
    }
    let mut zero = u32::from(c);
    while u32::from(c) - zero < 9
        && char::from_u32(zero - 1).is_some_and(|p| get_general_category(p) == G::DecimalNumber)
    {
        zero -= 1;
    }
    Some(u32::from(c) - zero)
}

fn check13(body: &[char]) -> Option<u32> {
    let mut sum = 0;
    for (i, &c) in body.iter().enumerate() {
        sum += digit_value(c)? * if i % 2 == 0 { 1 } else { 3 };
    }
    Some((10 - sum % 10) % 10)
}

fn letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

fn number(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::DecimalNumber | G::LetterNumber | G::OtherNumber
    )
}

fn mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::NonspacingMark | G::SpacingMark | G::EnclosingMark
    )
}

fn word(c: char) -> bool {
    c == '_' || letter(c) || get_general_category(c) == G::DecimalNumber
}

static FORMAT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\[(](?:epub|pdf|cbz|cbr|cb7|mobi|azw3?|kepub|txt|audiobook|ebook|e-book)[\])]")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

fn without_and(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let before = i.checked_sub(1).and_then(|at| chars.get(at)).is_none_or(|&b| !word(b));
        let after = chars.get(i + 3).is_none_or(|&c| !word(c));
        if before && after && chars.get(i..).is_some_and(|rest| rest.starts_with(&['a', 'n', 'd'])) {
            out.push(' ');
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[must_use]
pub fn title_key(title: &str) -> String {
    let plain: String = title.nfkc().collect::<String>().nfd().filter(|&c| !mark(c)).collect();
    let plain = plain.to_lowercase();
    let plain = FORMAT.replace_all(&plain, " ").replace('&', " ");
    let plain: String = without_and(&plain)
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}' | '`'))
        .collect();
    let mut spaced = String::with_capacity(plain.len());
    let mut gap = false;
    for c in plain.chars() {
        if letter(c) || number(c) {
            spaced.push(c);
            gap = false;
        } else if !gap {
            spaced.push(' ');
            gap = true;
        }
    }
    let plain = utf16::trim(&spaced);
    let plain = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| plain.strip_prefix(article))
        .unwrap_or(plain);
    collapse_spaces(plain)
}

#[must_use]
pub const fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn collapse_spaces(text: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbns_are_read_and_checked() {
        assert_eq!(isbn13(Some("0-306-40615-2")).as_deref(), Some("9780306406157"));
        assert_eq!(isbn13(Some("978-0-306-40615-7")).as_deref(), Some("9780306406157"));
        assert_eq!(isbn13(Some("978-0-306-40615-8")), None);
        assert_eq!(isbn13(Some("080442957x")).as_deref(), Some("9780804429573"));
        assert_eq!(isbn13(Some("1234")), None);
        assert_eq!(isbn13(None), None);
    }

    #[test]
    fn titles_set_spelling_aside() {
        assert_eq!(title_key("The Lantern & the Moth (EPUB)"), "lantern the moth");
        assert_eq!(title_key("Café  Society"), "cafe society");
        assert_eq!(title_key("Bread and Butter"), "bread butter");
        assert_eq!(title_key("Sandy's Book 2"), "sandys book 2");
        assert_eq!(title_key("An Ｅｇｇ"), "egg");
        assert_eq!(title_key("!!!"), "");
    }
}
