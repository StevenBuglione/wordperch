const REPLACEMENT: char = '\u{FFFD}';

const fn continuation(b: u8) -> bool {
    b & 0xc0 == 0x80
}

const fn bad_second_of_three(b1: u8, b2: u8) -> bool {
    (b1 == 0xe0 && b2 & 0xe0 == 0x80) || !continuation(b2)
}

const fn bad_second_of_four(b1: u8, b2: u8) -> bool {
    b1 > 0xf4 || (b1 == 0xf0 && !matches!(b2, 0x90..=0xbf)) || (b1 == 0xf4 && b2 & 0xf0 != 0x80) || !continuation(b2)
}

const fn bad_length(b1: u8, b2: u8, b3: u8, four: bool) -> usize {
    if four {
        if bad_second_of_four(b1, b2) {
            1
        } else if !continuation(b3) {
            2
        } else {
            3
        }
    } else if bad_second_of_three(b1, b2) {
        1
    } else {
        2
    }
}

enum Step {
    Char(char, usize),
    Bad { length: usize, truncated: bool },
}

fn step(bytes: &[u8]) -> Step {
    let Some(&b1) = bytes.first() else {
        return Step::Bad {
            length: 0,
            truncated: true,
        };
    };
    let at = |i: usize| bytes.get(i).copied();
    let bad = |length| Step::Bad {
        length,
        truncated: false,
    };
    let short = Step::Bad {
        length: bytes.len(),
        truncated: true,
    };
    match b1 {
        0x00..=0x7f => Step::Char(char::from(b1), 1),
        0xc2..=0xdf => match at(1) {
            None => short,
            Some(b2) if !continuation(b2) => bad(1),
            Some(b2) => Step::Char(decode(u32::from(b1 & 0x1f) << 6 | u32::from(b2 & 0x3f)), 2),
        },
        0xe0..=0xef => match (at(1), at(2)) {
            (Some(b2), _) if bad_second_of_three(b1, b2) => bad(1),
            (Some(b2), Some(b3)) if !continuation(b3) => bad(bad_length(b1, b2, b3, false)),
            (Some(b2), Some(b3)) => {
                let code = u32::from(b1 & 0x0f) << 12 | u32::from(b2 & 0x3f) << 6 | u32::from(b3 & 0x3f);
                char::from_u32(code).map_or(bad(3), |c| Step::Char(c, 3))
            }
            _ => short,
        },
        0xf0..=0xf7 => match (at(1), at(2), at(3)) {
            (Some(b2), _, _) if bad_second_of_four(b1, b2) => bad(1),
            (None, _, _) if b1 > 0xf4 => bad(1),
            (Some(_), Some(b3), _) if !continuation(b3) => bad(2),
            (Some(b2), Some(b3), Some(b4)) if !continuation(b4) => bad(bad_length(b1, b2, b3, true)),
            (Some(b2), Some(b3), Some(b4)) => {
                let code = u32::from(b1 & 0x07) << 18
                    | u32::from(b2 & 0x3f) << 12
                    | u32::from(b3 & 0x3f) << 6
                    | u32::from(b4 & 0x3f);
                Step::Char(decode(code), 4)
            }
            _ => short,
        },
        _ => bad(1),
    }
}

fn decode(code: u32) -> char {
    char::from_u32(code).unwrap_or(REPLACEMENT)
}

pub fn lossy(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        let length = match step(rest) {
            Step::Char(c, n) => {
                out.push(c);
                n
            }
            Step::Bad { truncated: true, .. } => {
                out.push(REPLACEMENT);
                break;
            }
            Step::Bad { length, .. } => {
                out.push(REPLACEMENT);
                length
            }
        };
        rest = rest.get(length..).unwrap_or_default();
    }
    out
}

pub fn strict(bytes: &[u8]) -> Result<&str, usize> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(error) => {
            let rest = bytes.get(error.valid_up_to()..).unwrap_or_default();
            match step(rest) {
                Step::Bad { length, .. } => Err(length),
                Step::Char(..) => Err(error.error_len().unwrap_or(rest.len())),
            }
        }
    }
}

pub fn read_string(bytes: &[u8]) -> Result<&str, usize> {
    no_replacement(bytes).map_err(|(_, length)| length)
}

pub fn no_replacement(bytes: &[u8]) -> Result<&str, (usize, usize)> {
    let error = match std::str::from_utf8(bytes) {
        Ok(text) => return Ok(text),
        Err(error) => error,
    };
    let at = error.valid_up_to();
    let Some((&b1, tail)) = bytes.get(at..).and_then(<[u8]>::split_first) else {
        return Err((at, 1));
    };
    let more = tail.len();
    Err(match b1 {
        0xe0..=0xef if more >= 2 => (at, 3),
        0xe0..=0xef if more == 1 && tail.first().is_some_and(|&b2| bad_second_of_three(b1, b2)) => (at, 2),
        0xc2..=0xef => (at + 1, 1),
        0xf0..=0xf7 if more >= 3 => (at, 4),
        _ => (at, 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_as_the_jdk_does() {
        assert_eq!(lossy(b"a\xed\xa0\x80b"), "a\u{FFFD}b");
        assert_eq!(lossy(b"\xed\xa0Ab"), "\u{FFFD}Ab");
        assert_eq!(lossy(b"\xf0\x80\x80\x80"), "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}");
        assert_eq!(lossy(b"\xe2\x82"), "\u{FFFD}");
        assert_eq!(lossy(b"\xc3\xa9\xff"), "\u{e9}\u{FFFD}");
        assert_eq!(strict(b"ok"), Ok("ok"));
        assert_eq!(strict(b"a\xe2\x82"), Err(2));
        assert_eq!(strict(b"\xed\xa0\x80"), Err(3));
        assert_eq!(strict(b"\xed\xa0A"), Err(2));
        assert_eq!(strict(b"\xf0\x90\x80"), Err(3));
        assert_eq!(strict(b"\xff"), Err(1));
        assert_eq!(read_string(b"a\xe2\x82z"), Err(3));
        assert_eq!(read_string(b"a\xe2z"), Err(2));
        assert_eq!(read_string(b"\xe2\x82"), Err(1));
        assert_eq!(read_string(b"a\xf0\x90\x80z"), Err(4));
        assert_eq!(read_string(b"\xf0\x90\x80"), Err(1));
        for (name, off, length) in [
            (&b"\xff"[..], 0, 1),
            (b"a\xff", 1, 1),
            (b"\xc3", 1, 1),
            (b"a\xc3(", 2, 1),
            (b"\xe2\x82", 1, 1),
            (b"\xe2(x", 0, 3),
            (b"\xed\xa0\x80", 0, 3),
            (b"\xf0\x9f\x98", 0, 1),
            (b"\xf8", 0, 1),
            (b"\xc0\x80", 0, 1),
            (b"\xe0\x80\x80", 0, 3),
            (b"ok\xc3x", 3, 1),
            (b"\xf4\x90\x80\x80", 0, 4),
            (b"\xe2\x82(", 0, 3),
        ] {
            assert_eq!(no_replacement(name), Err((off, length)), "{name:?}");
        }
    }
}
