//! Text rules as the Kotlin plugin API applies them, so a plugin's checks here agree with the server's: lengths count
//! UTF-16 code units (Kotlin's `String.length`) and "blank" uses Kotlin's `Char.isWhitespace`. Plugins ported from
//! Kotlin use them to keep their old behaviour exactly.

/// The length Kotlin reports for `text`: UTF-16 code units, so an emoji counts as two.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Kotlin's `isBlank()`: empty, or only whitespace as Kotlin sees it.
pub fn blank(text: &str) -> bool {
    text.chars().all(whitespace)
}

/// Kotlin's `trim()`: `text` without leading and trailing whitespace as Kotlin sees it.
pub fn trim(text: &str) -> &str {
    text.trim_matches(whitespace)
}

/// Kotlin's `Char.isWhitespace()`: Java's `isWhitespace` or `isSpaceChar`. It differs from Rust's `char::is_whitespace`
/// in counting U+001C to U+001F and not counting U+0085.
pub fn whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | '\u{1c}'..='\u{1f}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// `text` cut to at most `limit` UTF-16 code units, as Kotlin's `take(limit)`, without splitting a character.
pub fn take(text: &str, limit: usize) -> &str {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > limit {
            return &text[..at];
        }
    }
    text
}

/// A double as Java's `Double.toString` writes it, which is how the server writes a view's numbers: `0.5`, `1.0`,
/// `1.0E-7`, `1.2345E10`. Plain decimals from 10⁻³ up to 10⁷, the shortest digits that read back the same.
pub fn java_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return format!("{sign}0.0");
    }
    // Rust's `{:e}` gives the shortest round-tripping digits: `d.ddde±x`.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
    let exponent: i32 = exponent.parse().expect("an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let magnitude = value.abs();
    if (1e-3..1e7).contains(&magnitude) {
        let point = exponent + 1;
        let text = if point <= 0 {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        } else {
            let point = point as usize;
            if digits.len() > point {
                format!("{}.{}", &digits[..point], &digits[point..])
            } else {
                format!("{digits}{}.0", "0".repeat(point - digits.len()))
            }
        };
        return format!("{sign}{text}");
    }
    let fraction = if digits.len() > 1 { &digits[1..] } else { "0" };
    format!("{sign}{}.{fraction}E{exponent}", &digits[..1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_read_as_java_writes_them() {
        for (value, java) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (0.5, "0.5"),
            (1.0, "1.0"),
            (1.0 / 3.0, "0.3333333333333333"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e-7, "1.0E-7"),
            (0.001, "0.001"),
            (0.000_999, "9.99E-4"),
            (123.0, "123.0"),
            (9_999_999.0, "9999999.0"),
            (1e7, "1.0E7"),
            (12_345_000_000.0, "1.2345E10"),
            (-2.5, "-2.5"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(java_double(value), java, "{value}");
        }
    }

    #[test]
    fn lengths_and_blanks_follow_kotlin() {
        assert_eq!(length("📚é"), 3);
        assert!(blank(""));
        assert!(blank(" \t\u{a0}\u{1f}"));
        assert!(!blank("\u{85}"));
        assert_eq!(take("ab📚c", 3), "ab");
        assert_eq!(take("ab📚c", 4), "ab📚");
        assert_eq!(trim("\u{1f} a b\u{a0}\n"), "a b");
        assert_eq!(trim("\u{85}a"), "\u{85}a");
    }
}
