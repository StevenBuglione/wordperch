//! A JSON request body read as the Kotlin server reads one: `Json.decodeFromString<T>` with kotlinx.serialization's
//! default `Json` (strict, unknown keys refused), into the serde type that mirrors `T`.
//!
//! kotlinx's reader is not standard JSON, and a body it reads where `serde_json` wouldn't (or refuses where
//! `serde_json` wouldn't) must get Kotlin's answer. The differences this module keeps:
//!
//! - **Numbers** for `Int`, `Long`, `Short` and `Byte` may be quoted (`"12"`), have leading zeros (`007`) or a
//!   whole exponent (`1e2`); `1.0` is refused. `Double` and `Float` read a quoted or unquoted run with Java's
//!   `Double.parseDouble` (`0x1p3`, `1d`, `" 1.5 "`), and refuse anything not finite.
//! - **Booleans** may be quoted and in any case (`"TRUE"`).
//! - **Strings** must be quoted, may hold raw control characters, and a `\u` escape may leave half a surrogate pair,
//!   which the JVM writes out as `?` (and so does this).
//! - **Objects** read as a class need no commas between members, and a member named twice keeps its last value;
//!   as a map, they need commas. Neither takes a leading or trailing comma, and arrays take neither either.
//! - **Anything** (`JsonElement`, here only through [`Literal`]) is read by the tree reader, where an unquoted run
//!   (`hello`) is a literal and an array goes on reading after its `]`.
//!
//! [`from_str_ignoring_unknown_keys`] reads as a `Json { ignoreUnknownKeys = true }` does: a member no class has is
//! stepped over as `skipElement` steps over it, which reads an object or array token by token, only checking that
//! each bracket closes the one it should and that strings are well formed (`{"x":{a b}}`), and any other value as an
//! unquoted run (`{"x":hello}`).
//!
//! What it doesn't repeat: a map's repeated key keeps its last value even where kotlinx merges two lists; and inside
//! an earlier copy of a repeated member, a member repeated more often than any other is read once.

mod de;
mod lexer;
mod tree;

pub use de::ElementReader;
pub use tree::Element;

use serde::de::DeserializeOwned;

/// Why kotlinx refused a body. Every refusal is the same to the server: `sourceRequest`'s 400 with its route's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl serde::de::Error for Error {
    fn custom<T: std::fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// What a body is to `sourceRequest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Not UTF-8: `decodeToString(throwOnInvalidSequence = true)` throws, which no handler catches.
    NotUtf8,
    /// kotlinx refused it (an `IllegalArgumentException`).
    Invalid(Error),
}

/// `Json.decodeFromString<T>(text)`.
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, Error> {
    decode(text, false)
}

/// `Json { ignoreUnknownKeys = true }.decodeFromString<T>(text)`: members `T` doesn't have are skipped as
/// `skipElement` skips them.
pub fn from_str_ignoring_unknown_keys<T: DeserializeOwned>(text: &str) -> Result<T, Error> {
    decode(text, true)
}

fn decode<T: DeserializeOwned>(text: &str, ignore_unknown: bool) -> Result<T, Error> {
    let (mut pass, mut passes) = (1, 1);
    loop {
        let mut decoder = de::Decoder {
            lexer: lexer::Lexer::new(text),
            pass,
            passes,
            ignore_unknown,
        };
        let value = T::deserialize(&mut decoder)?;
        decoder.lexer.expect_eof()?;
        passes = decoder.passes;
        if pass >= passes {
            return Ok(value);
        }
        pass += 1;
    }
}

/// A body's bytes, decoded as UTF-8 and then read as `T`.
pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Refusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    from_str(text).map_err(Refusal::Invalid)
}

/// `parseToJsonElement`-style reading of one element, as a type that takes any JSON reads it.
pub fn element(text: &str) -> Result<Element, Error> {
    let mut lexer = lexer::Lexer::new(text);
    let element = tree::read(&mut lexer)?;
    lexer.expect_eof()?;
    Ok(element)
}

/// `JsonPrimitive.longOrNull` for a literal's content: a whole number as kotlinx's lexer reads one, the exponent
/// included (`1e2` is 100, `1e` is 1), and nothing after it.
pub fn long_or_null(content: &str) -> Option<i64> {
    let mut lexer = lexer::Lexer::new(content);
    let value = lexer::numeric(&mut lexer).ok()?;
    lexer.expect_eof().ok()?;
    Some(value)
}

/// `JsonPrimitive.intOrNull`: [`long_or_null`] when it fits an `Int`.
pub fn int_or_null(content: &str) -> Option<i32> {
    long_or_null(content).and_then(|n| i32::try_from(n).ok())
}

/// `JsonPrimitive.booleanOrNull`: `true` or `false` in any case, as `String.equals(ignoreCase = true)` compares
/// (`falſe` is `false`).
pub fn boolean_or_null(content: &str) -> Option<bool> {
    let same = |word: &str| {
        content.chars().count() == word.len()
            && content.chars().zip(word.chars()).all(|(c, w)| {
                let upper = single(c.to_uppercase()).unwrap_or(c);
                c == w || upper == w.to_ascii_uppercase() || single(upper.to_lowercase()).unwrap_or(upper) == w
            })
    };
    if same("true") {
        Some(true)
    } else if same("false") {
        Some(false)
    } else {
        None
    }
}

/// A case mapping's one character, as Java's simple mapping gives it.
fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

/// The name that asks [`de::Decoder`] for a primitive's content.
const LITERAL: &str = "$wordperch::kotlinx::Literal";

/// A `JsonPrimitive`'s content, as a serializer that reads `decodeJsonElement()` takes it (`ProviderIdSerializer`):
/// a string's text, any other primitive as written (`1.50`, `TRUE`, `hello`), `"null"` for a bare `null`. An array or
/// an object is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Literal(pub String);

impl<'de> serde::Deserialize<'de> for Literal {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_newtype_struct(LITERAL, LiteralVisitor)
    }
}

struct LiteralVisitor;

impl<'de> serde::de::Visitor<'de> for LiteralVisitor {
    type Value = Literal;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON primitive")
    }

    fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Literal, E> {
        Ok(Literal(v))
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Literal, E> {
        Ok(Literal(v.to_owned()))
    }

    fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Literal, E> {
        Ok(Literal(v.to_string()))
    }

    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Literal, E> {
        Ok(Literal(v.to_string()))
    }

    fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Literal, E> {
        Ok(Literal(v.to_string()))
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Literal, E> {
        Ok(Literal("null".into()))
    }

    /// Another format's reader (stored JSON read with `serde_json`): the primitive as that reader gives it.
    fn visit_newtype_struct<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Literal, D::Error> {
        deserializer.deserialize_any(self)
    }
}

/// A JSON object read as kotlinx reads a `Map<String, V>` into its `LinkedHashMap`: the entries in the order first
/// seen, a key given again keeping its first place and taking the last value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entries<V>(pub Vec<(String, V)>);

impl<'de, V: serde::Deserialize<'de>> serde::Deserialize<'de> for Entries<V> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit<V>(std::marker::PhantomData<V>);
        impl<'de, V: serde::Deserialize<'de>> serde::de::Visitor<'de> for Visit<V> {
            type Value = Entries<V>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Entries<V>, A::Error> {
                let mut entries: Vec<(String, V)> = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, V>()? {
                    match entries.iter_mut().find(|(k, _)| *k == key) {
                        Some(entry) => entry.1 = value,
                        None => entries.push((key, value)),
                    }
                }
                Ok(Entries(entries))
            }
        }
        deserializer.deserialize_map(Visit(std::marker::PhantomData))
    }
}

/// Text from UTF-16 code units as the JVM writes it out: half a surrogate pair becomes `?`.
fn text(units: &[u16]) -> String {
    crate::kotlin::from_units(units)
}

/// Standard JSON's number grammar.
fn is_json_number(text: &str) -> bool {
    let rest = text.strip_prefix('-').unwrap_or(text);
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(rest);
    if whole == 0 || (whole > 1 && rest.starts_with('0')) {
        return false;
    }
    let mut rest = &rest[whole..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let n = digits(fraction);
        if n == 0 {
            return false;
        }
        rest = &fraction[n..];
    }
    if let Some(exponent) = rest.strip_prefix(['e', 'E']) {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        let n = digits(exponent);
        return n > 0 && n == exponent.len();
    }
    rest.is_empty()
}

#[cfg(test)]
mod tests;
