pub const NO_MATCH: &str = "Collection contains no element matching the predicate.";

pub const OVERFLOW: &str = "Overflow";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Object,
    Array,
}

impl Start {
    fn describe(self) -> &'static str {
        match self {
            Self::Object => "start of the object '{'",
            Self::Array => "start of the array '['",
        }
    }

    fn token(self) -> u16 {
        match self {
            Self::Object => u16::from(b'{'),
            Self::Array => u16::from(b'['),
        }
    }
}

pub fn json_start(input: &str, start: Start) -> Option<String> {
    let units: Vec<u16> = input.encode_utf16().collect();
    let first = units.iter().position(|u| !matches!(u, 0x20 | 0x0A | 0x0D | 0x09));
    let Some(at) = first else {
        let message = format!("Expected {}, but had 'EOF' instead at path: $", start.describe());
        return Some(with_input(&message, &units, None));
    };
    if units.get(at) == Some(&start.token()) {
        return None;
    }
    let had = if at + 1 == units.len() {
        "EOF".to_owned()
    } else {
        crate::utf16::from_units(units.get(at..=at).unwrap_or_default())
    };
    let message = format!(
        "Unexpected JSON token at offset {at}: Expected {}, but had '{had}' instead at path: $",
        start.describe()
    );
    Some(with_input(&message, &units, Some(at)))
}

pub fn unreadable_json(input: &str, start: Start) -> String {
    json_start(input, start).unwrap_or_else(|| {
        let units: Vec<u16> = input.encode_utf16().collect();
        with_input("Stored JSON that doesn't decode at path: $", &units, None)
    })
}

fn with_input(message: &str, units: &[u16], offset: Option<usize>) -> String {
    format!("{message}\nJSON input: {}", minify(units, offset))
}

fn minify(units: &[u16], offset: Option<usize>) -> String {
    let length = units.len();
    if length < 200 {
        return crate::utf16::from_units(units);
    }
    let Some(offset) = offset else {
        return format!(
            ".....{}",
            crate::utf16::from_units(units.get(length - 60..).unwrap_or_default())
        );
    };
    let (start, end) = (offset.saturating_sub(30), (offset + 30).min(length));
    let prefix = if offset > 30 { "....." } else { "" };
    let suffix = if offset + 30 < length { "....." } else { "" };
    format!(
        "{prefix}{}{suffix}",
        crate::utf16::from_units(units.get(start..end).unwrap_or_default())
    )
}

pub fn substring(begin: i64, end: i64, length: usize) -> String {
    format!("begin {begin}, end {end}, length {length}")
}

pub fn char_at(index: usize, units: &[u16]) -> String {
    if units.iter().all(|&u| u <= 0xFF) {
        format!("String index out of range: {index}")
    } else {
        format!("index {index}, length {}", units.len())
    }
}

pub fn malformed_utf8(bytes: &[u8]) -> Option<usize> {
    let mut rest = bytes;
    while !rest.is_empty() {
        match sequence(rest) {
            Ok(n) => rest = rest.get(n..).unwrap_or_default(),
            Err(n) => return Some(n),
        }
    }
    None
}

const fn continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

fn sequence(rest: &[u8]) -> Result<usize, usize> {
    let Some(&b1) = rest.first() else {
        return Err(0);
    };
    let need = match b1 {
        0x00..=0x7F => return Ok(1),
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return Err(1),
    };
    let b2 = rest.get(1).copied();
    if rest.len() < need {
        return match b2 {
            Some(b2) if !second_fits(b1, b2) => Err(1),
            Some(_) if need == 4 && rest.len() == 3 && rest.get(2).is_some_and(|&b3| !continuation(b3)) => Err(2),
            _ => Err(rest.len()),
        };
    }
    let b2 = b2.unwrap_or_default();
    if !second_fits(b1, b2) {
        return Err(1);
    }
    let b3 = rest.get(2).copied().unwrap_or_default();
    let b4 = rest.get(3).copied().unwrap_or_default();
    match need {
        2 => Ok(2),
        3 if !continuation(b3) => Err(2),
        3 if b1 == 0xED && b2 >= 0xA0 => Err(3),
        3 => Ok(3),
        _ if !continuation(b3) => Err(2),
        _ if !continuation(b4) => Err(3),
        _ => Ok(4),
    }
}

const fn second_fits(b1: u8, b2: u8) -> bool {
    continuation(b2) && !(b1 == 0xE0 && b2 < 0xA0) && !(b1 == 0xF0 && b2 < 0x90) && !(b1 == 0xF4 && b2 > 0x8F)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_first_token_gets_the_decoding_message() {
        assert_eq!(
            json_start("not json", Start::Object).as_deref(),
            Some(
                "Unexpected JSON token at offset 0: Expected start of the object '{', but had 'n' instead at path: $\nJSON input: not json"
            )
        );
        assert_eq!(
            json_start("  \n\t x", Start::Array).as_deref(),
            Some(
                "Unexpected JSON token at offset 5: Expected start of the array '[', but had 'EOF' instead at path: $\nJSON input:   \n\t x"
            )
        );
        assert_eq!(
            json_start("   ", Start::Array).as_deref(),
            Some("Expected start of the array '[', but had 'EOF' instead at path: $\nJSON input:    ")
        );
        assert_eq!(json_start(" {\"a\":1", Start::Object), None);
        assert_eq!(json_start("[1,", Start::Array), None);
    }

    #[test]
    fn a_long_input_is_cut_around_the_offset() {
        let cut = |input: &str| json_start(input, Start::Object).unwrap();
        let input = |n: usize, rest: &str| format!("{}{rest}", " ".repeat(n));
        assert!(cut(&"x".repeat(250)).ends_with(&format!("JSON input: {}.....", "x".repeat(30))));
        assert!(cut(&input(30, &format!("a{}", "b".repeat(250)))).ends_with(&format!(
            "JSON input: {}a{}.....",
            " ".repeat(30),
            "b".repeat(29)
        )));
        assert!(cut(&input(31, &format!("a{}", "b".repeat(250)))).ends_with(&format!(
            "JSON input: .....{}a{}.....",
            " ".repeat(30),
            "b".repeat(29)
        )));
        assert!(cut(&input(199, "a")).starts_with("Unexpected JSON token at offset 199:"));
        assert!(cut(&input(199, "a")).ends_with(&format!(
            "had 'EOF' instead at path: $\nJSON input: .....{}a",
            " ".repeat(30)
        )));
        assert!(cut(&" ".repeat(250)).ends_with(&format!("JSON input: .....{}", " ".repeat(60))));
        assert!(cut(&"z".repeat(199)).ends_with(&format!("JSON input: {}", "z".repeat(199))));
    }

    #[test]
    fn half_a_surrogate_pair_is_written_as_a_question_mark() {
        assert!(
            json_start("\u{1F600}x", Start::Object)
                .unwrap()
                .contains("but had '?' instead")
        );
    }

    #[test]
    fn index_messages_are_jdk_17s() {
        assert_eq!(substring(0, 9, 5), "begin 0, end 9, length 5");
        assert_eq!(
            char_at(9, &"\u{e9}abc".encode_utf16().collect::<Vec<_>>()),
            "String index out of range: 9"
        );
        assert_eq!(
            char_at(9, &"\u{130}abc".encode_utf16().collect::<Vec<_>>()),
            "index 9, length 4"
        );
    }

    #[test]
    fn malformed_lengths_are_the_jdk_decoders() {
        let cases: &[(&[u8], Option<usize>)] = &[
            (b"plain", None),
            ("caf\u{e9} \u{1F600}".as_bytes(), None),
            (&[b'a', 0xFF, b'b'], Some(1)),
            (&[b'a', 0xC3], Some(1)),
            (&[0xC3, b'a'], Some(1)),
            (&[0xE2, 0x82, b'a'], Some(2)),
            (&[0xE2, 0x82], Some(2)),
            (&[0xE2, b'a', b'b'], Some(1)),
            (&[0xE0, 0x80, 0x80], Some(1)),
            (&[0xED, 0xA0, 0x80], Some(3)),
            (&[0xF0, 0x9F, 0x98, b'a'], Some(3)),
            (&[0xF0, 0x9F, b'a', b'b'], Some(2)),
            (&[0xF0, 0x9F, 0x98], Some(3)),
            (&[0xF4, 0x90, 0x80, 0x80], Some(1)),
            (&[0xF8, b'a', b'b', b'c'], Some(1)),
            (&[0xC0, 0x80], Some(1)),
            (&[0x80], Some(1)),
        ];
        for (bytes, length) in cases {
            assert_eq!(malformed_utf8(bytes), *length, "{bytes:x?}");
        }
    }
}
