//! kotlinx's `JsonTreeReader` in strict mode: a `JsonElement` read wherever a type takes any JSON. An unquoted run of
//! ordinary characters is a literal, whatever it says, and an array goes on reading values after its `]`.

use super::Error;
use super::lexer::{Class, Lexer, fail};

/// A `JsonElement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    /// `JsonNull`: an unquoted `null`.
    Null,
    /// A `JsonLiteral`: a quoted string, or an unquoted run (`1.50`, `true`, `TRUE`, `hello`), with its text.
    Literal {
        content: String,
        quoted: bool,
    },
    Array(Vec<Self>),
    /// A `JsonObject`: a key named twice keeps its first place and its last value, as a `LinkedHashMap` does.
    Object(Vec<(String, Self)>),
}

impl Element {
    /// `JsonPrimitive.content`: a literal's text, or `"null"`; `None` for an array or an object.
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Null => Some("null"),
            Self::Literal { content, .. } => Some(content),
            Self::Array(_) | Self::Object(_) => None,
        }
    }
}

/// `JsonTreeReader.read`.
pub(super) fn read(lexer: &mut Lexer<'_>) -> Result<Element, Error> {
    match lexer.peek() {
        Class::String => Ok(Element::Literal {
            content: super::text(&lexer.string()?),
            quoted: true,
        }),
        Class::Other => {
            let (run, _) = lexer.lenient()?;
            let content = super::text(&run);
            Ok(if content == "null" {
                Element::Null
            } else {
                Element::Literal { content, quoted: false }
            })
        }
        Class::BeginObject => object(lexer),
        Class::BeginList => array(lexer),
        _ => fail("cannot read a JSON element here"),
    }
}

/// `readObject`: commas between members, none leading or trailing.
fn object(lexer: &mut Lexer<'_>) -> Result<Element, Error> {
    let mut last = lexer.next_token();
    if lexer.peek() == Class::Comma {
        return fail("unexpected leading comma");
    }
    let mut members: Vec<(String, Element)> = Vec::new();
    while lexer.can_consume_value() {
        let key = super::text(&lexer.string()?);
        lexer.expect(b':')?;
        let value = read(lexer)?;
        match members.iter_mut().find(|(k, _)| *k == key) {
            Some((_, old)) => *old = value,
            None => members.push((key, value)),
        }
        last = lexer.next_token();
        match last {
            Class::Comma => {}
            Class::EndObject => break,
            _ => return fail("expected end of the object or comma"),
        }
    }
    match last {
        Class::BeginObject => lexer.expect(b'}')?,
        Class::Comma => return fail("trailing comma before the end of the object"),
        _ => {}
    }
    Ok(Element::Object(members))
}

/// `readArray`: after each value a comma or `]`, and values go on being read while one can start.
fn array(lexer: &mut Lexer<'_>) -> Result<Element, Error> {
    let mut last = lexer.next_token();
    if lexer.peek() == Class::Comma {
        return fail("unexpected leading comma");
    }
    let mut items = Vec::new();
    while lexer.can_consume_value() {
        items.push(read(lexer)?);
        last = lexer.next_token();
        if last != Class::Comma && last != Class::EndList {
            return fail("expected end of the array or comma");
        }
    }
    match last {
        Class::BeginList => lexer.expect(b']')?,
        Class::Comma => return fail("trailing comma before the end of the array"),
        _ => {}
    }
    Ok(Element::Array(items))
}
