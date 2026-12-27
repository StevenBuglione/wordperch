use std::fmt::Write as _;

use base64::Engine as _;
use wordperch_core::language::Language;
use wordperch_core::numeric::Saturate as _;
use wordperch_core::{java, utf16};

pub(crate) const ATOM: &str = "http://www.w3.org/2005/Atom";
pub(crate) const OPDS: &str = "http://opds-spec.org/2010/catalog";
pub(crate) const DC: &str = "http://purl.org/dc/terms/";
pub(crate) const SEARCH: &str = "http://a9.com/-/spec/opensearch/1.1/";
pub(crate) const NAVIGATION: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
pub(crate) const ACQUISITION: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";
pub(crate) const SEARCH_TYPE: &str = "application/opensearchdescription+xml";
pub(crate) const EPUB: &str = "application/epub+zip";
pub(crate) const REALM: &str = "Basic realm=\"WordPerch reading apps\", charset=\"UTF-8\"";

pub(crate) fn sign_in(language: Language) -> &'static str {
    language.pick(
        "Sign in with a reading-app password from WordPerch's Settings.\n",
        "Inicia sesión con una contraseña de app de lectura de los Ajustes de WordPerch.\n",
    )
}

pub(crate) fn content_type(kind: &str) -> String {
    format!("{}; charset=utf-8", kind.replace(';', "; "))
}

pub(crate) fn segment(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'*' | b'_') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub(crate) fn book_urn(id: &str) -> String {
    format!("urn:wordperch:book:{}", segment(id))
}

pub(crate) fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|&c| matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{FFFE}' && c != '\u{FFFF}'))
        .collect()
}

fn escape(out: &mut String, value: &str, attribute: bool) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

fn text(out: &mut String, name: &str, value: &str) {
    let _ = write!(out, "<{name}>");
    escape(out, &clean(value), false);
    let _ = write!(out, "</{name}>");
}

fn link(out: &mut String, rel: &str, href: &str, kind: Option<&str>) {
    out.push_str("<link rel=\"");
    escape(out, rel, true);
    out.push_str("\" href=\"");
    escape(out, href, true);
    out.push('"');
    if let Some(kind) = kind {
        out.push_str(" type=\"");
        escape(out, kind, true);
        out.push('"');
    }
    out.push_str("/>");
}

pub(crate) fn number(n: f64) -> String {
    let whole_number = n.is_infinite() || n.fract() == 0.0;
    if whole_number {
        let whole: i64 = n.saturate();
        whole.to_string()
    } else {
        java::double_to_string(n)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Book {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) library: String,
    pub(crate) author: Option<String>,
    pub(crate) series: Option<String>,
    pub(crate) number: Option<f64>,
    pub(crate) year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Navigation {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) about: String,
    pub(crate) target: String,
    pub(crate) kind: String,
    pub(crate) rel: String,
    pub(crate) cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Navigation(Navigation),
    Book(Book),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Feed {
    pub(crate) base: String,
    pub(crate) path: String,
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) kind: String,
    pub(crate) now: i64,
    pub(crate) links: Vec<(String, String, Option<String>)>,
    entries: Vec<Entry>,
}

impl Feed {
    pub(crate) fn new(base: &str, path: &str, id: &str, title: &str, kind: &str, now: i64) -> Self {
        Self {
            base: base.to_owned(),
            path: path.to_owned(),
            id: id.to_owned(),
            title: title.to_owned(),
            kind: kind.to_owned(),
            now,
            links: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub(crate) fn href(&self, relative: &str) -> String {
        format!("{}/opds/{relative}", self.base)
    }

    pub(crate) fn link(&mut self, rel: &str, href: String, kind: Option<&str>) {
        self.links.push((rel.to_owned(), href, kind.map(str::to_owned)));
    }

    pub(crate) fn navigation(&mut self, entry: Navigation) {
        self.entries.push(Entry::Navigation(entry));
    }

    pub(crate) fn book(&mut self, book: Book) {
        self.entries.push(Entry::Book(book));
    }

    pub(crate) fn render(&self) -> String {
        let stamp = java::instant(self.now);
        let mut out = String::with_capacity(1024 + 1024 * self.entries.len());
        let _ = write!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed xmlns=\"{ATOM}\" xmlns:opds=\"{OPDS}\" xmlns:dc=\"{DC}\" \
             xmlns:opensearch=\"{SEARCH}\">"
        );
        text(&mut out, "id", &self.id);
        text(&mut out, "title", &self.title);
        text(&mut out, "updated", &stamp);
        out.push_str("<author><name>WordPerch</name></author>");
        link(&mut out, "self", &self.href(&self.path), Some(&self.kind));
        link(&mut out, "start", &self.href(""), Some(NAVIGATION));
        link(&mut out, "search", &self.href("search.xml"), Some(SEARCH_TYPE));
        for (rel, href, kind) in &self.links {
            link(&mut out, rel, href, kind.as_deref());
        }
        for entry in &self.entries {
            match entry {
                Entry::Navigation(n) => self.write_navigation(&mut out, n, &stamp),
                Entry::Book(b) => self.write_book(&mut out, b, &stamp),
            }
        }
        out.push_str("</feed>");
        out
    }

    fn write_navigation(&self, out: &mut String, n: &Navigation, stamp: &str) {
        out.push_str("<entry>");
        text(out, "title", &n.title);
        text(out, "id", &n.id);
        text(out, "updated", stamp);
        out.push_str("<content type=\"text\">");
        escape(out, &clean(&n.about), false);
        out.push_str("</content>");
        link(out, &n.rel, &self.href(&n.target), Some(&n.kind));
        if let Some(cover) = &n.cover {
            let href = self.href(&format!("books/{}/cover", segment(cover)));
            link(out, "http://opds-spec.org/image", &href, None);
            link(out, "http://opds-spec.org/image/thumbnail", &href, None);
        }
        out.push_str("</entry>");
    }

    fn write_book(&self, out: &mut String, b: &Book, stamp: &str) {
        out.push_str("<entry>");
        text(out, "title", &b.title);
        text(out, "id", &book_urn(&b.id));
        text(out, "updated", stamp);
        if let Some(author) = &b.author {
            out.push_str("<author>");
            text(out, "name", author);
            out.push_str("</author>");
        }
        if let Some(year) = b.year {
            text(out, "dc:issued", &year.to_string());
        }
        let series = b.series.as_ref().map(|name| match b.number {
            Some(n) => format!("{name}, book {}", number(n)),
            None => name.clone(),
        });
        let facts: Vec<String> = [
            b.author.clone(),
            series,
            b.year.map(|y| y.to_string()),
            Some(b.library.clone()),
        ]
        .into_iter()
        .flatten()
        .collect();
        out.push_str("<content type=\"text\">");
        escape(out, &clean(&facts.join(" · ")), false);
        out.push_str("</content>");
        let id = segment(&b.id);
        let cover = self.href(&format!("books/{id}/cover"));
        link(out, "http://opds-spec.org/image", &cover, None);
        link(out, "http://opds-spec.org/image/thumbnail", &cover, None);
        link(
            out,
            "http://opds-spec.org/acquisition",
            &self.href(&format!("books/{id}/file")),
            Some(EPUB),
        );
        out.push_str("</entry>");
    }
}

pub(crate) fn open_search(base: &str, language: Language) -> String {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><OpenSearchDescription xmlns=\"{SEARCH}\">");
    text(&mut out, "ShortName", "WordPerch");
    text(
        &mut out,
        "Description",
        language.pick(
            "Search the books you can read in WordPerch",
            "Busca los libros que puedes leer en WordPerch",
        ),
    );
    text(&mut out, "InputEncoding", "UTF-8");
    text(&mut out, "OutputEncoding", "UTF-8");
    let _ = write!(out, "<Url type=\"{ACQUISITION}\" template=\"");
    escape(&mut out, &format!("{base}/opds/search?q={{searchTerms}}"), true);
    out.push_str("\"/></OpenSearchDescription>");
    out
}

pub(crate) fn file_name(title: &str) -> String {
    const KEPT: &str = " .,'()_-";
    let units: Vec<u16> = title
        .encode_utf16()
        .map(|u| {
            let kept = utf16::unit_is_letter_or_digit(u) || char::from_u32(u.into()).is_some_and(|c| KEPT.contains(c));
            if kept { u } else { u16::from(b'_') }
        })
        .collect();
    let name = utf16::from_units(&units);
    let trimmed = name.trim_matches([' ', '.']);
    let cut = utf16::take(trimmed, 120);
    let name = if cut.is_empty() { "book" } else { cut.as_ref() };
    format!("{name}.epub")
}

pub(crate) fn basic(header: Option<&str>) -> Option<(String, String)> {
    let header = header?;
    if utf16::utf16_len(header) > 300 || !starts_with_ignore_case(header, "Basic ") {
        return None;
    }
    let encoded = utf16::trim(&header[6..]);
    let bytes = java_base64(encoded)?;
    let decoded = String::from_utf8(bytes).ok()?;
    let (login, secret) = decoded.split_once(':')?;
    let login = utf16::trim(login).to_lowercase();
    let secret = utf16::trim(secret).to_lowercase();
    (is_login(&login) && is_secret(&secret)).then_some((login, secret))
}

const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

fn is_login(login: &str) -> bool {
    login
        .strip_prefix("wp-")
        .is_some_and(|rest| rest.len() == 10 && rest.bytes().all(|b| ALPHABET.contains(&b)))
}

fn is_secret(secret: &str) -> bool {
    let groups: Vec<&str> = secret.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .all(|g| g.len() == 5 && g.bytes().all(|b| ALPHABET.contains(&b)))
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.is_char_boundary(prefix.len())
        && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn java_base64(encoded: &str) -> Option<Vec<u8>> {
    let padding = if encoded.contains('=') {
        base64::engine::DecodePaddingMode::RequireCanonical
    } else {
        base64::engine::DecodePaddingMode::RequireNone
    };
    let engine = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(padding),
    );
    engine.decode(encoded).ok()
}

#[cfg(test)]
mod tests;
