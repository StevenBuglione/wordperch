//! A request body as kotlinx.serialization's `Json.parseToJsonElement` reads it (Kotlin `Mcp.kt`), for the JSON Rust
//! answers: standard JSON whose numbers keep the text they were written with, as kotlinx's `JsonLiteral` does, so an
//! `id` of `1.5` or `1E2` is sent back exactly as it came.
//!
//! kotlinx is more forgiving than standard JSON in ways that are hard to repeat exactly: an unquoted word in a value's
//! place is a literal, an array goes on reading after its `]`, a duplicate key keeps the last value, and a `\uD800`
//! escape makes half a character. A body that leans on any of that is [`Parsed::Unsure`], and Kotlin answers it.
//! Only a body kotlinx surely refuses is [`Parsed::NotJson`]: one that isn't UTF-8, holds no value, or breaks
//! standard JSON before any array opens and away from any literal.

/// A JSON value. Objects keep their keys in order, as kotlinx's `JsonObject` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    /// A number, as written.
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// How kotlinx reads a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Value(Json),
    /// kotlinx refuses it.
    NotJson,
    /// kotlinx may read it in its own way: Kotlin answers.
    Unsure,
}

/// Nesting deeper than this is left to Kotlin, which reads any depth.
const MAX_DEPTH: usize = 64;

impl Json {
    /// The member `key` of an object.
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// kotlinx's `JsonPrimitive.contentOrNull`: a string's text, a literal's as written; `None` for `null`, an array
    /// or an object.
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Bool(true) => Some("true"),
            Self::Bool(false) => Some("false"),
            Self::Number(raw) | Self::String(raw) => Some(raw),
            Self::Null | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// Whether this is a primitive other than `null` (`it is JsonPrimitive && it !is JsonNull`).
    pub const fn is_value_primitive(&self) -> bool {
        matches!(self, Self::Bool(_) | Self::Number(_) | Self::String(_))
    }

    /// The value as kotlinx writes it compactly.
    pub fn write(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Number(raw) => out.push_str(raw),
            Self::String(s) => out.push_str(&quote(s)),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Self::Object(members) => {
                out.push('{');
                for (i, (key, value)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&quote(key));
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }

    /// [`Json::write`] into a new string.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
}

/// A string as kotlinx quotes it, which is as `serde_json` does: `"` and `\`, the five short escapes, and `\u00xx` for
/// the other control characters.
pub fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| unreachable!("a string always serializes"))
}

/// Reads `bytes` as `Json.parseToJsonElement(bytes.decodeToString(throwOnInvalidSequence = true))` does.
pub fn parse(bytes: &[u8]) -> Parsed {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Parsed::NotJson;
    };
    let mut reader = Reader {
        chars: text.as_bytes(),
        at: 0,
        arrays: false,
    };
    let result = reader.value(0).and_then(|value| {
        reader.skip();
        if reader.at == reader.chars.len() {
            Ok(value)
        } else {
            Err(reader.broken())
        }
    });
    match result {
        Ok(value) => Parsed::Value(value),
        Err(Stop::Broken) => Parsed::NotJson,
        Err(Stop::Unsure) => Parsed::Unsure,
    }
}

enum Stop {
    /// Standard JSON's rules are broken where kotlinx breaks them too.
    Broken,
    Unsure,
}

struct Reader<'a> {
    chars: &'a [u8],
    at: usize,
    /// An array was opened: after one, kotlinx's reading may differ from standard JSON's.
    arrays: bool,
}

/// kotlinx's `TC_OTHER`: a character that continues an unquoted literal.
const fn other(c: u8) -> bool {
    !matches!(
        c,
        b'"' | b',' | b':' | b'{' | b'}' | b'[' | b']' | b'\\' | b' ' | b'\t' | b'\n' | b'\r'
    ) && c >= 0x20
}

impl Reader<'_> {
    fn broken(&self) -> Stop {
        if self.arrays { Stop::Unsure } else { Stop::Broken }
    }

    fn skip(&mut self) {
        while self.at < self.chars.len() && matches!(self.chars[self.at], b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip();
        self.chars.get(self.at).copied()
    }

    fn value(&mut self, depth: usize) -> Result<Json, Stop> {
        if depth > MAX_DEPTH {
            return Err(Stop::Unsure);
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(Json::String),
            Some(c) if other(c) => self.literal(),
            _ => Err(self.broken()),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, Stop> {
        self.at += 1;
        let mut members: Vec<(String, Json)> = Vec::new();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Json::Object(members));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(self.broken());
            }
            let key = self.string()?;
            if self.peek() != Some(b':') {
                return Err(self.broken());
            }
            self.at += 1;
            let value = self.value(depth + 1)?;
            if members.iter().any(|(k, _)| *k == key) {
                return Err(Stop::Unsure);
            }
            members.push((key, value));
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Json::Object(members));
                }
                _ => return Err(self.broken()),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, Stop> {
        self.at += 1;
        self.arrays = true;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(Stop::Unsure),
            }
        }
    }

    /// An unquoted literal: `true`, `false`, `null` or a standard number. kotlinx takes any other run of characters
    /// as a literal too, which is Kotlin's to answer.
    fn literal(&mut self) -> Result<Json, Stop> {
        let start = self.at;
        while self.at < self.chars.len() && other(self.chars[self.at]) {
            self.at += 1;
        }
        let raw = std::str::from_utf8(&self.chars[start..self.at]).map_err(|_| Stop::Unsure)?;
        match raw {
            "true" => Ok(Json::Bool(true)),
            "false" => Ok(Json::Bool(false)),
            "null" => Ok(Json::Null),
            _ if number(raw) => Ok(Json::Number(raw.to_owned())),
            _ => Err(Stop::Unsure),
        }
    }

    fn string(&mut self) -> Result<String, Stop> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let start = self.at;
            while self.at < self.chars.len() && !matches!(self.chars[self.at], b'"' | b'\\') {
                self.at += 1;
            }
            let run = std::str::from_utf8(&self.chars[start..self.at]).map_err(|_| Stop::Unsure)?;
            out.push_str(run);
            match self.chars.get(self.at) {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(_) => {
                    self.at += 1;
                    out.push(self.escape()?);
                }
                None => return Err(self.broken()),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Stop> {
        let Some(&c) = self.chars.get(self.at) else {
            return Err(self.broken());
        };
        self.at += 1;
        Ok(match c {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let unit = self.hex()?;
                if (0xD800..0xDC00).contains(&unit) {
                    // A pair, written as two escapes; anything else makes half a character, which only Kotlin keeps.
                    if self.chars.get(self.at..self.at + 2) != Some(b"\\u") {
                        return Err(Stop::Unsure);
                    }
                    self.at += 2;
                    let low = self.hex()?;
                    if !(0xDC00..0xE000).contains(&low) {
                        return Err(Stop::Unsure);
                    }
                    char::from_u32(0x10000 + ((u32::from(unit) - 0xD800) << 10) + (u32::from(low) - 0xDC00))
                        .ok_or(Stop::Unsure)?
                } else {
                    char::from_u32(u32::from(unit)).ok_or(Stop::Unsure)?
                }
            }
            _ => return Err(self.broken()),
        })
    }

    fn hex(&mut self) -> Result<u16, Stop> {
        let digits = self.chars.get(self.at..self.at + 4).ok_or_else(|| self.broken())?;
        let text = std::str::from_utf8(digits).map_err(|_| self.broken())?;
        if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(self.broken());
        }
        self.at += 4;
        u16::from_str_radix(text, 16).map_err(|_| self.broken())
    }
}

/// Standard JSON's number: `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`.
fn number(raw: &str) -> bool {
    let b = raw.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let whole_start = i;
    let whole = digits(&mut i);
    if whole == 0 || (whole > 1 && b[whole_start] == b'0') {
        return false;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        if digits(&mut i) == 0 {
            return false;
        }
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

/// A plain integer literal (`-?(0|[1-9][0-9]*)`) of at most 18 digits, as `i64`. kotlinx reads other numbers as
/// integers in its own way, which is Kotlin's to answer.
pub fn plain_integer(raw: &str) -> Option<i64> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if digits.is_empty() || digits.len() > 18 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    raw.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Json {
        match parse(text.as_bytes()) {
            Parsed::Value(v) => v,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn keeps_numbers_as_written() {
        let v = value(r#" {"id": 1.5E3, "a":[-0, 2], "s":"\u00e9\ud83d\ude00\n"} "#);
        assert_eq!(v.to_json(), r#"{"id":1.5E3,"a":[-0,2],"s":"é😀\n"}"#);
        assert_eq!(v.get("id").and_then(Json::content), Some("1.5E3"));
    }

    #[test]
    fn refuses_what_kotlinx_surely_refuses() {
        for text in [
            "",
            "  \n",
            "{nope",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "}",
            "{\"a\":1}x",
            "\"\\x\"",
            "{\"a\":\"b",
        ] {
            assert_eq!(parse(text.as_bytes()), Parsed::NotJson, "{text:?}");
        }
        assert_eq!(parse(b"\"\xff\""), Parsed::NotJson);
    }

    #[test]
    fn leaves_kotlinx_leniency_to_kotlin() {
        for text in [
            "tru",
            "{\"a\":01}",
            "[1]2]",
            "[1,]",
            "{\"a\":1,\"a\":2}",
            "\"\\ud800\"",
            "\u{feff}{}",
            "{\"a\":[}",
        ] {
            assert_eq!(parse(text.as_bytes()), Parsed::Unsure, "{text:?}");
        }
    }

    #[test]
    fn reads_integers_plainly() {
        assert_eq!(plain_integer("-12"), Some(-12));
        assert_eq!(plain_integer("1.0"), None);
        assert_eq!(plain_integer("1e2"), None);
        assert_eq!(plain_integer("1234567890123456789"), None);
    }
}
