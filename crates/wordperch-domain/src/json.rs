mod de;
mod lexer;
mod tree;

pub use de::ElementReader;
pub use tree::Element;

use serde::de::DeserializeOwned;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NotUtf8,
    Invalid(Error),
}

pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, Error> {
    decode(text, false)
}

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

pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Refusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    from_str(text).map_err(Refusal::Invalid)
}

pub fn element(text: &str) -> Result<Element, Error> {
    let mut lexer = lexer::Lexer::new(text);
    let element = tree::read(&mut lexer)?;
    lexer.expect_eof()?;
    Ok(element)
}

pub fn long_or_null(content: &str) -> Option<i64> {
    let mut lexer = lexer::Lexer::new(content);
    let value = lexer::numeric(&mut lexer).ok()?;
    lexer.expect_eof().ok()?;
    Some(value)
}

pub fn int_or_null(content: &str) -> Option<i32> {
    long_or_null(content).and_then(|n| i32::try_from(n).ok())
}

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

fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

const LITERAL: &str = "$wordperch::json::Literal";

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

    fn visit_newtype_struct<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Literal, D::Error> {
        deserializer.deserialize_any(self)
    }
}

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

fn text(units: &[u16]) -> String {
    crate::utf16::from_units(units)
}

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
