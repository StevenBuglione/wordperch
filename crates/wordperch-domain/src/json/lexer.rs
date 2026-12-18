//! kotlinx's `StringJsonLexer` (`AbstractJsonLexer`) in the strict mode of the default `Json`: which characters are
//! tokens, how strings, numbers, booleans and `null` are read, and where each fails.
//!
//! Positions are byte offsets into the text. Every character kotlinx treats specially is ASCII, and any other
//! character, in either reading, is an ordinary one (`TC_OTHER`), so byte offsets stop where kotlinx's UTF-16 offsets
//! do.

use super::Error;

/// A character's token class (`charToTokenClass`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Other,
    String,
    Escape,
    Whitespace,
    Comma,
    Colon,
    BeginObject,
    EndObject,
    BeginList,
    EndList,
    Invalid,
    Eof,
}

pub(super) const fn class(byte: u8) -> Class {
    match byte {
        b' ' | b'\n' | b'\r' | b'\t' => Class::Whitespace,
        b',' => Class::Comma,
        b':' => Class::Colon,
        b'{' => Class::BeginObject,
        b'}' => Class::EndObject,
        b'[' => Class::BeginList,
        b']' => Class::EndList,
        b'"' => Class::String,
        b'\\' => Class::Escape,
        0..=0x1f => Class::Invalid,
        _ => Class::Other,
    }
}

/// The text being read and where the reading is.
#[derive(Debug, Clone)]
pub(super) struct Lexer<'a> {
    text: &'a [u8],
    pub(super) at: usize,
}

pub(super) fn fail<T>(what: &str) -> Result<T, Error> {
    Err(Error(what.to_owned()))
}

impl<'a> Lexer<'a> {
    pub(super) const fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            at: 0,
        }
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.text.get(at).copied()
    }

    /// `skipWhitespaces`: the position of the next character that isn't JSON whitespace.
    pub(super) fn skip_whitespace(&mut self) -> usize {
        while matches!(self.byte(self.at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
        self.at
    }

    /// `peekNextToken`.
    pub(super) fn peek(&mut self) -> Class {
        let at = self.skip_whitespace();
        self.byte(at).map_or(Class::Eof, class)
    }

    /// `consumeNextToken()`: the next token's class, stepping over it.
    pub(super) fn next_token(&mut self) -> Class {
        let class = self.peek();
        if class != Class::Eof {
            self.at += 1;
        }
        class
    }

    /// `consumeNextToken(expected)`.
    pub(super) fn expect(&mut self, expected: u8) -> Result<(), Error> {
        let at = self.skip_whitespace();
        if self.byte(at) == Some(expected) {
            self.at += 1;
            return Ok(());
        }
        fail(&format!("expected '{}'", char::from(expected)))
    }

    /// `tryConsumeComma`.
    pub(super) fn try_comma(&mut self) -> bool {
        let at = self.skip_whitespace();
        if self.byte(at) == Some(b',') {
            self.at += 1;
            return true;
        }
        false
    }

    /// `canConsumeValue`: whether a value could start here.
    pub(super) fn can_consume_value(&mut self) -> bool {
        let at = self.skip_whitespace();
        !matches!(self.byte(at), None | Some(b'}' | b']' | b':' | b','))
    }

    /// `expectEof`: nothing but whitespace is left.
    pub(super) fn expect_eof(&mut self) -> Result<(), Error> {
        match self.next_token() {
            Class::Eof => Ok(()),
            _ => fail("expected EOF after parsing"),
        }
    }

    /// `tryConsumeNull`: a `null` that no ordinary character follows.
    pub(super) fn try_null(&mut self) -> bool {
        let at = self.skip_whitespace();
        if self.text.get(at..at + 4) != Some(b"null") {
            return false;
        }
        if self.byte(at + 4).is_some_and(|b| class(b) == Class::Other) {
            return false;
        }
        self.at = at + 4;
        true
    }

    /// `consumeString` (and `consumeKeyString`): a quoted string, as UTF-16 code units.
    pub(super) fn string(&mut self) -> Result<Vec<u16>, Error> {
        self.expect(b'"')?;
        let mut units = Vec::new();
        let mut start = self.at;
        loop {
            match self.byte(self.at) {
                None => return fail("unexpected EOF in a string"),
                Some(b'"') => break,
                Some(b'\\') => {
                    self.push_text(start, &mut units);
                    self.at += 1;
                    self.escape(&mut units)?;
                    start = self.at;
                }
                Some(_) => self.at += 1,
            }
        }
        self.push_text(start, &mut units);
        self.at += 1;
        Ok(units)
    }

    fn push_text(&self, start: usize, units: &mut Vec<u16>) {
        let text = String::from_utf8_lossy(&self.text[start..self.at]);
        units.extend(text.encode_utf16());
    }

    /// `appendEsc` after a backslash.
    fn escape(&mut self, units: &mut Vec<u16>) -> Result<(), Error> {
        let Some(escaped) = self.byte(self.at) else {
            return fail("expected an escape sequence to continue, got EOF");
        };
        self.at += 1;
        let unit = match escaped {
            b'u' => return self.hex(units),
            b'b' => 0x08,
            b't' => 0x09,
            b'n' => 0x0a,
            b'f' => 0x0c,
            b'r' => 0x0d,
            b'/' | b'"' | b'\\' => u16::from(escaped),
            _ => return fail("invalid escaped character"),
        };
        units.push(unit);
        Ok(())
    }

    /// `appendHex`: four hex digits, which must leave at least one more character after them.
    fn hex(&mut self, units: &mut Vec<u16>) -> Result<(), Error> {
        let Some(digits) = self.text.get(self.at..self.at + 5) else {
            return fail("unexpected EOF during a unicode escape");
        };
        let mut unit = 0u16;
        for &digit in &digits[..4] {
            let value = char::from(digit)
                .to_digit(16)
                .ok_or_else(|| Error("invalid hex digit".into()))?;
            unit = (unit << 4) | u16::try_from(value).unwrap_or_default();
        }
        units.push(unit);
        self.at += 4;
        Ok(())
    }

    /// `consumeStringLenient`: a quoted string, or a run of ordinary characters.
    pub(super) fn lenient(&mut self) -> Result<(Vec<u16>, bool), Error> {
        let at = self.skip_whitespace();
        match self.byte(at).map(class) {
            None => fail("EOF"),
            Some(Class::String) => Ok((self.string()?, true)),
            Some(Class::Other) => {
                while self.byte(self.at).is_some_and(|b| class(b) == Class::Other) {
                    self.at += 1;
                }
                let run = String::from_utf8_lossy(&self.text[at..self.at]);
                Ok((run.encode_utf16().collect(), false))
            }
            Some(_) => fail("expected the beginning of a string"),
        }
    }

    /// `skipElement(allowLenientStrings = false)`, which `ignoreUnknownKeys` uses for a member no class has: an
    /// object or array read token by token, strings whole and anything else a character at a time, until its bracket
    /// closes; a bracket must close the kind that is open. Any other value is `consumeStringLenient`'s.
    pub(super) fn skip_element(&mut self) -> Result<(), Error> {
        if !matches!(self.peek(), Class::BeginObject | Class::BeginList) {
            return self.lenient().map(|_| ());
        }
        let mut open = Vec::new();
        loop {
            let token = self.peek();
            match token {
                Class::String => {
                    self.string()?;
                    continue;
                }
                Class::BeginObject | Class::BeginList => open.push(token),
                Class::EndObject | Class::EndList => {
                    let opener = if token == Class::EndObject {
                        Class::BeginObject
                    } else {
                        Class::BeginList
                    };
                    if open.pop() != Some(opener) {
                        return fail("a bracket closes the wrong kind");
                    }
                }
                Class::Eof => return fail("unexpected end of input during ignoring unknown keys"),
                _ => {}
            }
            self.next_token();
            if open.is_empty() {
                return Ok(());
            }
        }
    }

    /// `consumeBooleanLenient`: `true` or `false` in any case, quoted or not. Nothing checks what follows.
    pub(super) fn boolean(&mut self) -> Result<bool, Error> {
        let mut at = self.skip_whitespace();
        let quoted = self.byte(at) == Some(b'"');
        if quoted {
            at += 1;
        }
        let value = match self.byte(at).map(|b| b | 0x20) {
            Some(b't') => self.literal(at + 1, b"rue", true)?,
            Some(b'f') => self.literal(at + 1, b"alse", false)?,
            _ => return fail("expected a boolean literal"),
        };
        if quoted {
            if self.byte(self.at) != Some(b'"') {
                return fail("expected closing quotation mark");
            }
            self.at += 1;
        }
        Ok(value)
    }

    /// `consumeBooleanLiteral`: the rest of a boolean's word, ASCII letters in any case.
    fn literal(&mut self, at: usize, rest: &[u8], value: bool) -> Result<bool, Error> {
        let Some(found) = self.text.get(at..at + rest.len()) else {
            return fail("unexpected end of boolean literal");
        };
        if found.iter().zip(rest).any(|(found, wanted)| found | 0x20 != *wanted) {
            return fail("expected a boolean literal");
        }
        self.at = at + rest.len();
        Ok(value)
    }
}

/// `consumeNumericLiteral`: a whole number as kotlinx reads one for `Long`, `Int`, `Short` and `Byte`, perhaps quoted
/// and perhaps with an exponent, with `Long`'s arithmetic as it wraps.
pub(super) fn numeric(lexer: &mut Lexer<'_>) -> Result<i64, Error> {
    let mut at = lexer.skip_whitespace();
    if at >= lexer.text.len() {
        return fail("EOF");
    }
    let quoted = lexer.byte(at) == Some(b'"');
    if quoted {
        at += 1;
        if at == lexer.text.len() {
            return fail("EOF");
        }
    }
    let start = at;
    let mut number = Number::default();
    while let Some(byte) = lexer.byte(at) {
        if !number.step(byte, at == start)? {
            break;
        }
        at += 1;
    }
    if at == start || (number.negative && start == at - 1) {
        return fail("expected numeric literal");
    }
    if quoted {
        if lexer.byte(at) != Some(b'"') {
            return fail("expected closing quotation mark");
        }
        at += 1;
    }
    lexer.at = at;
    number.finish()
}

/// What `consumeNumericLiteral` has read so far. The value accumulates negatively, as kotlinx's does.
#[derive(Default)]
struct Number {
    value: i64,
    exponent: i64,
    negative: bool,
    exponent_positive: bool,
    has_exponent: bool,
}

impl Number {
    /// One character: `Ok(false)` where the literal ends.
    fn step(&mut self, byte: u8, first: bool) -> Result<bool, Error> {
        match byte {
            b'e' | b'E' if !self.has_exponent => {
                if first {
                    return fail("unexpected symbol in numeric literal");
                }
                self.exponent_positive = true;
                self.has_exponent = true;
            }
            b'-' if self.has_exponent => self.exponent_positive = false,
            b'+' if self.has_exponent => self.exponent_positive = true,
            b'-' => {
                if !first {
                    return fail("unexpected symbol '-' in numeric literal");
                }
                self.negative = true;
            }
            _ if class(byte) != Class::Other => return Ok(false),
            b'0'..=b'9' => {
                let digit = i64::from(byte - b'0');
                if self.has_exponent {
                    self.exponent = self.exponent.wrapping_mul(10).wrapping_add(digit);
                } else {
                    self.value = self.value.wrapping_mul(10).wrapping_sub(digit);
                    if self.value > 0 {
                        return fail("numeric value overflow");
                    }
                }
            }
            _ => return fail("unexpected symbol in numeric literal"),
        }
        Ok(true)
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "kotlinx's own conversions"
    )]
    fn finish(mut self) -> Result<i64, Error> {
        if self.has_exponent {
            let scale = if self.exponent_positive {
                10f64.powf(self.exponent as f64)
            } else {
                10f64.powf(-(self.exponent as f64))
            };
            let value = self.value as f64 * scale;
            if value > i64::MAX as f64 || value < i64::MIN as f64 {
                return fail("numeric value overflow");
            }
            if value.fract() != 0.0 {
                return fail("can't convert to a whole number");
            }
            self.value = value as i64;
        }
        match self.value {
            value if self.negative => Ok(value),
            i64::MIN => fail("numeric value overflow"),
            value => Ok(-value),
        }
    }
}
