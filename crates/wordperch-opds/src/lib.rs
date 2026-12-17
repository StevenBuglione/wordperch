//! OPDS 1.2 catalog feeds for reading apps (Kotlin `opds/Opds.kt`, #129): Atom feeds of one reader's library and the
//! `OpenSearch` document, written byte for byte as the JDK's `XMLStreamWriter` writes them, and the rules beside them:
//! a path segment as `URLEncoder` writes it, a download's file name, and the reading-app password a Basic
//! `Authorization` header carries (Kotlin `ReadingApps.basic`).
//!
//! The JDK writer has no indentation and no line break after the declaration. In text it escapes `&`, `<` and `>`;
//! in an attribute also `"`. It writes everything else as it is, `'`, tabs and line breaks included. An element
//! whose text is empty is written `<id></id>`, and a link `<link …/>`. A title from a library may hold control
//! characters XML 1.0 can't carry, so text drops them first ([`clean`]). `tests/fixtures/opds/vectors.json`, which
//! the Kotlin server's `OpdsVectorsTest` writes, holds the bytes these must match.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

use std::fmt::Write as _;

use base64::Engine as _;
use wordperch_domain::{java, kotlin};

pub const ATOM: &str = "http://www.w3.org/2005/Atom";
pub const OPDS: &str = "http://opds-spec.org/2010/catalog";
pub const DC: &str = "http://purl.org/dc/terms/";
pub const SEARCH: &str = "http://a9.com/-/spec/opensearch/1.1/";
pub const NAVIGATION: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
pub const ACQUISITION: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";
pub const SEARCH_TYPE: &str = "application/opensearchdescription+xml";
pub const EPUB: &str = "application/epub+zip";
pub const REALM: &str = "Basic realm=\"WordPerch reading apps\", charset=\"UTF-8\"";
/// What a refused request is told, as `text/plain; charset=UTF-8`.
pub const SIGN_IN: &str = "Sign in with a reading-app password from WordPerch's Settings.\n";

/// The `Content-Type` Ktor writes for a feed of `kind` or the `OpenSearch` document: `ContentType.parse(kind +
/// ";charset=utf-8")` rendered again, each parameter after `; `.
pub fn content_type(kind: &str) -> String {
    format!("{}; charset=utf-8", kind.replace(';', "; "))
}

/// `URLEncoder.encode(id, UTF_8)` with a space as `%20`: everything but `A-Z a-z 0-9 . - * _` is percent-encoded.
pub fn segment(id: &str) -> String {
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

/// A book's ID as its entry names it.
pub fn book_urn(id: &str) -> String {
    format!("urn:wordperch:book:{}", segment(id))
}

/// XML 1.0 can't carry most control characters, even escaped: all but tab, line feed and carriage return go, and so
/// do U+FFFE and U+FFFF.
pub fn clean(value: &str) -> String {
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

/// `<name>value</name>`, the value cleaned and escaped.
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

/// A book's number in its series: a whole number without its fraction (`toLong`, which saturates), any other as
/// `Double.toString`.
pub fn number(n: f64) -> String {
    #[expect(clippy::float_cmp, reason = "Kotlin's `n == Math.floor(n)`: whole numbers exactly")]
    let whole_number = n == n.floor();
    if whole_number {
        #[expect(clippy::cast_possible_truncation, reason = "Kotlin's toLong saturates as `as` does")]
        let whole = n as i64;
        whole.to_string()
    } else {
        java::double_to_string(n)
    }
}

/// A book on an acquisition feed (`ShelfBook`, the fields a feed shows).
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: String,
    pub title: String,
    /// The library's name; always shown, even when empty.
    pub library: String,
    pub author: Option<String>,
    pub series: Option<String>,
    pub number: Option<f64>,
    pub year: Option<i32>,
}

/// A navigation entry: a shelf, a series or a writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Navigation {
    pub id: String,
    pub title: String,
    pub about: String,
    /// Where it leads, below `{base}/opds/`.
    pub target: String,
    pub kind: String,
    pub rel: String,
    /// The book whose cover stands for it.
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Navigation(Navigation),
    Book(Book),
}

/// One feed's frame (`Opds.Feed`); `base` is the configured base path, so every link resolves below it.
#[derive(Debug, Clone, PartialEq)]
pub struct Feed {
    pub base: String,
    pub path: String,
    pub id: String,
    pub title: String,
    pub kind: String,
    /// When it was made, in Unix seconds.
    pub now: i64,
    /// Links after `self`, `start` and `search`: `(rel, href, type)`.
    pub links: Vec<(String, String, Option<String>)>,
    entries: Vec<Entry>,
}

impl Feed {
    pub fn new(base: &str, path: &str, id: &str, title: &str, kind: &str, now: i64) -> Self {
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

    /// `{base}/opds/{relative}`.
    pub fn href(&self, relative: &str) -> String {
        format!("{}/opds/{relative}", self.base)
    }

    /// Adds a link after the feed's own.
    pub fn link(&mut self, rel: &str, href: String, kind: Option<&str>) {
        self.links.push((rel.to_owned(), href, kind.map(str::to_owned)));
    }

    pub fn navigation(&mut self, entry: Navigation) {
        self.entries.push(Entry::Navigation(entry));
    }

    pub fn book(&mut self, book: Book) {
        self.entries.push(Entry::Book(book));
    }

    /// The feed as `Opds.render` writes it.
    pub fn render(&self) -> String {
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

/// The `OpenSearch` description (`Opds.openSearch`).
pub fn open_search(base: &str) -> String {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><OpenSearchDescription xmlns=\"{SEARCH}\">");
    text(&mut out, "ShortName", "WordPerch");
    text(&mut out, "Description", "Search the books you can read in WordPerch");
    text(&mut out, "InputEncoding", "UTF-8");
    text(&mut out, "OutputEncoding", "UTF-8");
    let _ = write!(out, "<Url type=\"{ACQUISITION}\" template=\"");
    escape(&mut out, &format!("{base}/opds/search?q={{searchTerms}}"), true);
    out.push_str("\"/></OpenSearchDescription>");
    out
}

/// A book's title as a safe file name for the download (`Opds.fileName`): each UTF-16 unit that isn't a letter, a
/// digit or one of ` .,'()_-` becomes `_`, spaces and dots go from both ends, at most 120 are kept, and `.epub`
/// follows.
pub fn file_name(title: &str) -> String {
    const KEPT: &str = " .,'()_-";
    let units: Vec<u16> = title
        .encode_utf16()
        .map(|u| {
            let kept = kotlin::unit_is_letter_or_digit(u) || char::from_u32(u.into()).is_some_and(|c| KEPT.contains(c));
            if kept { u } else { u16::from(b'_') }
        })
        .collect();
    // Every unit left is a character of its own: a surrogate is never a letter or digit, so it became `_`.
    let name = kotlin::from_units(&units);
    let trimmed = name.trim_matches([' ', '.']);
    let cut = kotlin::take(trimmed, 120);
    let name = if cut.is_empty() { "book" } else { cut.as_ref() };
    format!("{name}.epub")
}

/// The login and password of a Basic `Authorization` value when it is one of ours in form, trimmed and lower-cased
/// (`ReadingApps.basic`): `wp-` and ten characters of the password alphabet, and five groups of five.
pub fn basic(header: Option<&str>) -> Option<(String, String)> {
    let header = header?;
    if kotlin::utf16_len(header) > 300 || !starts_with_ignore_case(header, "Basic ") {
        return None;
    }
    let encoded = kotlin::trim(&header[6..]);
    let bytes = java_base64(encoded)?;
    let decoded = String::from_utf8(bytes).ok()?;
    let (login, secret) = decoded.split_once(':')?;
    let login = kotlin::trim(login).to_lowercase();
    let secret = kotlin::trim(secret).to_lowercase();
    (is_login(&login) && is_secret(&secret)).then_some((login, secret))
}

/// No 0/o, 1/l or i, so a password read off one screen and typed into another app comes out right.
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

/// `String.startsWith(prefix, ignoreCase = true)` for an ASCII prefix; a header Rust reads is ASCII.
fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.is_char_boundary(prefix.len())
        && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// `Base64.getDecoder().decode`: the standard alphabet, padding optional but exact when present, unused bits
/// ignored.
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
