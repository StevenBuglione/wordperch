//! `Base64.getMimeDecoder().decode(String)` as JDK 17 does it, which FB2 pictures are read with.
//!
//! The string is taken as ISO-8859-1 bytes (a character above U+00FF is `?`). Bytes outside the alphabet are
//! skipped, wherever they are. The first `=` ends the data: it must come after two or three characters of a
//! four-character unit, and after two it must be followed at once by a second `=`. After the padding only bytes
//! outside the alphabet may follow. One character left alone in its unit, or a misplaced `=`, refuses the whole
//! string, as `IllegalArgumentException`. Missing padding is accepted. The `base64` crate's lenient modes differ
//! from this in where they allow padding and junk.

/// Why the JDK refuses the input (an `IllegalArgumentException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not MIME base64")]
pub struct Malformed;

/// The value of a base64 alphabet byte, `None` for `=` and every byte outside the alphabet.
const fn value(b: u8) -> Option<u32> {
    Some(match b {
        b'A'..=b'Z' => (b - b'A') as u32,
        b'a'..=b'z' => (b - b'a') as u32 + 26,
        b'0'..=b'9' => (b - b'0') as u32 + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

/// `Base64.getMimeDecoder().decode(text)`.
pub fn mime_decode(text: &str) -> Result<Vec<u8>, Malformed> {
    let bytes: Vec<u8> = text.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
    mime_decode_bytes(&bytes)
}

/// `Base64.getMimeDecoder().decode(bytes)`.
pub fn mime_decode_bytes(src: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(src.len() / 4 * 3);
    let mut bits = 0u32;
    let mut shift = 18i32;
    let mut at = 0;
    while at < src.len() {
        let b = src[at];
        at += 1;
        if b == b'=' {
            // `=` with nothing in the unit, `x=`, or `xx=` not followed by a second `=`.
            if shift == 18 || shift == 12 || (shift == 6 && src.get(at) != Some(&b'=')) {
                return Err(Malformed);
            }
            if shift == 6 {
                at += 1;
            }
            break;
        }
        let Some(v) = value(b) else {
            continue;
        };
        bits |= v << shift;
        shift -= 6;
        if shift < 0 {
            out.extend_from_slice(&bits.to_be_bytes()[1..]);
            shift = 18;
            bits = 0;
        }
    }
    match shift {
        6 => out.push(bits.to_be_bytes()[1]),
        0 => out.extend_from_slice(&bits.to_be_bytes()[1..3]),
        12 => return Err(Malformed),
        _ => {}
    }
    // After the end only bytes outside the alphabet (or more `=`) may follow.
    if src[at.min(src.len())..].iter().any(|&b| value(b).is_some()) {
        return Err(Malformed);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_base64_is_lenient_where_the_jdk_is() {
        assert_eq!(mime_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(mime_decode("aGVs\r\nbG8").unwrap(), b"hello");
        assert_eq!(mime_decode("a*G!V sbG8=\n\n").unwrap(), b"hello");
        assert_eq!(mime_decode("").unwrap(), b"");
        assert_eq!(mime_decode("aGk==\u{e9}").unwrap(), b"hi");
        assert!(mime_decode("a").is_err());
        assert_eq!(mime_decode("aGk=").unwrap(), b"hi");
        assert!(mime_decode("aGk=a").is_err());
        assert!(mime_decode("aGVsbG8=x").is_err());
        assert!(mime_decode("=").is_err());
        assert!(mime_decode("aGVsbA=").is_err());
    }
}
