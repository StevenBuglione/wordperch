use roxmltree::{Document, Node, ParsingOptions};

mod charsets;
mod declaration;
mod java_names;
mod multibyte;
mod names;
mod reader;

use declaration::{Declaration, read_declaration};
use reader::{Reader, detect, java_reader, read, switch};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum XmlError {
    #[error("malformed {0} input")]
    Malformed(&'static str),
    #[error("unsupported encoding {0}")]
    Encoding(String),
    #[error("bad XML declaration: {0}")]
    Declaration(&'static str),
    #[error("{0}")]
    Parse(String),
}

#[derive(Debug)]
pub struct Xml<'a, 'input> {
    pub document: &'a Document<'input>,
    stand_ins: bool,
}

const STAND_IN: u32 = 0x10_FF00;

pub fn with_document<T>(bytes: &[u8], read: impl FnOnce(&Xml<'_, '_>) -> T) -> Result<T, XmlError> {
    let (text, version) = decode(bytes)?;
    let (text, stand_ins) = if version.as_deref() == Some("1.1") {
        xml11(&text)?
    } else {
        (text, false)
    };
    let options = ParsingOptions {
        allow_dtd: false,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(&text, options).map_err(|e| XmlError::Parse(e.to_string()))?;
    check(&document, version.as_deref() == Some("1.1"))?;
    Ok(read(&Xml {
        document: &document,
        stand_ins,
    }))
}

pub fn with_document_without_namespaces<T>(bytes: &[u8], read: impl FnOnce(&Xml<'_, '_>) -> T) -> Result<T, XmlError> {
    let (text, version) = decode(bytes)?;
    let xml11_document = version.as_deref() == Some("1.1");
    let (mut text, stand_ins) = if xml11_document { xml11(&text)? } else { (text, false) };
    let mut read = Some(read);
    for _ in 0..64 {
        match attempt(&text, xml11_document, stand_ins, &mut read)? {
            Ok(value) => return Ok(value),
            Err(prefix) => {
                text = declare(&text, &prefix).ok_or_else(|| XmlError::Parse(format!("unknown prefix {prefix}")))?;
            }
        }
    }
    Err(XmlError::Parse("too many undeclared prefixes".into()))
}

fn attempt<T, F: FnOnce(&Xml<'_, '_>) -> T>(
    text: &str,
    xml11_document: bool,
    stand_ins: bool,
    read: &mut Option<F>,
) -> Result<Result<T, String>, XmlError> {
    let options = ParsingOptions {
        allow_dtd: false,
        ..ParsingOptions::default()
    };
    match Document::parse_with_options(text, options) {
        Ok(document) => {
            check(&document, xml11_document)?;
            let read = read.take().ok_or_else(|| XmlError::Parse("read twice".into()))?;
            Ok(Ok(read(&Xml {
                document: &document,
                stand_ins,
            })))
        }
        Err(roxmltree::Error::UnknownNamespace(prefix, _)) => Ok(Err(prefix)),
        Err(e) => Err(XmlError::Parse(e.to_string())),
    }
}

fn declare(text: &str, prefix: &str) -> Option<String> {
    let mut at = 0;
    let start = loop {
        let open = at + text[at..].find('<')?;
        let rest = &text[open..];
        at = if rest.starts_with("<?") {
            open + rest.find("?>")? + 2
        } else if rest.starts_with("<!--") {
            open + rest.find("-->")? + 3
        } else if rest.starts_with("<!") {
            open + rest.find('>')? + 1
        } else {
            break open;
        };
    };
    let name_end = start + text[start..].find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
    Some(format!(
        "{} xmlns:{prefix}=\"urn:wordperch:undeclared:{prefix}\"{}",
        &text[..name_end],
        &text[name_end..]
    ))
}

impl<'a, 'input> Xml<'a, 'input> {
    pub fn elements_by_tag_name(&self, name: &'a str) -> impl Iterator<Item = Node<'a, 'input>> {
        let input = self.document.input_text();
        self.document
            .root_element()
            .descendants()
            .skip(1)
            .filter(move |n| n.is_element() && qualified_name(input, *n) == name)
    }

    pub fn elements_by_tag_name_ns(
        &self,
        namespace: &'a str,
        local: &'a str,
    ) -> impl Iterator<Item = Node<'a, 'input>> {
        self.document.root_element().descendants().skip(1).filter(move |n| {
            n.is_element() && n.tag_name().namespace() == Some(namespace) && n.tag_name().name() == local
        })
    }

    pub fn attribute(&self, node: Node<'_, '_>, name: &str) -> String {
        let value = node
            .attributes()
            .find(|a| a.namespace().is_none() && a.name() == name)
            .map_or("", |a| a.value());
        self.restore(value)
    }

    pub fn attribute_ns(&self, node: Node<'_, '_>, namespace: &str, name: &str) -> String {
        self.restore(node.attribute((namespace, name)).unwrap_or_default())
    }

    pub fn text_content(&self, node: Node<'_, '_>) -> String {
        let text: String = node
            .descendants()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect();
        self.restore(&text)
    }

    pub fn text(&self, node: Node<'_, '_>) -> String {
        self.restore(node.text().unwrap_or_default())
    }

    pub fn dom_attributes(&self, node: Node<'_, '_>) -> Vec<(String, String, String)> {
        let input = self.document.input_text();
        let mut all: Vec<(String, String, String)> = node
            .attributes()
            .map(|a| {
                (
                    input[a.range_qname()].to_owned(),
                    a.name().to_owned(),
                    self.restore(a.value()),
                )
            })
            .collect();
        for qname in declarations(&input[node.range().start..]) {
            let prefix = qname.strip_prefix("xmlns:");
            let uri = node.lookup_namespace_uri(prefix).unwrap_or_default();
            all.push((
                qname.to_owned(),
                prefix.unwrap_or("xmlns").to_owned(),
                self.restore(uri),
            ));
        }
        all.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
        all
    }

    fn restore(&self, text: &str) -> String {
        if !self.stand_ins {
            return text.to_owned();
        }
        text.chars()
            .map(|c| match u32::from(c).checked_sub(STAND_IN) {
                Some(code @ 1..=0x1F) => char::from_u32(code).unwrap_or(c),
                _ => c,
            })
            .collect()
    }
}

fn declarations(tag: &str) -> Vec<&str> {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let mut found = Vec::new();
    let mut rest = tag[1..].trim_start_matches(|c: char| !is_space(c) && c != '>' && c != '/');
    loop {
        rest = rest.trim_start_matches(is_space);
        if rest.is_empty() || rest.starts_with('>') || rest.starts_with('/') {
            return found;
        }
        let Some(eq) = rest.find('=') else {
            return found;
        };
        let name = rest[..eq].trim_end_matches(is_space);
        if name == "xmlns" || name.starts_with("xmlns:") {
            found.push(name);
        }
        let value = rest[eq + 1..].trim_start_matches(is_space);
        let Some(quote) = value.chars().next() else {
            return found;
        };
        let Some(end) = value[1..].find(quote) else {
            return found;
        };
        rest = &value[end + 2..];
    }
}

fn qualified_name<'i>(input: &'i str, node: Node<'_, '_>) -> &'i str {
    let tag = &input[node.range().start + 1..];
    &tag[..tag
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(tag.len())]
}

fn check(document: &Document<'_>, xml11: bool) -> Result<(), XmlError> {
    const MAX_NAME: usize = 1000;
    const MAX_ATTRIBUTES: usize = 10_000;
    let limit = || XmlError::Parse("a secure-processing limit".into());
    for node in document.descendants() {
        if node.is_pi() && node.pi().is_some_and(|pi| pi.target.eq_ignore_ascii_case("xml")) {
            return Err(XmlError::Parse("a processing instruction named xml".into()));
        }
        if !xml11 && !fourth_edition_names(node) {
            return Err(XmlError::Parse("a name outside the XML 1.0 fourth edition".into()));
        }
        if !node.is_element() {
            continue;
        }
        if node.tag_name().name().chars().count() > MAX_NAME || node.attributes().len() > MAX_ATTRIBUTES {
            return Err(limit());
        }
        if node.attributes().any(|a| a.name().chars().count() > MAX_NAME) {
            return Err(limit());
        }
    }
    Ok(())
}

fn fourth_edition_names(node: Node<'_, '_>) -> bool {
    if let Some(pi) = node.pi() {
        return names::is_name(pi.target);
    }
    if !node.is_element() {
        return true;
    }
    names::is_name(node.tag_name().name())
        && node.attributes().all(|a| names::is_name(a.name()))
        && node.namespaces().all(|ns| ns.name().is_none_or(names::is_name))
}

fn xml11(text: &str) -> Result<(String, bool), XmlError> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\u{85}') => {
                chars.next();
                out.push('\n');
            }
            '\u{85}' | '\u{2028}' => out.push('\n'),
            '\u{1}'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{7F}'..='\u{84}' | '\u{86}'..='\u{9F}' => {
                return Err(XmlError::Parse("a restricted character in XML 1.1".into()));
            }
            c => out.push(c),
        }
    }
    let taken = out.chars().any(|c| (STAND_IN..STAND_IN + 0x20).contains(&u32::from(c)));
    if taken || !out.contains("&#") {
        return Ok((out, false));
    }
    Ok((park_control_references(&out), true))
}

fn park_control_references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let (digits, radix) = match after.strip_prefix('x') {
            Some(hex) => (hex, 16),
            None => (after, 10),
        };
        let end = digits.find(';');
        let value = end.and_then(|end| u32::from_str_radix(&digits[..end], radix).ok());
        match (value, end) {
            (Some(code @ 1..=0x1F), Some(end)) if !matches!(code, 0x9 | 0xA | 0xD) => {
                out.push(char::from_u32(STAND_IN + code).unwrap_or('\u{FFFD}'));
                rest = &digits[end + 1..];
            }
            _ => {
                out.push_str("&#");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn decode(bytes: &[u8]) -> Result<(String, Option<String>), XmlError> {
    let (first, skip, detected) = detect(bytes)?;
    let body = bytes.get(skip..).unwrap_or_default();
    let Some((declaration, used)) = read_declaration(body, first)? else {
        return Ok((read(first, body)?, None));
    };
    let fields = Declaration::parse(&declaration)?;
    let reader = match &fields.encoding {
        Some(encoding) => switch(first, detected, encoding)?,
        None => first,
    };
    let mut text = String::from(" ");
    text.push_str(&read(reader, body.get(used..).unwrap_or_default())?);
    Ok((text, Some(fields.version)))
}

pub fn java_decode(name: &str, bytes: &[u8]) -> Option<String> {
    Some(match java_reader(name)? {
        Reader::Multi(charset) => multibyte::decode(charset, bytes),
        reader @ (Reader::Utf8
        | Reader::Utf16 { .. }
        | Reader::JavaUtf16 { .. }
        | Reader::JavaUtf8
        | Reader::JavaAscii
        | Reader::Ucs4 { .. }
        | Reader::Ascii
        | Reader::Single(_)) => read(reader, bytes).ok()?,
    })
}

pub fn java_charset(name: &str) -> Option<&'static str> {
    java_names::canonical(&name.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(bytes: &[u8]) -> Result<String, XmlError> {
        with_document(bytes, |xml| xml.text_content(xml.document.root_element()))
    }

    #[test]
    fn encodings_switch_after_the_declaration_as_xerces_switches_them() {
        let latin = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><r>\xe9z</r>";
        assert_eq!(title(latin).unwrap(), "\u{e9}z");
        let lower = b"<?xml version = \"1.0\"  encoding= 'latin1' standalone=\"no\" ?><r>\xe9</r>";
        assert_eq!(title(lower).unwrap(), "\u{e9}");
        let cp1252 = b"<?xml version=\"1.0\" encoding=\"windows-1252\"?><r>\x80\x81</r>";
        assert_eq!(title(cp1252).unwrap(), "\u{20ac}\u{fffd}");
        assert!(title(b"<?xml version=\"1.0\" encoding=\"ASCII\"?><r>\xe9</r>").is_err());
        let mut be = b"<?xml version=\"1.0\" encoding=\"UTF-16BE\"?>".to_vec();
        be.extend("<r>\u{e9}</r>".encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(title(&be).unwrap(), "\u{e9}");
        let mut broken = b"<?xml version=\"1.0\" encoding=\"UTF-16LE\"?>".to_vec();
        broken.extend("<r>a".encode_utf16().flat_map(u16::to_le_bytes));
        broken.extend([0x00, 0xD8]);
        broken.extend("b</r>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(title(&broken).unwrap(), "a\u{fffd}");
        let ucs4: Vec<u8> = "<r>\u{e9}</r>"
            .chars()
            .flat_map(|c| u32::from(c).to_le_bytes())
            .collect();
        assert_eq!(title(&ucs4).unwrap(), "\u{e9}");
    }

    #[test]
    fn xerces_refuses_what_it_refuses() {
        for bad in [
            &b"<r>a\xc1\x81b</r>"[..],
            b"<r>a\xe0\x80\x80b</r>",
            b"<r>a\xed\xa0\x80b</r>",
            b"<r>a\xf4\x90\x80\x80b</r>",
            b"<?xml version=\"1.0\"encoding=\"UTF-8\"?><r>a</r>",
            b"<?xml version=\"1.2\"?><r>a</r>",
            b"<?xml encoding=\"UTF-8\"?><r>a</r>",
            b" <?xml version=\"1.0\"?><r>a</r>",
            b"<?xml version=\"1.0\"?><?xml version=\"1.0\"?><r>a</r>",
            b"<?xml version=\"1.0\"?><r><?XML x?></r>",
            b"<?xml version=\"1.1\"?><r>\x7f</r>",
        ] {
            assert!(title(bad).is_err(), "{}", String::from_utf8_lossy(bad));
        }
        assert_eq!(title(b"<?xml-stylesheet href=\"a\"?><r>a</r>").unwrap(), "a");
    }

    #[test]
    fn xml_1_1_has_its_own_line_ends_and_control_references() {
        let doc = b"<?xml version=\"1.1\"?><r a=\"x&#x1;y\">a\r\xc2\x85b\r\nc\rd\xe2\x80\xa8e&#x1;&#x85;</r>";
        let (text, a) = with_document(doc, |xml| {
            let root = xml.document.root_element();
            (xml.text_content(root), xml.attribute(root, "a"))
        })
        .unwrap();
        assert_eq!(text, "a\nb\nc\nd\ne\u{1}\u{85}");
        assert_eq!(a, "x\u{1}y");
        assert_eq!(
            title(b"<?xml version=\"1.0\"?><r>a\r\xc2\x85b</r>").unwrap(),
            "a\n\u{85}b"
        );
    }
}
