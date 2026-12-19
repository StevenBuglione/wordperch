pub fn decode_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let [first, ref tail @ ..] = *rest {
        let (decoded, used) = next_utf8(first, tail);
        out.push(decoded.unwrap_or('\u{FFFD}'));
        rest = rest.get(used..).unwrap_or_default();
    }
    out
}

const fn continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

fn next_utf8(b1: u8, tail: &[u8]) -> (Option<char>, usize) {
    match b1 {
        0x00..=0x7F => (Some(char::from(b1)), 1),
        0xC2..=0xDF => match tail.first() {
            None => (None, 1),
            Some(&b2) if !continuation(b2) => (None, 1),
            Some(&b2) => {
                let c = (u32::from(b1 & 0x1F) << 6) | u32::from(b2 & 0x3F);
                (char::from_u32(c), 2)
            }
        },
        0xE0..=0xEF => next_utf8_3(b1, tail),
        0xF0..=0xF7 => next_utf8_4(b1, tail),
        _ => (None, 1),
    }
}

fn next_utf8_3(b1: u8, tail: &[u8]) -> (Option<char>, usize) {
    let bad_second = |b2: u8| (b1 == 0xE0 && b2 & 0xE0 == 0x80) || !continuation(b2);
    let [b2, b3, ..] = *tail else {
        if tail.first().is_some_and(|&b2| bad_second(b2)) {
            return (None, 1);
        }
        return (None, tail.len() + 1);
    };
    if bad_second(b2) {
        return (None, 1);
    }
    if !continuation(b3) {
        return (None, 2);
    }
    let c = (u32::from(b1 & 0x0F) << 12) | (u32::from(b2 & 0x3F) << 6) | u32::from(b3 & 0x3F);
    (char::from_u32(c), 3)
}

fn next_utf8_4(b1: u8, tail: &[u8]) -> (Option<char>, usize) {
    let bad_second = |b2: u8| {
        b1 > 0xF4
            || (b1 == 0xF0 && !(0x90..=0xBF).contains(&b2))
            || (b1 == 0xF4 && b2 & 0xF0 != 0x80)
            || !continuation(b2)
    };
    let [b2, b3, b4, ..] = *tail else {
        if b1 > 0xF4 || tail.first().is_some_and(|&b2| bad_second(b2)) {
            return (None, 1);
        }
        if tail.get(1).is_some_and(|&b3| !continuation(b3)) {
            return (None, 2);
        }
        return (None, tail.len() + 1);
    };
    let c = (u32::from(b1 & 0x07) << 18)
        | (u32::from(b2 & 0x3F) << 12)
        | (u32::from(b3 & 0x3F) << 6)
        | u32::from(b4 & 0x3F);
    if !continuation(b2) || !continuation(b3) || !continuation(b4) || !(0x1_0000..=0x10_FFFF).contains(&c) {
        let used = if bad_second(b2) {
            1
        } else if !continuation(b3) {
            2
        } else {
            3
        };
        return (None, used);
    }
    (char::from_u32(c), 4)
}

pub fn decode_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

pub fn is_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

pub fn is_space_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

pub fn is_regex_z_or_space(c: char) -> bool {
    is_regex_space(c) || is_space_separator(c)
}

pub fn replace_runs(text: &str, matches: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if matches(c) {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

pub fn collapse_whitespace(text: &str) -> String {
    wordperch_core::utf16::trim(&replace_runs(text, is_regex_z_or_space)).to_owned()
}
