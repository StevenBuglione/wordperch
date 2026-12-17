//! The package: Kotlin's `publication`, `metadata`, `rootfile`, `markup` and `image` (`content/Epub.kt`).

use std::collections::{HashMap, HashSet};

use roxmltree::Node;
use serde::Serialize;
use sha2::{Digest, Sha256};
use wordperch_domain::kotlin;

use super::chapter::{self, Chapter, Mark};
use super::{Book, Failure, Markup, Publication, Resource, invalid, safe_path, stored};
use crate::blocks::hex;
use crate::html::text::element_text;
use crate::html::{self, Dom};
use crate::java::text::{collapse_whitespace, decode_utf8};
use crate::java::uri::{Uri, url_decode_units};
use crate::xml::{self, Xml};

const CONTAINER_NS: &str = "urn:oasis:names:tc:opendocument:xmlns:container";
const OPF_NS: &str = "http://www.idpf.org/2007/opf";
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";
const MAX_ENTRIES: usize = 4096;
const MAX_SPINE: usize = 2048;

/// The book's own description of itself (`PublicationMetadata`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

impl Metadata {
    /// `edition_metadata.fields`: the JSON kotlinx.serialization writes, every field present.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// A manifest item.
struct Item {
    href: String,
    media_type: String,
}

/// What the package file says, read out of its DOM.
struct Package {
    pre_paginated: bool,
    manifest: HashMap<String, Item>,
    spine: Vec<String>,
    metadata: Metadata,
}

fn read_xml<T>(book: &mut Book, path: &str, read: impl FnOnce(&Xml<'_, '_>) -> T) -> Result<T, Failure> {
    let bytes = book.text(path)?;
    xml::with_document(&bytes, read).map_err(|e| invalid(format!("bad XML: {e}")))
}

/// `rootfile()`: the package file's path, from the container.
fn rootfile(book: &mut Book) -> Result<String, Failure> {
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

/// Java's `String.trim()`: code units up to U+0020 off both ends.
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

/// `metadata(opf)`: each Dublin Core field's values, tidied, 1 to 256 units, no ISO controls, distinct.
fn metadata(doc: &Xml<'_, '_>) -> Metadata {
    let fields = |name: &str, limit: usize| -> Vec<String> {
        let mut values: Vec<String> = Vec::new();
        for node in doc.elements_by_tag_name_ns(DC_NS, name).take(64) {
            let value = collapse_whitespace(&doc.text_content(node));
            let length = kotlin::utf16_len(&value);
            if (1..=256).contains(&length) && !value.chars().any(kotlin::is_iso_control) && !values.contains(&value) {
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

/// Escapes what real books leave unescaped in hrefs (`[ ]`, spaces, non-ASCII) as `%XX` of their UTF-8 bytes.
fn escape_href(href: &str) -> String {
    const KEPT: &str = "-._~!$&'()*+,;=:@/%?#";
    let mut out = String::with_capacity(href.len());
    for c in href.chars() {
        if c.is_ascii_alphanumeric() || KEPT.contains(c) {
            out.push(c);
        } else {
            for b in c.encode_utf8(&mut [0; 4]).bytes() {
                out.push('%');
                out.push_str(&crate::blocks::hex(&[b]).to_ascii_uppercase());
            }
        }
    }
    out
}

/// The archive path of a spine item's `href`, checked as `publication()` checks it.
fn spine_path(opf_path: &str, raw: &str) -> Result<(String, String), Failure> {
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

/// Checks the entries: at most 4096, safe and distinct names, `mimetype` first and right, no encryption.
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
    /// `publication()`.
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
                utf16_length: kotlin::utf16_len(&text),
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

    /// `chapter(archivePath, withMarkup)`.
    fn chapter(&mut self, archive_path: &str, with_markup: bool) -> Result<Chapter, Failure> {
        let bytes = self.text(archive_path)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid("chapter is not UTF-8"))?;
        chapter::read(html::parse(text), archive_path, with_markup)
    }
}

/// `markup(href)`.
pub(crate) fn markup(book: &mut Book, href: &str) -> Result<Vec<Markup>, Failure> {
    let opf = rootfile(book)?;
    let archive_path = in_directory(directory_of(&opf), href);
    let marks = book.chapter(&archive_path, true)?.marks;
    let mut notes = Notes {
        book,
        archive_path: &archive_path,
        docs: HashMap::new(),
    };
    Ok(marks.into_iter().map(|m| notes.publish(m)).collect())
}

/// Note references' words, from the chapters they point into (parsed once each).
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

    /// `noteText(target)`: the words of the element the reference points at, or of the paragraph around a short
    /// anchor, whitespace tidied, at most 800 units; `None` for anything that fails.
    fn note_text(&mut self, target: &[u16]) -> Option<Vec<u16>> {
        let hash = u16::from(b'#');
        let file: Vec<u16> = if target.first() == Some(&hash) {
            self.archive_path.encode_utf16().collect()
        } else {
            chapter::resolve(self.archive_path, target).ok()??
        };
        let id = &target[target.iter().position(|&u| u == hash)? + 1..];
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
        let taken = tidied[..tidied.len().min(800)].to_vec();
        (!taken.is_empty()).then_some(taken)
    }
}

/// `image(path)`.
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
    if !matches!(
        media_type.as_str(),
        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
    ) {
        return Ok(None);
    }
    Ok(book.picture(path).map(|bytes| (bytes, media_type)))
}
