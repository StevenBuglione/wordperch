//! A serde `Deserializer` that reads the API's JSON dialect for the type serde asks for: a class from
//! an object (commas between members optional, a member named twice keeping its last value), a list from an array, a
//! map from an object, and each primitive by its own rule.

use serde::de::{self, DeserializeSeed, IntoDeserializer as _, Visitor};

use super::lexer::{self, Class, Lexer, fail};
use super::tree::{self, Element};
use super::{Error, LITERAL};

/// The reader serde drives. A class's member named more than once is read in several passes over the whole text:
/// pass `n` reads each member's `n`th copy (or its last), so every copy is read and checked as its type, and the last
/// pass's value, made of the last copies, is the one kept.
#[derive(Debug)]
pub(super) struct Decoder<'a> {
    pub(super) lexer: Lexer<'a>,
    pub(super) pass: usize,
    /// The most copies of one member seen so far: the passes needed.
    pub(super) passes: usize,
    /// `ignoreUnknownKeys`: a member the class doesn't have is skipped ([`Lexer::skip_element`]), not refused.
    pub(super) ignore_unknown: bool,
}

impl Decoder<'_> {
    fn whole(&mut self, kind: &str, low: i64, high: i64) -> Result<i64, Error> {
        let value = lexer::numeric(&mut self.lexer)?;
        if value < low || value > high {
            return fail(&format!("failed to parse {kind}"));
        }
        Ok(value)
    }

    /// `decodeDouble` and `decodeFloat`: Java's parsing of the lenient string, then only a finite value.
    fn floating(&mut self, single: bool) -> Result<f64, Error> {
        let (text, _) = self.lexer.lenient()?;
        let text = super::text(&text);
        let value = if single {
            crate::java::number::parse_float(&text).map(f64::from)
        } else {
            crate::java::number::parse_double(&text)
        };
        match value {
            Some(value) if value.is_finite() => Ok(value),
            Some(_) => fail("unexpected special floating-point value"),
            None => fail("failed to parse a floating-point number"),
        }
    }

    /// `beginStructure`: the opening token, then no comma.
    fn begin(&mut self, open: u8) -> Result<(), Error> {
        self.lexer.expect(open)?;
        if self.lexer.peek() == Class::Comma {
            return fail("unexpected leading comma");
        }
        Ok(())
    }

    /// `endStructure`: no comma, then the closing token.
    fn end(&mut self, close: u8) -> Result<(), Error> {
        if self.lexer.try_comma() {
            return fail("trailing comma");
        }
        self.lexer.expect(close)
    }
}

macro_rules! whole {
    ($method:ident, $visit:ident, $kind:literal, $low:expr, $high:expr, $t:ty) => {
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            let value = self.whole($kind, $low, $high)?;
            visitor.$visit(<$t>::try_from(value).map_err(|_| Error(concat!("failed to parse ", $kind).into()))?)
        }
    };
}

impl<'de> de::Deserializer<'de> for &mut Decoder<'_> {
    type Error = Error;

    /// A type that takes any JSON reads a `JsonElement`.
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        tree::read(&mut self.lexer)?
            .into_deserializer()
            .deserialize_any(visitor)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_bool(self.lexer.boolean()?)
    }

    whole!(
        deserialize_i8,
        visit_i8,
        "byte",
        i64::from(i8::MIN),
        i64::from(i8::MAX),
        i8
    );
    whole!(
        deserialize_i16,
        visit_i16,
        "short",
        i64::from(i16::MIN),
        i64::from(i16::MAX),
        i16
    );
    whole!(
        deserialize_i32,
        visit_i32,
        "int",
        i64::from(i32::MIN),
        i64::from(i32::MAX),
        i32
    );
    whole!(deserialize_i64, visit_i64, "long", i64::MIN, i64::MAX, i64);
    whole!(deserialize_u8, visit_u8, "byte", 0, i64::from(u8::MAX), u8);
    whole!(deserialize_u16, visit_u16, "short", 0, i64::from(u16::MAX), u16);
    whole!(deserialize_u32, visit_u32, "int", 0, i64::from(u32::MAX), u32);
    whole!(deserialize_u64, visit_u64, "long", 0, i64::MAX, u64);

    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value `Float.parseFloat` accepted fits"
    )]
    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f32(self.floating(true)? as f32)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f64(self.floating(false)?)
    }

    /// `decodeChar`: a lenient string of one UTF-16 unit.
    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let (units, _) = self.lexer.lenient()?;
        match units.as_slice() {
            [unit] => visitor.visit_char(char::from_u32(u32::from(*unit)).unwrap_or('?')),
            _ => fail("expected a single char"),
        }
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_string(super::text(&self.lexer.string()?))
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        fail("bytes aren't JSON")
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        fail("bytes aren't JSON")
    }

    /// `decodeNotNullMark`: a `null` is consumed and is none.
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        if self.lexer.try_null() {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.begin(b'{')?;
        self.end(b'}')?;
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(self, _name: &'static str, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, name: &'static str, visitor: V) -> Result<V::Value, Error> {
        match name {
            LITERAL => match tree::read(&mut self.lexer)?.content() {
                Some(content) => visitor.visit_string(content.to_owned()),
                None => fail("ID expected"),
            },
            _ => visitor.visit_newtype_struct(self),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.begin(b'[')?;
        let value = visitor.visit_seq(Items { de: self, index: 0 })?;
        self.end(b']')?;
        Ok(value)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.begin(b'{')?;
        let value = visitor.visit_map(Entries { de: self, first: true })?;
        self.end(b'}')?;
        Ok(value)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.begin(b'{')?;
        let keys = member_keys(&self.lexer, self.ignore_unknown.then_some(fields));
        if let Some(keys) = &keys {
            let most = keys
                .iter()
                .flatten()
                .map(|k| keys.iter().flatten().filter(|o| *o == k).count())
                .max();
            self.passes = self.passes.max(most.unwrap_or(1));
        }
        let value = visitor.visit_map(Members {
            de: self,
            keys,
            index: 0,
        })?;
        self.end(b'}')?;
        Ok(value)
    }

    /// `decodeEnum`: a quoted name.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        let name = super::text(&self.lexer.string()?);
        visitor.visit_enum(name.into_deserializer())
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_str(visitor)
    }

    /// A member serde has no field for: with `ignoreUnknownKeys`, `skipElement`; otherwise read as any JSON (serde
    /// refuses the member itself where the type denies unknown fields).
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        if self.ignore_unknown {
            self.lexer.skip_element()?;
        } else {
            tree::read(&mut self.lexer)?;
        }
        visitor.visit_unit()
    }
}

/// The keys of an object's members in order, read from just inside its `{` with each value read as any JSON; with
/// `ignoreUnknownKeys`, a member not in `known` has its value skipped as `skipElement` skips it, and no key (it is
/// handed to serde, which skips it, however often it appears). `None` where that reading fails (the read as the type
/// then decides).
fn member_keys(lexer: &Lexer<'_>, known: Option<&[&str]>) -> Option<Vec<Option<String>>> {
    let mut scan = lexer.clone();
    let mut keys = Vec::new();
    loop {
        scan.try_comma();
        if !scan.can_consume_value() {
            return Some(keys);
        }
        let key = super::text(&scan.string().ok()?);
        scan.expect(b':').ok()?;
        if known.is_some_and(|known| !known.contains(&key.as_str())) {
            scan.skip_element().ok()?;
            keys.push(None);
        } else {
            tree::read(&mut scan).ok()?;
            keys.push(Some(key));
        }
    }
}

/// `decodeListIndex`: values with a comma between each.
struct Items<'a, 'b> {
    de: &'b mut Decoder<'a>,
    index: usize,
}

impl<'de> de::SeqAccess<'de> for Items<'_, '_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        let comma = self.de.lexer.try_comma();
        if !self.de.lexer.can_consume_value() {
            if comma {
                return fail("trailing comma before the end of the array");
            }
            return Ok(None);
        }
        if self.index > 0 && !comma {
            return fail("expected end of the array or comma");
        }
        self.index += 1;
        seed.deserialize(&mut *self.de).map(Some)
    }
}

/// `decodeMapIndex`: a key, a colon, a value, and a comma before every key but the first.
struct Entries<'a, 'b> {
    de: &'b mut Decoder<'a>,
    first: bool,
}

impl<'de> de::MapAccess<'de> for Entries<'_, '_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        let comma = !self.first && self.de.lexer.try_comma();
        if !self.de.lexer.can_consume_value() {
            if comma {
                return fail("trailing comma before the end of the object");
            }
            return Ok(None);
        }
        if !self.first && !comma {
            return fail("expected comma after the key-value pair");
        }
        self.first = false;
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        self.de.lexer.expect(b':')?;
        if !self.de.lexer.can_consume_value() {
            return fail("value must follow key in a map");
        }
        seed.deserialize(&mut *self.de)
    }
}

/// `decodeObjectIndex`: members with or without commas between them. Of a member named more than once, only the copy
/// this pass reads is handed to serde; the others are read as any JSON.
struct Members<'a, 'b> {
    de: &'b mut Decoder<'a>,
    keys: Option<Vec<Option<String>>>,
    index: usize,
}

impl<'de> de::MapAccess<'de> for Members<'_, '_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        let mut comma = self.de.lexer.try_comma();
        while self.de.lexer.can_consume_value() {
            let key = super::text(&self.de.lexer.string()?);
            self.de.lexer.expect(b':')?;
            self.index += 1;
            let pass = self.de.pass;
            let skipped = self.keys.as_ref().is_some_and(|keys| {
                let copy = keys[..self.index.min(keys.len())]
                    .iter()
                    .flatten()
                    .filter(|k| **k == key)
                    .count();
                let copies = keys.iter().flatten().filter(|k| **k == key).count();
                keys.get(self.index - 1).and_then(Option::as_ref) == Some(&key) && copy != pass.min(copies)
            });
            if !skipped {
                return seed.deserialize(key.into_deserializer()).map(Some);
            }
            tree::read(&mut self.de.lexer)?;
            comma = self.de.lexer.try_comma();
        }
        if comma {
            return fail("trailing comma before the end of the object");
        }
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        seed.deserialize(&mut *self.de)
    }
}

impl de::IntoDeserializer<'_, Error> for Element {
    type Deserializer = ElementReader;

    fn into_deserializer(self) -> ElementReader {
        ElementReader(self)
    }
}

/// A `JsonElement` already read, handed to a type that takes any JSON. Only standard JSON literals have a serde
/// form; another unquoted literal (`TRUE`, `01`, `hello`) is refused.
#[derive(Debug)]
pub struct ElementReader(Element);

impl<'de> de::Deserializer<'de> for ElementReader {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Element::Null => visitor.visit_unit(),
            Element::Literal { content, quoted: true } => visitor.visit_string(content),
            Element::Literal { content, quoted: false } => literal(&content, visitor),
            Element::Array(items) => visitor.visit_seq(de::value::SeqDeserializer::new(items.into_iter())),
            Element::Object(members) => visitor.visit_map(de::value::MapDeserializer::new(members.into_iter())),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Element::Null => visitor.visit_none(),
            other => visitor.visit_some(Self(other)),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

/// An unquoted literal that is standard JSON: `true`, `false` or a number.
fn literal<'de, V: Visitor<'de>>(content: &str, visitor: V) -> Result<V::Value, Error> {
    match content {
        "true" => return visitor.visit_bool(true),
        "false" => return visitor.visit_bool(false),
        _ => {}
    }
    if !super::is_json_number(content) {
        return fail("an unquoted literal that isn't standard JSON");
    }
    if let Ok(n) = content.parse::<u64>() {
        visitor.visit_u64(n)
    } else if let Ok(n) = content.parse::<i64>() {
        visitor.visit_i64(n)
    } else {
        visitor.visit_f64(content.parse::<f64>().map_err(|_| Error("not a number".into()))?)
    }
}
