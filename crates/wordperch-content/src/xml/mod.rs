//! XML as the JDK's Xerces reads it for the Kotlin server (`DocumentBuilderFactory`, namespace-aware, secure
//! processing on, DOCTYPE refused): the EPUB container and package files now, FB2 next.
//!
//! The bytes are decoded as `XMLEntityManager` and `XMLEntityScanner` decode them, then parsed by roxmltree:
//! - a byte order mark or the first four bytes pick the reader for the declaration (UTF-8, UTF-16 or UCS-4); the
//!   declared encoding picks the reader for everything after `?>`, unless it is exactly the one detected, or the
//!   document is UTF-16 and says `UTF-16`;
//! - UTF-8 is Xerces's own strict reader; US-ASCII and its aliases refuse any byte from 0x80 up; every single-byte
//!   charset Xerces names ([`charsets`]: ISO-8859-x, windows-125x, KOI8-R, the IBM PC and EBCDIC code pages) is
//!   Java's table, U+FFFD where it has no character; EBCDIC is recognised from its first four bytes; a declared
//!   `UTF-16`, `UTF-16BE` or `UTF-16LE` after an 8-bit declaration is Java's decoder, which reads a byte order
//!   mark and replaces broken surrogates with U+FFFD;
//! - the multi-byte Java charsets Xerces names (`Shift_JIS`, `windows-31j`, EUC-JP, EUC-KR, GB2312, GBK, GB18030,
//!   Big5, ISO-2022-JP, -KR and -CN, JIS X 0208 and 0212) are Java's decoders ([`multibyte`]);
//! - a name Xerces's map lacks goes to Java as it is (the JDK's Xerces allows Java encoding names): any name or
//!   alias of a Java charset ([`java_names`]) reads the document in it, UTF-8 and US-ASCII included, with Java's
//!   replacements. The Java charsets with no decoder here are refused ([`XmlError::Encoding`]) where Kotlin reads
//!   them: Big5-HKSCS, EUC-TW, ISO-2022-JP-2 and the other `x-` multi-byte charsets, the IBM double-byte code
//!   pages, UTF-32 and CESU-8;
//! - XML 1.1 documents have NEL and U+2028 as line ends, refuse the restricted control characters written out and
//!   accept them as character references;
//! - XML 1.0 names follow the fourth edition's character tables ([`names`]), as Xerces's do;
//! - names longer than 1000 characters and elements with more than 10 000 attributes are refused, as secure
//!   processing refuses them, and so is a processing instruction named `xml` in any case.

use roxmltree::{Document, Node, ParsingOptions};

mod charsets;
mod java_names;
mod multibyte;
mod names;

/// Why Xerces would not read a document (a `SAXException` or an `IOException`).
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

/// How the bytes after the declaration (or the whole document) are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// Xerces's `UTF8Reader`.
    Utf8,
    /// Xerces's `UTF16Reader`: an unpaired surrogate is an error.
    Utf16 { big_endian: bool },
    /// Java's `UTF-16` decoders: broken surrogates replaced, and, unless the charset fixes the order
    /// (`UTF-16BE`, `UTF-16LE`), a byte order mark read.
    JavaUtf16 { big_endian: bool, bom: bool },
    /// Java's `UTF-8` decoder (a Java name such as `UTF8`), bad sequences replaced.
    JavaUtf8,
    /// Java's `US-ASCII` decoder (a Java name such as `ascii7`): U+FFFD for each byte from 0x80 up.
    JavaAscii,
    /// A multi-byte Java charset.
    Multi(multibyte::Charset),
    /// Xerces's `UCSReader` for UCS-4: each four bytes truncated to one UTF-16 unit.
    Ucs4 { big_endian: bool },
    /// Xerces's `ASCIIReader`: any byte from 0x80 up is an error.
    Ascii,
    /// A single-byte Java charset.
    Single(&'static charsets::Table),
}

/// A parsed document, and whether XML 1.1 control characters stand in for themselves as private-use characters.
#[derive(Debug)]
pub struct Xml<'a, 'input> {
    pub document: &'a Document<'input>,
    stand_ins: bool,
}

/// Where XML 1.1 character references to C0 controls (which roxmltree refuses) are parked: U+10FF00 plus the
/// control's code.
const STAND_IN: u32 = 0x10_FF00;

/// Parses `bytes` and hands the document to `read`.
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

/// Parses `bytes` as Xerces does with namespaces off (`ComicInfo.xml`): a prefix no one declares is only part of a
/// name, so it is declared here, on the document element, for roxmltree. A colon Xerces would take in other places
/// (`a:b:c`, `xmlns:p=""`) is still refused.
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

/// One parse: the answer, or the prefix no one declared.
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

/// `text` with `prefix` declared on its document element, after the element's name.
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
    /// `getElementsByTagName(name)` on the document element with namespaces off: its descendants whose name, as
    /// written with any prefix, is `name`.
    pub fn elements_by_tag_name(&self, name: &'a str) -> impl Iterator<Item = Node<'a, 'input>> {
        let input = self.document.input_text();
        self.document
            .root_element()
            .descendants()
            .skip(1)
            .filter(move |n| n.is_element() && qualified_name(input, *n) == name)
    }

    /// `getElementsByTagNameNS(namespace, local)` on the document element: its descendants, in document order.
    pub fn elements_by_tag_name_ns(
        &self,
        namespace: &'a str,
        local: &'a str,
    ) -> impl Iterator<Item = Node<'a, 'input>> {
        self.document.root_element().descendants().skip(1).filter(move |n| {
            n.is_element() && n.tag_name().namespace() == Some(namespace) && n.tag_name().name() == local
        })
    }

    /// `Element.getAttribute(name)`: an attribute without a namespace, or the empty string.
    pub fn attribute(&self, node: Node<'_, '_>, name: &str) -> String {
        let value = node
            .attributes()
            .find(|a| a.namespace().is_none() && a.name() == name)
            .map_or("", |a| a.value());
        self.restore(value)
    }

    /// `Node.getTextContent()`: every text and CDATA node under `node`, in order.
    pub fn text_content(&self, node: Node<'_, '_>) -> String {
        let text: String = node
            .descendants()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect();
        self.restore(&text)
    }

    /// `Node.getNodeValue()` of a text or CDATA node.
    pub fn text(&self, node: Node<'_, '_>) -> String {
        self.restore(node.text().unwrap_or_default())
    }

    /// An element's attributes as Xerces's `NamedNodeMap` lists them, namespace declarations included: sorted by
    /// qualified name, as `(qualified name, local name, value)`.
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

/// The namespace declarations (`xmlns` and `xmlns:p`) written in the start tag `tag` begins with, which roxmltree
/// keeps apart from the attributes. The tag is well formed: roxmltree has parsed it.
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

/// An element's name as written: the text after its `<` up to a space, `/` or `>`.
fn qualified_name<'i>(input: &'i str, node: Node<'_, '_>) -> &'i str {
    let tag = &input[node.range().start + 1..];
    &tag[..tag
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(tag.len())]
}

/// What Xerces refuses that roxmltree takes: over-long names, too many attributes, `<?XML ...?>`.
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

/// Whether the names `node` carries are XML 1.0 names to Xerces: its own, its attributes' and the prefixes in
/// scope (each declared by an attribute somewhere above).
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

/// XML 1.1: line ends (`#xD #x85`, `#x85`, `#x2028`) as line feeds, restricted characters written out refused, and
/// character references to C0 controls parked as stand-ins. Without room for stand-ins the references stay, and
/// roxmltree refuses them.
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

/// `&#N;` and `&#xN;` naming U+0001 to U+001F (except tab, line feed and carriage return) as stand-ins. Outside
/// markup a reference is only ever text or an attribute value, so every match is one.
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

/// The document as text, and the version its declaration gives. The declaration itself becomes one space, so
/// roxmltree refuses a second one as Xerces does.
fn decode(bytes: &[u8]) -> Result<(String, Option<String>), XmlError> {
    let (first, skip, detected) = detect(bytes)?;
    let body = &bytes[skip..];
    let Some((declaration, used)) = read_declaration(body, first)? else {
        return Ok((read(first, body)?, None));
    };
    let fields = Declaration::parse(&declaration)?;
    let reader = match &fields.encoding {
        Some(encoding) => switch(first, detected, encoding)?,
        None => first,
    };
    let mut text = String::from(" ");
    text.push_str(&read(reader, &body[used..])?);
    Ok((text, Some(fields.version)))
}

/// `getEncodingInfo`: the reader the first bytes call for, how many bytes of byte order mark to skip, and the
/// encoding name Xerces records for the entity.
fn detect(bytes: &[u8]) -> Result<(Reader, usize, &'static str), XmlError> {
    let utf16 = |big_endian| Reader::Utf16 { big_endian };
    let ucs4 = |big_endian| Reader::Ucs4 { big_endian };
    let ebcdic = || XmlError::Encoding("CP037".into());
    Ok(match bytes {
        [0xFE, 0xFF, ..] => (utf16(true), 2, "UTF-16BE"),
        [0xFF, 0xFE, ..] => (utf16(false), 2, "UTF-16LE"),
        [0xEF, 0xBB, 0xBF, ..] => (Reader::Utf8, 3, "UTF-8"),
        [0x00, 0x00, 0x00, 0x3C, ..] => (ucs4(true), 0, "ISO-10646-UCS-4"),
        [0x3C, 0x00, 0x00, 0x00, ..] => (ucs4(false), 0, "ISO-10646-UCS-4"),
        [0x00, 0x00, 0x3C, 0x00, ..] | [0x00, 0x3C, 0x00, 0x00, ..] => {
            return Err(XmlError::Encoding("UCS-4 in an unusual byte order".into()));
        }
        [0x00, 0x3C, 0x00, 0x3F, ..] => (utf16(true), 0, "UTF-16BE"),
        [0x3C, 0x00, 0x3F, 0x00, ..] => (utf16(false), 0, "UTF-16LE"),
        [0x4C, 0x6F, 0xA7, 0x94, ..] => (
            Reader::Single(charsets::single_byte("CP037").ok_or_else(ebcdic)?),
            0,
            "CP037",
        ),
        _ => (Reader::Utf8, 0, "UTF-8"),
    })
}

/// `XMLEntityScanner.setEncoding` and its `createReader`: the reader for what follows the declaration.
fn switch(current: Reader, detected: &str, declared: &str) -> Result<Reader, XmlError> {
    let upper = declared.to_ascii_uppercase();
    let unsupported = || Err(XmlError::Encoding(declared.to_owned()));
    if detected == declared {
        return Ok(current);
    }
    if matches!(current, Reader::Utf16 { .. }) && (upper == "UTF-16" || upper == "ISO-10646-UCS-2") {
        // A UCS-2 reader in the same byte order reads the same units.
        return Ok(current);
    }
    match upper.as_str() {
        "UTF-8" => return Ok(Reader::Utf8),
        "US-ASCII" => return Ok(Reader::Ascii),
        "ISO-10646-UCS-4" | "ISO-10646-UCS-2" => return unsupported(),
        _ => {}
    }
    let mut chars = declared.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !valid {
        return unsupported();
    }
    Ok(match upper.as_str() {
        "ISO-IR-6" | "ANSI_X3.4-1968" | "ANSI_X3.4-1986" | "ASCII" | "CSASCII" | "ISO646-US" | "US" | "IBM367"
        | "CP367" | "IBM-367" => Reader::Ascii,
        // `UTF-16`, `UnicodeBig` and `UnicodeLittle`.
        "UTF-16" | "UTF-16BE" => Reader::JavaUtf16 {
            big_endian: true,
            bom: true,
        },
        "UTF-16LE" => Reader::JavaUtf16 {
            big_endian: false,
            bom: true,
        },
        name => match charsets::single_byte(name) {
            Some(table) => Reader::Single(table),
            // A multi-byte charset Xerces names, or, past its map, the name as the document gives it.
            None => match java_reader(xerces_multi_byte(name).unwrap_or(declared)) {
                Some(reader) => reader,
                None => return unsupported(),
            },
        },
    })
}

/// The Java name `EncodingMap` gives a multi-byte IANA name (upper-cased).
fn xerces_multi_byte(name: &str) -> Option<&'static str> {
    Some(match name {
        "BIG5" | "CSBIG5" => "Big5",
        "EUC-JP" | "CSEUCPKDFMTJAPANESE" | "EXTENDED_UNIX_CODE_PACKED_FORMAT_FOR_JAPANESE" => "EUCJIS",
        "EUC-KR" | "CSEUCKR" => "KSC5601",
        "KS_C_5601-1987" | "ISO-IR-149" | "KS_C_5601-1989" | "KSC_5601" | "KOREAN" | "CSKSC56011987" => {
            "KS_C_5601-1987"
        }
        "GB2312" | "CSGB2312" => "GB2312",
        "ISO-2022-JP" | "CSISO2022JP" => "JIS",
        "ISO-2022-KR" | "CSISO2022KR" => "ISO2022KR",
        "ISO-2022-CN" => "ISO2022CN",
        "X0208" | "ISO-IR-87" | "CSISO87JISX0208" => "JIS0208",
        "X0212" | "ISO-IR-159" | "CSISO159JISX02121990" => "JIS0212",
        "GB18030" => "GB18030",
        "GBK" | "CP936" | "MS936" | "WINDOWS-936" => "GBK",
        "SHIFT_JIS" | "CSSHIFTJIS" | "MS_KANJI" => "SJIS",
        "WINDOWS-31J" | "CSWINDOWS31J" => "MS932",
        // Java has no `CP924`.
        "IBM00924" | "CP00924" | "CCSID00924" | "EBCDIC-LATIN9--EURO" | "IBM-924" => "CP924",
        _ => return None,
    })
}

/// The reader for what `Charset.forName(name)` finds, when it is a charset decoded here.
fn java_reader(name: &str) -> Option<Reader> {
    let canonical = java_names::canonical(&name.to_ascii_uppercase())?;
    Some(match canonical {
        "UTF-8" => Reader::JavaUtf8,
        "US-ASCII" => Reader::JavaAscii,
        "UTF-16" => Reader::JavaUtf16 {
            big_endian: true,
            bom: true,
        },
        "x-UTF-16LE-BOM" => Reader::JavaUtf16 {
            big_endian: false,
            bom: true,
        },
        "UTF-16BE" => Reader::JavaUtf16 {
            big_endian: true,
            bom: false,
        },
        "UTF-16LE" => Reader::JavaUtf16 {
            big_endian: false,
            bom: false,
        },
        _ => match multibyte::Charset::java(canonical) {
            Some(charset) => Reader::Multi(charset),
            None => Reader::Single(
                charsets::single_byte(&canonical.to_ascii_uppercase())
                    .or_else(|| java_names::single_byte(canonical))?,
            ),
        },
    })
}

/// `bytes` decoded by the Java charset of this name or alias, as an `InputStreamReader` decodes them; `None` for a
/// charset not decoded here.
pub fn java_decode(name: &str, bytes: &[u8]) -> Option<String> {
    Some(match java_reader(name)? {
        Reader::Multi(charset) => multibyte::decode(charset, bytes),
        reader => read(reader, bytes).ok()?,
    })
}

/// The canonical name of the Java charset a name or alias stands for, whether or not it is decoded here.
pub fn java_charset(name: &str) -> Option<&'static str> {
    java_names::canonical(&name.to_ascii_uppercase())
}

/// The XML declaration, read with the first reader, and how many bytes it takes; `None` without one.
fn read_declaration(body: &[u8], reader: Reader) -> Result<Option<(String, usize)>, XmlError> {
    let width = match reader {
        Reader::Utf16 { .. } => 2,
        Reader::Ucs4 { .. } => 4,
        _ => 1,
    };
    let unit = |at: usize| -> Option<u32> {
        let b = body.get(at * width..at * width + width)?;
        Some(match reader {
            Reader::Utf16 { big_endian: true } | Reader::Ucs4 { big_endian: true } => {
                b.iter().fold(0, |v, &x| v << 8 | u32::from(x))
            }
            Reader::Utf16 { .. } | Reader::Ucs4 { .. } => b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)),
            Reader::Single(table) => u32::from(table.char(b[0])),
            _ => u32::from(b[0]),
        })
    };
    let starts = "<?xml".chars().enumerate().all(|(i, c)| unit(i) == Some(u32::from(c)));
    // `<?xml` then a space: anything else is a processing instruction, or broken.
    if !starts || !matches!(unit(5), Some(0x20 | 0x9 | 0xA | 0xD)) {
        return Ok(None);
    }
    let mut at = 6;
    while let Some(u) = unit(at) {
        if u == u32::from(b'?') && unit(at + 1) == Some(u32::from(b'>')) {
            let end = (at + 2) * width;
            return Ok(Some((read(reader, &body[..end])?, end)));
        }
        at += 1;
    }
    Err(XmlError::Declaration("unterminated"))
}

/// The pseudo-attributes of an XML declaration, in the order and form `scanXMLDeclOrTextDecl` requires.
struct Declaration {
    version: String,
    encoding: Option<String>,
}

const XML_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

impl Declaration {
    fn parse(text: &str) -> Result<Self, XmlError> {
        let inner = text
            .strip_prefix("<?xml")
            .and_then(|t| t.strip_suffix("?>"))
            .ok_or(XmlError::Declaration("form"))?;
        let fields = Self::fields(inner)?;
        let names: Vec<&str> = fields.iter().map(|(n, _)| *n).collect();
        let order_ok = matches!(
            names.as_slice(),
            ["version"] | ["version", "encoding" | "standalone"] | ["version", "encoding", "standalone"]
        );
        if !order_ok {
            return Err(XmlError::Declaration("pseudo-attributes"));
        }
        let version = fields[0].1;
        if version != "1.0" && version != "1.1" {
            return Err(XmlError::Declaration("version"));
        }
        if let Some((_, standalone)) = fields.iter().find(|(n, _)| *n == "standalone")
            && *standalone != "yes"
            && *standalone != "no"
        {
            return Err(XmlError::Declaration("standalone"));
        }
        Ok(Self {
            version: version.to_owned(),
            encoding: fields
                .iter()
                .find(|(n, _)| *n == "encoding")
                .map(|(_, v)| (*v).to_owned()),
        })
    }

    /// `name = 'value'` pairs, each after at least one space.
    fn fields(inner: &str) -> Result<Vec<(&str, &str)>, XmlError> {
        let mut rest = inner;
        let mut fields = Vec::new();
        loop {
            let trimmed = rest.trim_start_matches(XML_SPACE);
            if trimmed.is_empty() {
                return Ok(fields);
            }
            if trimmed.len() == rest.len() {
                return Err(XmlError::Declaration("space required"));
            }
            let (name, after) = trimmed
                .split_once('=')
                .ok_or(XmlError::Declaration("pseudo-attribute"))?;
            let after = after.trim_start_matches(XML_SPACE);
            let quote = after
                .chars()
                .next()
                .filter(|q| matches!(q, '"' | '\''))
                .ok_or(XmlError::Declaration("quote"))?;
            let end = after[1..].find(quote).ok_or(XmlError::Declaration("quote"))? + 1;
            fields.push((name.trim_end_matches(XML_SPACE), &after[1..end]));
            rest = &after[end + 1..];
        }
    }
}

fn read(reader: Reader, bytes: &[u8]) -> Result<String, XmlError> {
    match reader {
        Reader::Utf8 => xerces_utf8(bytes),
        Reader::Ascii if bytes.is_ascii() => Ok(bytes.iter().map(|&b| char::from(b)).collect()),
        Reader::Ascii => Err(XmlError::Malformed("US-ASCII")),
        Reader::Single(table) => Ok(table.decode(bytes)),
        Reader::Utf16 { big_endian } => {
            if !bytes.len().is_multiple_of(2) {
                return Err(XmlError::Malformed("UTF-16"));
            }
            let units = bytes.as_chunks::<2>().0.iter().map(|b| unit16(b, big_endian));
            // An unpaired surrogate is an invalid character to Xerces's scanner.
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| XmlError::Malformed("UTF-16"))
        }
        Reader::JavaUtf16 { big_endian, bom } => Ok(java_utf16(bytes, big_endian, bom)),
        Reader::JavaUtf8 => Ok(crate::java::text::decode_utf8(bytes)),
        Reader::JavaAscii => Ok(bytes
            .iter()
            .map(|&b| if b.is_ascii() { char::from(b) } else { '\u{FFFD}' })
            .collect()),
        Reader::Multi(charset) => Ok(multibyte::decode(charset, bytes)),
        Reader::Ucs4 { big_endian } => {
            if !bytes.len().is_multiple_of(4) {
                // `UCSReader` pads the last character with NULs, which no document may hold.
                return Err(XmlError::Malformed("UCS-4"));
            }
            // The low two bytes, as Java's `(char)` cast keeps them.
            let units = bytes.as_chunks::<4>().0.iter().map(|b| {
                if big_endian {
                    u16::from_be_bytes([b[2], b[3]])
                } else {
                    u16::from_le_bytes([b[0], b[1]])
                }
            });
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| XmlError::Malformed("UCS-4"))
        }
    }
}

fn unit16(b: &[u8], big_endian: bool) -> u16 {
    if big_endian {
        u16::from_be_bytes([b[0], b[1]])
    } else {
        u16::from_le_bytes([b[0], b[1]])
    }
}

/// Java's `UTF-16` decoders with replacement (`sun.nio.cs.UnicodeDecoder`): for `UTF-16` (`UnicodeBig`) and
/// `UnicodeLittle` a leading byte order mark decides the order, `UTF-16BE` and `UTF-16LE` keep it; a high surrogate not followed by a low one is replaced together
/// with what follows it, as one four-byte malformed sequence; a stray low surrogate or a last odd byte is one
/// U+FFFD.
fn java_utf16(bytes: &[u8], default_big_endian: bool, bom: bool) -> String {
    let mut big_endian = default_big_endian;
    let mut i = 0;
    match bytes {
        [0xFE, 0xFF, ..] if bom => (big_endian, i) = (true, 2),
        [0xFF, 0xFE, ..] if bom => (big_endian, i) = (false, 2),
        _ => {}
    }
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2);
    while i + 1 < bytes.len() {
        let c = unit16(&bytes[i..i + 2], big_endian);
        if (0xD800..0xDC00).contains(&c) {
            if i + 4 > bytes.len() {
                units.push(0xFFFD);
                i = bytes.len();
                break;
            }
            let c2 = unit16(&bytes[i + 2..i + 4], big_endian);
            if (0xDC00..0xE000).contains(&c2) {
                units.extend([c, c2]);
            } else {
                units.push(0xFFFD);
            }
            i += 4;
        } else if (0xDC00..0xE000).contains(&c) {
            units.push(0xFFFD);
            i += 2;
        } else {
            units.push(c);
            i += 2;
        }
    }
    if i < bytes.len() {
        units.push(0xFFFD);
    }
    String::from_utf16_lossy(&units)
}

/// Xerces's `UTF8Reader`: no overlong forms, no encoded surrogates, nothing past U+10FFFF.
fn xerces_utf8(bytes: &[u8]) -> Result<String, XmlError> {
    let bad = || XmlError::Malformed("UTF-8");
    let byte = |at: usize| bytes.get(at).copied().ok_or_else(bad);
    let continuation = |b: u8| b & 0xC0 == 0x80;
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let (c, used) = if b0 < 0x80 {
            (u32::from(b0), 1)
        } else if b0 & 0xE0 == 0xC0 && b0 & 0x1E != 0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) {
                return Err(bad());
            }
            ((u32::from(b0) << 6 & 0x7C0) | u32::from(b1 & 0x3F), 2)
        } else if b0 & 0xF0 == 0xE0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) || (b0 == 0xED && b1 >= 0xA0) || (b0 == 0xE0 && b1 < 0xA0) {
                return Err(bad());
            }
            let b2 = byte(i + 2)?;
            if !continuation(b2) {
                return Err(bad());
            }
            (
                (u32::from(b0 & 0x0F) << 12) | (u32::from(b1 & 0x3F) << 6) | u32::from(b2 & 0x3F),
                3,
            )
        } else if b0 & 0xF8 == 0xF0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) || (b0 == 0xF0 && b1 < 0x90) {
                return Err(bad());
            }
            let (b2, b3) = (byte(i + 2)?, byte(i + 3)?);
            if !continuation(b2) || !continuation(b3) {
                return Err(bad());
            }
            let c = (u32::from(b0 & 0x07) << 18)
                | (u32::from(b1 & 0x3F) << 12)
                | (u32::from(b2 & 0x3F) << 6)
                | u32::from(b3 & 0x3F);
            (c, 4)
        } else {
            return Err(bad());
        };
        out.push(char::from_u32(c).ok_or_else(bad)?);
        i += used;
    }
    Ok(out)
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
