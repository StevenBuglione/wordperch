use std::collections::{HashMap, HashSet};

use roxmltree::Node;
use serde::Serialize;
use sha2::{Digest, Sha256};
use wordperch_core::utf16;

use super::chapter::{self, Chapter, Mark};
use super::{Book, Failure, Markup, Publication, Resource, invalid, safe_path, stored};
use crate::blocks::hex;
use crate::html::text::element_text;
use crate::html::{self, Dom};
use crate::java::text::{collapse_whitespace, decode_utf8};
use crate::java::uri::{Uri, url_decode_units};
use crate::xml::{self, Xml};

const CONTAINER_NS: &str = "urn:oasis:names:tc:opendocument:xmlns:container";
pub(super) const OPF_NS: &str = "http://www.idpf.org/2007/opf";
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";
const MAX_ENTRIES: usize = 4096;
const MAX_SPINE: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

impl Metadata {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

struct Item {
    href: String,
    media_type: String,
}

struct Package {
    pre_paginated: bool,
    manifest: HashMap<String, Item>,
    spine: Vec<String>,
    metadata: Metadata,
}

pub(super) fn read_xml<T>(book: &mut Book, path: &str, read: impl FnOnce(&Xml<'_, '_>) -> T) -> Result<T, Failure> {
    let bytes = book.text(path)?;
    xml::with_document(&bytes, read).map_err(|e| invalid(format!("bad XML: {e}")))
}

pub(super) fn rootfile(book: &mut Book) -> Result<String, Failure> {
    let root = read_xml(book, "META-INF/container.xml", |doc| {
        doc.elements_by_tag_name_ns(CONTAINER_NS, "rootfile")
            .next()
            .map(|node| doc.attribute(node, "full-path"))
    })?;
    let path = root.ok_or_else(|| invalid("no rootfile in container.xml"))?;
    if safe_path(&path) {
        Ok(path)
    } else {
        Err(invalid("unsafe rootfile path"))
    }
}

fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

fn directory_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn in_directory(dir: &str, href: &str) -> String {
    if dir.is_empty() {
        href.to_owned()
    } else {
        format!("{dir}/{href}")
    }
}

fn metadata(doc: &Xml<'_, '_>) -> Metadata {
    let fields = |name: &str, limit: usize| -> Vec<String> {
        let mut values: Vec<String> = Vec::new();
        for node in doc.elements_by_tag_name_ns(DC_NS, name).take(64) {
            let value = collapse_whitespace(&doc.text_content(node));
            let length = utf16::utf16_len(&value);
            if (1..=256).contains(&length) && !value.chars().any(utf16::is_iso_control) && !values.contains(&value) {
                values.push(value);
            }
        }
        values.truncate(limit);
        values
    };
    Metadata {
        title: fields("title", 1).into_iter().next(),
        creators: fields("creator", 16),
        languages: fields("language", 8),
        publisher: fields("publisher", 1).into_iter().next(),
    }
}

fn package(doc: &Xml<'_, '_>) -> Package {
    let elements = |local| doc.elements_by_tag_name_ns(OPF_NS, local);
    let pre_paginated = elements("meta").any(|m: Node<'_, '_>| {
        doc.attribute(m, "property") == "rendition:layout" && java_trim(&doc.text_content(m)) == "pre-paginated"
    });
    let mut manifest = HashMap::new();
    for item in elements("item") {
        let id = doc.attribute(item, "id");
        let href = doc.attribute(item, "href");
        let media_type = doc.attribute(item, "media-type");
        manifest.insert(id, Item { href, media_type });
    }
    let spine = elements("itemref").map(|r| doc.attribute(r, "idref")).collect();
    Package {
        pre_paginated,
        manifest,
        spine,
        metadata: metadata(doc),
    }
}

fn escape_href(href: &str) -> String {
    const KEPT: &str = "-._~!$&'()*+,;=:@/%?#";
    let mut out = String::with_capacity(href.len());
    for c in href.chars() {
        if c.is_ascii_alphanumeric() || KEPT.contains(c) {
            out.push(c);
        } else {
            for b in c.encode_utf8(&mut [0; 4]).bytes() {
                out.push('%');
                out.push_str(&hex(&[b]).to_ascii_uppercase());
            }
        }
    }
    out
}

pub(super) fn spine_path(opf_path: &str, raw: &str) -> Result<(String, String), Failure> {
    let uri = Uri::parse(&escape_href(raw)).map_err(|e| invalid(format!("bad href: {e}")))?;
    if uri.scheme.is_some() || uri.raw_authority.is_some() || uri.raw_query.is_some() || uri.raw_fragment.is_some() {
        return Err(invalid(format!("href {raw} has a scheme, query or fragment")));
    }
    let href = uri.path().unwrap_or_default();
    if !safe_path(&href) {
        return Err(invalid(format!("unsafe href {href}")));
    }
    let archive_path = in_directory(directory_of(opf_path), &href);
    Ok((href, archive_path))
}

fn check_entries(book: &mut Book) -> Result<(), Failure> {
    let entries = book.entries();
    if entries.len() > MAX_ENTRIES {
        return Err(Failure::TextLimit);
    }
    let names: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    if entries.iter().any(|e| !safe_path(&e.name)) || names.len() != entries.len() {
        return Err(invalid("unsafe or duplicate entry names"));
    }
    if entries.first().map(|e| e.name.as_str()) != Some("mimetype")
        || decode_utf8(&book.text("mimetype")?) != "application/epub+zip"
    {
        return Err(Failure::Unsupported);
    }
    if book.has_entry("META-INF/encryption.xml") {
        return Err(Failure::Encrypted);
    }
    Ok(())
}

impl Book {
    pub(crate) fn publication(mut self) -> Result<Publication, Failure> {
        check_entries(&mut self)?;
        let opf_path = rootfile(&mut self)?;
        let package = read_xml(&mut self, &opf_path, package)?;
        if package.pre_paginated {
            return Err(Failure::Unsupported);
        }
        if !(1..=MAX_SPINE).contains(&package.spine.len()) {
            return Err(invalid(format!("spine has {} items", package.spine.len())));
        }
        let mut resources = Vec::with_capacity(package.spine.len());
        for idref in &package.spine {
            let item = package
                .manifest
                .get(idref)
                .ok_or_else(|| invalid(format!("spine item {idref} not in manifest")))?;
            if !matches!(item.media_type.as_str(), "application/xhtml+xml" | "text/html") {
                return Err(Failure::Unsupported);
            }
            let (href, archive_path) = spine_path(&opf_path, &item.href)?;
            let text = stored(&self.chapter(&archive_path, false)?.text);
            resources.push(Resource {
                href,
                utf16_length: utf16::utf16_len(&text),
                text_sha256: hex(&Sha256::digest(text.as_bytes())),
                text,
            });
        }
        let hrefs: HashSet<&str> = resources.iter().map(|r| r.href.as_str()).collect();
        if resources.iter().all(|r| r.text.is_empty()) || hrefs.len() != resources.len() {
            return Err(Failure::Unsupported);
        }
        Ok(Publication {
            resources,
            metadata: package.metadata,
        })
    }

    fn chapter(&mut self, archive_path: &str, with_markup: bool) -> Result<Chapter, Failure> {
        let bytes = self.text(archive_path)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid("chapter is not UTF-8"))?;
        chapter::read(html::parse(text), archive_path, with_markup)
    }
}

pub(crate) fn markup(book: &mut Book, href: &str) -> Result<Vec<Markup>, Failure> {
    let opf = rootfile(book)?;
    let archive_path = in_directory(directory_of(&opf), href);
    let mut marks = book.chapter(&archive_path, true)?.marks;
    marks.retain(|mark| !mark.drawn || mark.image.as_ref().is_some_and(|path| book.holds(&stored(path))));
    let mut notes = Notes {
        book,
        archive_path: &archive_path,
        docs: HashMap::new(),
    };
    Ok(marks.into_iter().map(|m| notes.publish(m)).collect())
}

struct Notes<'a> {
    book: &'a mut Book,
    archive_path: &'a str,
    docs: HashMap<Vec<u16>, Dom>,
}

impl Notes<'_> {
    fn publish(&mut self, mark: Mark) -> Markup {
        let note = if mark.kind == "note" {
            mark.target.as_ref().and_then(|t| self.note_text(t))
        } else {
            None
        };
        Markup {
            start: mark.start,
            end: mark.end,
            kind: mark.kind,
            level: mark.level,
            note: note.map(|n| stored(&n)),
            image: mark.image.map(|i| stored(&i)),
            alt: mark.alt.map(|a| stored(&a)),
        }
    }

    fn note_text(&mut self, target: &[u16]) -> Option<Vec<u16>> {
        let hash = u16::from(b'#');
        let file: Vec<u16> = if target.first() == Some(&hash) {
            self.archive_path.encode_utf16().collect()
        } else {
            chapter::resolve(self.archive_path, target).ok()??
        };
        let id = target.get(target.iter().position(|&u| u == hash)? + 1..)?;
        if id.is_empty() {
            return None;
        }
        if !self.docs.contains_key(&file) {
            let name = String::from_utf16(&file).ok()?;
            let bytes = self.book.text(&name).ok()?;
            self.docs.insert(file.clone(), html::parse(&decode_utf8(&bytes)));
        }
        let dom = self.docs.get(&file)?;
        let decoded = url_decode_units(id).ok()?;
        let mut element = dom.element_by_id(html::DOCUMENT, &decoded)?;
        while element_text(dom, element).len() < 12 {
            match dom.parent(element) {
                Some(parent) if dom.normal_name(parent) != Some("body") => element = parent,
                _ => break,
            }
        }
        let text = stored(&element_text(dom, element));
        let tidied: Vec<u16> = collapse_whitespace(&text).encode_utf16().collect();
        let taken = tidied.get(..tidied.len().min(800)).unwrap_or_default().to_vec();
        (!taken.is_empty()).then_some(taken)
    }
}

pub(crate) fn image(book: &mut Book, path: &str) -> Result<Option<(Vec<u8>, String)>, Failure> {
    let opf = rootfile(book)?;
    let dir = directory_of(&opf);
    let from = in_directory(dir, "x");
    let items = read_xml(book, &opf, |doc| {
        doc.elements_by_tag_name_ns(OPF_NS, "item")
            .map(|i| (doc.attribute(i, "href"), doc.attribute(i, "media-type")))
            .collect::<Vec<_>>()
    })?;
    let wanted: Vec<u16> = path.encode_utf16().collect();
    let mut found = None;
    for (href, media_type) in items {
        let href: Vec<u16> = href.encode_utf16().collect();
        if chapter::resolve(&from, &href)?.as_deref() == Some(wanted.as_slice()) {
            found = Some(media_type);
            break;
        }
    }
    let Some(media_type) = found else {
        return Ok(None);
    };
    Ok(shown(&media_type).and_then(|kind| Some((book.picture(path)?, kind.to_owned()))))
}

fn shown(media_type: &str) -> Option<&'static str> {
    match media_type {
        "image/jpeg" | "image/jpg" | "image/pjpeg" => Some("image/jpeg"),
        "image/png" => Some("image/png"),
        "image/gif" => Some("image/gif"),
        "image/webp" => Some("image/webp"),
        _ => None,
    }
}

pub(crate) fn catalog(book: &mut Book) -> Result<super::CatalogFields, Failure> {
    check_entries(book)?;
    let opf = rootfile(book)?;
    read_xml(book, &opf, |doc| {
        let mut series = None;
        let mut number = None;
        let mut legacy = None;
        for node in doc.elements_by_tag_name_ns(OPF_NS, "meta").take(128) {
            match doc.attribute(node, "name").as_str() {
                "calibre:series" => series = Some(doc.attribute(node, "content")),
                "calibre:series_index" => number = Some(doc.attribute(node, "content")),
                "cover" => legacy = Some(doc.attribute(node, "content")),
                _ if doc.attribute(node, "property") == "belongs-to-collection" => {
                    series = Some(doc.text_content(node));
                }
                _ if doc.attribute(node, "property") == "group-position" => {
                    number = Some(doc.text_content(node));
                }
                _ => {}
            }
        }
        let isbn = doc
            .elements_by_tag_name_ns(DC_NS, "identifier")
            .take(16)
            .map(|node| doc.text_content(node))
            .map(|s| s.trim().trim_start_matches("urn:isbn:").replace(['-', ' '], ""))
            .find(|s| matches!(s.len(), 10 | 13) && s.bytes().all(|b| b.is_ascii_digit() || b == b'X'));
        let mut cover = None;
        for item in doc.elements_by_tag_name_ns(OPF_NS, "item").take(MAX_ENTRIES) {
            let explicit = doc
                .attribute(item, "properties")
                .split_ascii_whitespace()
                .any(|p| p == "cover-image")
                || legacy.as_ref() == Some(&doc.attribute(item, "id"));
            let href = doc.attribute(item, "href");
            let fallback = cover.is_none()
                && href
                    .rsplit('/')
                    .next()
                    .is_some_and(|n| n.to_ascii_lowercase().starts_with("cover."));
            if !explicit && !fallback {
                continue;
            }
            let Ok((_, path)) = spine_path(&opf, &href) else {
                continue;
            };
            cover = Some(path);
            if explicit {
                break;
            }
        }
        let series = series
            .map(|s| collapse_whitespace(&s))
            .filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control));
        let first = |name: &str, limit: usize| {
            doc.elements_by_tag_name_ns(DC_NS, name)
                .take(16)
                .map(|node| doc.text_content(node).trim().to_owned())
                .find(|text| !text.is_empty() && text.len() <= limit)
        };
        super::CatalogFields {
            cover,
            isbn,
            number: number.filter(|_| series.is_some()).as_deref().and_then(position),
            description: first("description", 32_768),
            date: first("date", 64),
            identifiers: doc
                .elements_by_tag_name_ns(DC_NS, "identifier")
                .take(16)
                .filter_map(|node| identifier(&doc.attribute_ns(node, OPF_NS, "scheme"), &doc.text_content(node)))
                .collect(),
            series,
            filed_as: filed_as(doc),
        }
    })
}

fn filed_as(doc: &Xml<'_, '_>) -> Vec<(String, String)> {
    let refined = doc
        .elements_by_tag_name_ns(OPF_NS, "meta")
        .take(128)
        .filter(|node| doc.attribute(*node, "property") == "file-as")
        .map(|node| (doc.attribute(node, "refines"), doc.text_content(node)))
        .collect::<HashMap<_, _>>();
    doc.elements_by_tag_name_ns(DC_NS, "creator")
        .take(64)
        .filter_map(|node| {
            let marked = doc.attribute_ns(node, OPF_NS, "file-as");
            let sort = if marked.is_empty() {
                refined.get(&format!("#{}", doc.attribute(node, "id")))?.clone()
            } else {
                marked
            };
            let sort = collapse_whitespace(&sort);
            let fits = (1..=256).contains(&utf16::utf16_len(&sort)) && !sort.chars().any(utf16::is_iso_control);
            fits.then(|| (collapse_whitespace(&doc.text_content(node)), sort))
        })
        .collect()
}

pub(super) fn position(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite() && (0.0..=100_000.0).contains(number))
}

fn identifier(scheme: &str, text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let bare = text.get(..4).filter(|head| head.eq_ignore_ascii_case("urn:"));
    let text = bare.and_then(|_| text.get(4..)).unwrap_or(text);
    let lower = text.to_ascii_lowercase();
    let digits = text.replace(['-', ' '], "");
    let kind = scheme.trim().to_ascii_lowercase();
    let (kind, value) = if lower.starts_with("http://") || lower.starts_with("https://") {
        ("url".to_owned(), text)
    } else if let Some((prefix, value)) = text.split_once(':').filter(|(prefix, _)| named_kind(prefix)) {
        (prefix.to_ascii_lowercase(), value)
    } else if !kind.is_empty() {
        (kind, text)
    } else if matches!(digits.len(), 10 | 13) && digits.bytes().all(|b| b.is_ascii_digit() || b == b'X') {
        ("isbn".to_owned(), text)
    } else {
        return None;
    };
    let value = if kind == "isbn" {
        value.replace(['-', ' '], "").to_uppercase()
    } else {
        value.trim().to_owned()
    };
    let known = named_kind(&kind) && !matches!(kind.as_str(), "calibre" | "uuid" | "uri");
    (known && !value.is_empty() && value.len() <= 512 && !value.chars().any(char::is_control)).then_some((kind, value))
}

fn named_kind(kind: &str) -> bool {
    (2..=32).contains(&kind.len())
        && kind.starts_with(|c: char| c.is_ascii_alphabetic())
        && kind
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_a_kind_and_a_value() {
        let found = |scheme: &str, text: &str| identifier(scheme, text).map(|(kind, value)| format!("{kind}={value}"));
        assert_eq!(
            found("", "urn:isbn:978-0-306-40615-7").as_deref(),
            Some("isbn=9780306406157")
        );
        assert_eq!(found("ISBN", "0 8044 2957 x").as_deref(), Some("isbn=080442957X"));
        assert_eq!(found("", "9780306406157").as_deref(), Some("isbn=9780306406157"));
        assert_eq!(
            found("", "doi:10.5555/river-gate").as_deref(),
            Some("doi=10.5555/river-gate")
        );
        assert_eq!(
            found("DOI", "10.5555/river-gate").as_deref(),
            Some("doi=10.5555/river-gate")
        );
        assert_eq!(found("Comic-Shelf", "77-b").as_deref(), Some("comic-shelf=77-b"));
        assert_eq!(
            found("", "https://books.example/7").as_deref(),
            Some("url=https://books.example/7")
        );
        assert_eq!(found("", "urn:uuid:1b4e28ba-2fa1-11d2-883f-0016d3cca427"), None);
        assert_eq!(found("calibre", "12"), None);
        assert_eq!(found("", "some words"), None);
        assert_eq!(found("ISBN", " "), None);
    }

    #[test]
    fn only_a_picture_the_book_holds_is_named_from_an_svg() {
        let page = |name: &str| {
            format!(
                r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><svg xmlns="http://www.w3.org/2000/svg"
                xmlns:xlink="http://www.w3.org/1999/xlink"><image xlink:href="{name}"/></svg></body></html>"#
            )
        };
        let files = [
            ("mimetype", "application/epub+zip".to_owned()),
            (
                "META-INF/container.xml",
                r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.to_owned(),
            ),
            (
                "book.opf",
                r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata/><manifest><item id="c" href="cover.jpg" media-type="image/jpg"/></manifest><spine/></package>"#.to_owned(),
            ),
            ("cover.jpg", "a cover".to_owned()),
            ("held.xhtml", page("cover.jpg")),
            ("missing.xhtml", page("elsewhere.jpg")),
        ];
        let entries: Vec<(String, Vec<u8>)> = files
            .into_iter()
            .map(|(name, body)| (name.to_owned(), body.into_bytes()))
            .collect();
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), crate::ebooks::write::zip(&entries).unwrap()).unwrap();
        let images = |href: &str| -> Vec<Option<String>> {
            super::super::markup(file.path(), href)
                .into_iter()
                .map(|mark| mark.image)
                .collect()
        };
        assert_eq!(images("held.xhtml"), [Some("cover.jpg".to_owned())]);
        assert_eq!(images("missing.xhtml"), []);
        assert_eq!(
            super::super::image(file.path(), "cover.jpg"),
            Some((b"a cover".to_vec(), "image/jpeg".to_owned()))
        );
    }

    #[test]
    fn a_picture_named_in_an_old_way_is_shown() {
        assert_eq!(shown("image/jpg"), Some("image/jpeg"));
        assert_eq!(shown("image/jpeg"), Some("image/jpeg"));
        assert_eq!(shown("image/svg+xml"), None);
    }

    #[test]
    fn a_place_in_a_series_is_a_number() {
        assert_eq!(position(" 1.5 "), Some(1.5));
        assert_eq!(position("3"), Some(3.0));
        for wrong in ["", "three", "NaN", "inf", "-1", "1e9"] {
            assert_eq!(position(wrong), None, "{wrong}");
        }
    }
}
