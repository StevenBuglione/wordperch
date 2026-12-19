use super::Error;
use super::lexer::{Class, Lexer, fail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    Null,
    Literal { content: String, quoted: bool },
    Array(Vec<Self>),
    Object(Vec<(String, Self)>),
}

impl Element {
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Null => Some("null"),
            Self::Literal { content, .. } => Some(content),
            Self::Array(_) | Self::Object(_) => None,
        }
    }
}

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
        Class::Escape
        | Class::Whitespace
        | Class::Comma
        | Class::Colon
        | Class::EndObject
        | Class::EndList
        | Class::Invalid
        | Class::Eof => fail("cannot read a JSON element here"),
    }
}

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
            Class::Other
            | Class::String
            | Class::Escape
            | Class::Whitespace
            | Class::Colon
            | Class::BeginObject
            | Class::BeginList
            | Class::EndList
            | Class::Invalid
            | Class::Eof => return fail("expected end of the object or comma"),
        }
    }
    match last {
        Class::BeginObject => lexer.expect(b'}')?,
        Class::Comma => return fail("trailing comma before the end of the object"),
        Class::Other
        | Class::String
        | Class::Escape
        | Class::Whitespace
        | Class::Colon
        | Class::EndObject
        | Class::BeginList
        | Class::EndList
        | Class::Invalid
        | Class::Eof => {}
    }
    Ok(Element::Object(members))
}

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
        Class::Other
        | Class::String
        | Class::Escape
        | Class::Whitespace
        | Class::Colon
        | Class::BeginObject
        | Class::EndObject
        | Class::EndList
        | Class::Invalid
        | Class::Eof => {}
    }
    Ok(Element::Array(items))
}
