//! Text rules as the Kotlin server applies them, so that both servers accept and refuse the same input.
//!
//! Kotlin measures a string's length in UTF-16 code units, trims `Char.isWhitespace()` characters (Java's whitespace
//! and space separators) and checks `Char.isISOControl()`. Rust's own `trim` and `len` differ for some characters.

/// Kotlin's `String.length`: UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Kotlin's `Char.isWhitespace()` on the JVM: `Character.isWhitespace` or `Character.isSpaceChar`.
pub fn is_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}')
        || matches!(
            c,
            ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
        )
}

/// Kotlin's `String.trim()`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace)
}

/// Kotlin's `Char.isISOControl()`: U+0000 to U+001F and U+007F to U+009F.
pub fn is_iso_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}'..='\u{9F}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_jvm() {
        assert_eq!(utf16_len("a😀"), 3);
        assert_eq!(trim("\u{A0}\u{1F} name \u{3000}"), "name");
        // NEL is Rust whitespace but not Kotlin's.
        assert_eq!(trim("\u{85}name"), "\u{85}name");
        assert!(is_iso_control('\u{85}') && !is_iso_control('a'));
    }
}
