//! `Fb2.epub`: a `FictionBook` 2 file as an EPUB 3, file for file what the Kotlin server writes.
//!
//! A chapter for each top-level section of the main body (or of the one section that holds them all), section
//! titles as headings, the pictures from the binaries and the notes bodies as footnotes the chapters link to. The
//! XHTML templates are Kotlin's, character for character, since the EPUB reader reads them back as HTML.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use roxmltree::Node;
use sha2::{Digest, Sha256};
use wordperch_domain::kotlin;

use crate::blocks::hex;
use crate::java::base64::mime_decode;
use crate::java::text::{is_regex_space, replace_runs};
use crate::xml::{self, Xml};

use super::Failure;

/// The most one picture may hold; a larger one is left out.
const MAX_BINARY_BYTES: usize = 8 * 1024 * 1024;
const NOTE_FILE: &str = "notes.xhtml";

/// The pictures and note ids found so far (Kotlin's `Book`).
struct Book<'x, 'a, 'input> {
    xml: &'x Xml<'a, 'input>,
    /// `id → (file name, bytes)`, in the order each id was first seen.
    images: Vec<(String, String, Vec<u8>)>,
    image_at: HashMap<String, usize>,
    note_ids: HashSet<String>,
}

type El<'a, 'input> = Node<'a, 'input>;

/// The converted EPUB's files, in order.
pub(super) fn epub(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    xml::with_document(bytes, |xml| convert(xml, bytes)).map_err(|_| Failure::InvalidFb2)?
}

fn convert(xml: &Xml<'_, '_>, bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    let root = xml.document.root_element();
    if root.tag_name().name() != "FictionBook" {
        return Err(Failure::InvalidFb2);
    }
    let mut book = Book {
        xml,
        images: Vec::new(),
        image_at: HashMap::new(),
        note_ids: HashSet::new(),
    };
    book.binaries(root)?;
    let bodies = children(root, Some("body"));
    let main = bodies
        .iter()
        .find(|b| xml.attribute(**b, "name").is_empty())
        .or_else(|| bodies.first())
        .copied()
        .ok_or(Failure::InvalidFb2)?;
    let notes: Vec<El<'_, '_>> = bodies.iter().copied().filter(|b| *b != main).collect();
    for body in &notes {
        for section in descendants(*body, "section") {
            let id = xml.attribute(section, "id");
            if !id.is_empty() {
                book.note_ids.insert(id);
            }
        }
    }
    let sections = chapter_sections(main);
    let chapters = book.chapters(main, &sections);
    let notes_html = book.notes(&notes);
    let info = Info::read(xml, root, &book);
    let mut files = vec![
        ("mimetype".to_owned(), b"application/epub+zip".to_vec()),
        ("META-INF/container.xml".to_owned(), CONTAINER.as_bytes().to_vec()),
    ];
    let mut spine: Vec<&str> = chapters.iter().map(|(f, _)| f.as_str()).collect();
    if !notes_html.is_empty() {
        spine.push(NOTE_FILE);
    }
    files.push((
        "OEBPS/content.opf".to_owned(),
        book.opf(&info, &spine, bytes).into_bytes(),
    ));
    let nav = nav(xml, &chapters, &sections);
    files.push(("OEBPS/nav.xhtml".to_owned(), page(&info.title, &nav).into_bytes()));
    for (file, html) in &chapters {
        files.push((format!("OEBPS/text/{file}"), page(&info.title, html).into_bytes()));
    }
    if !notes_html.is_empty() {
        files.push((
            format!("OEBPS/text/{NOTE_FILE}"),
            page("Notes", &notes_html).into_bytes(),
        ));
    }
    for (_, name, data) in book.images {
        files.push((format!("OEBPS/images/{name}"), data));
    }
    Ok(files)
}

const CONTAINER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" \
    xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" \
    media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n";

/// The main body's top-level sections, or the sections inside a single one that holds them all.
fn chapter_sections<'a, 'input>(main: El<'a, 'input>) -> Vec<El<'a, 'input>> {
    let top = children(main, Some("section"));
    if top.len() == 1 {
        let inner = children(top[0], Some("section"));
        if inner.len() > 1 {
            return inner;
        }
    }
    top
}

/// The table of contents: each chapter's section title, or "Chapter n".
fn nav(xml: &Xml<'_, '_>, chapters: &[(String, String)], sections: &[El<'_, '_>]) -> String {
    let mut out = String::from("<nav epub:type=\"toc\"><ol>");
    for (i, (file, _)) in chapters.iter().enumerate() {
        let heading = sections
            .get(i)
            .and_then(|s| {
                children(*s, Some("title"))
                    .first()
                    .map(|t| clean(&xml.text_content(*t)))
            })
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| format!("Chapter {}", i + 1));
        let _ = write!(out, "<li><a href=\"text/{file}\">{}</a></li>", text(&heading));
    }
    out.push_str("</ol></nav>");
    out
}

/// What `description` says about the book.
struct Info {
    title: String,
    authors: Vec<String>,
    language: String,
    publisher: Option<String>,
    cover: Option<String>,
}

impl Info {
    fn read(xml: &Xml<'_, '_>, root: El<'_, '_>, book: &Book<'_, '_, '_>) -> Self {
        let cleaned = |el: Option<El<'_, '_>>| el.map(|e| clean(&xml.text_content(e)));
        let description = first(Some(root), "description");
        let info = first(description, "title-info");
        let title = cleaned(first(info, "book-title"))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Untitled".to_owned());
        let authors = info
            .map_or_else(Vec::new, |i| children(i, Some("author")))
            .into_iter()
            .filter_map(|a| {
                let names: Vec<String> = ["first-name", "middle-name", "last-name"]
                    .iter()
                    .filter_map(|n| cleaned(first(Some(a), n)).filter(|s| !s.is_empty()))
                    .collect();
                let name = names.join(" ");
                let name = if name.is_empty() {
                    cleaned(first(Some(a), "nickname")).unwrap_or_default()
                } else {
                    name
                };
                (!name.is_empty()).then_some(name)
            })
            .collect();
        let language = cleaned(first(info, "lang"))
            .filter(|l| language_tag(l))
            .unwrap_or_else(|| "und".to_owned());
        let publisher = cleaned(first(first(description, "publish-info"), "publisher")).filter(|p| !p.is_empty());
        let cover = first(info, "coverpage")
            .and_then(|c| descendants(c, "image").into_iter().next())
            .and_then(|i| href(xml, i))
            .and_then(|h| {
                book.image(h.strip_prefix('#').unwrap_or(&h))
                    .map(|(name, _)| name.to_owned())
            });
        Self {
            title,
            authors,
            language,
            publisher,
            cover,
        }
    }
}

/// The first element child of `el` named `name`.
fn first<'a, 'input>(el: Option<El<'a, 'input>>, name: &str) -> Option<El<'a, 'input>> {
    el.and_then(|e| children(e, Some(name)).first().copied())
}

/// `[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*`, the whole string.
fn language_tag(text: &str) -> bool {
    let mut parts = text.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

impl Book<'_, '_, '_> {
    fn image(&self, id: &str) -> Option<(&str, &[u8])> {
        self.image_at
            .get(id)
            .map(|&at| (self.images[at].1.as_str(), self.images[at].2.as_slice()))
    }

    /// Each binary with an image type, under a name made from its id.
    fn binaries(&mut self, root: El<'_, '_>) -> Result<(), Failure> {
        let mut total = 0usize;
        for bin in children(root, Some("binary")) {
            let id = self.xml.attribute(bin, "id");
            if kotlin::is_blank(&id) {
                continue;
            }
            let kind = self.xml.attribute(bin, "content-type").to_ascii_lowercase();
            let ext = match kind.as_str() {
                "image/jpeg" | "image/jpg" => "jpg",
                "image/png" => "png",
                "image/gif" => "gif",
                _ => continue,
            };
            let Ok(data) = mime_decode(kotlin::trim(&self.xml.text_content(bin))) else {
                continue;
            };
            if data.len() > MAX_BINARY_BYTES {
                continue;
            }
            total += data.len();
            if total > super::MAX_FB2_BYTES {
                return Err(Failure::SizeLimit);
            }
            let safe: String = id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .take(40)
                .collect();
            let name = format!("image-{:03}-{safe}.{ext}", self.images.len() + 1);
            // A second binary of one id keeps the first's place.
            if let Some(&at) = self.image_at.get(&id) {
                self.images[at] = (id, name, data);
            } else {
                self.image_at.insert(id.clone(), self.images.len());
                self.images.push((id, name, data));
            }
        }
        Ok(())
    }

    /// The chapters: `(file, XHTML body)`.
    fn chapters(&self, main: El<'_, '_>, sections: &[El<'_, '_>]) -> Vec<(String, String)> {
        if sections.is_empty() {
            let mut html = String::new();
            for child in children(main, None) {
                self.block(child, 1, &mut html);
            }
            return vec![("chapter-001.xhtml".to_owned(), html)];
        }
        let lead: Vec<El<'_, '_>> = children(main, None)
            .into_iter()
            .filter(|c| matches!(c.tag_name().name(), "title" | "epigraph" | "image"))
            .collect();
        let titled = lead.iter().any(|c| c.tag_name().name() == "title");
        let mut chapters = Vec::with_capacity(sections.len());
        for (index, section) in sections.iter().enumerate() {
            let mut html = String::new();
            // What comes before the first section (the body's title, its epigraphs) opens the first chapter.
            if index == 0 {
                for child in &lead {
                    self.block(*child, 1, &mut html);
                }
            }
            self.section(*section, if index == 0 && titled { 2 } else { 1 }, &mut html);
            chapters.push((format!("chapter-{:03}.xhtml", index + 1), html));
        }
        chapters
    }

    /// The notes bodies as footnotes.
    fn notes(&self, bodies: &[El<'_, '_>]) -> String {
        let mut html = String::new();
        for body in bodies {
            for title in children(*body, Some("title")) {
                self.block(title, 1, &mut html);
            }
            for section in children(*body, Some("section")) {
                let id = self.xml.attribute(section, "id");
                html.push_str("<aside epub:type=\"footnote\"");
                if !id.is_empty() {
                    let _ = write!(html, " id=\"{}\"", attr(&id));
                }
                html.push('>');
                for child in children(section, None) {
                    self.block(child, 3, &mut html);
                }
                html.push_str("</aside>\n");
            }
        }
        html
    }

    fn opf(&self, info: &Info, spine: &[&str], bytes: &[u8]) -> String {
        let digest = hex(&Sha256::digest(bytes));
        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" \
             version=\"3.0\" unique-identifier=\"id\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
             <dc:identifier id=\"id\">urn:wordperch:fb2:{}</dc:identifier>\n<dc:title>{}</dc:title>\n",
            &digest[..32],
            text(&info.title)
        );
        for a in &info.authors {
            let _ = writeln!(out, "<dc:creator>{}</dc:creator>", text(a));
        }
        let _ = writeln!(out, "<dc:language>{}</dc:language>", text(&info.language));
        if let Some(p) = &info.publisher {
            let _ = writeln!(out, "<dc:publisher>{}</dc:publisher>", text(p));
        }
        out.push_str("<meta property=\"dcterms:modified\">2000-01-01T00:00:00Z</meta>\n</metadata>\n<manifest>\n");
        out.push_str("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
        for (i, f) in spine.iter().enumerate() {
            let _ = writeln!(
                out,
                "<item id=\"c{}\" href=\"text/{f}\" media-type=\"application/xhtml+xml\"/>",
                i + 1
            );
        }
        for (i, (_, name, _)) in self.images.iter().enumerate() {
            let kind = match name.rsplit('.').next() {
                Some("png") => "image/png",
                Some("gif") => "image/gif",
                _ => "image/jpeg",
            };
            let cover = if info.cover.as_deref() == Some(name) {
                " properties=\"cover-image\""
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "<item id=\"i{}\" href=\"images/{name}\" media-type=\"{kind}\"{cover}/>",
                i + 1
            );
        }
        out.push_str("</manifest>\n<spine>\n");
        for (i, f) in spine.iter().enumerate() {
            let linear = if *f == NOTE_FILE { " linear=\"no\"" } else { "" };
            let _ = writeln!(out, "<itemref idref=\"c{}\"{linear}/>", i + 1);
        }
        out.push_str("</spine>\n</package>\n");
        out
    }

    /// A section: its id, then its content, its own sections one level deeper.
    fn section(&self, section: El<'_, '_>, depth: usize, out: &mut String) {
        let id = self.xml.attribute(section, "id");
        if id.is_empty() {
            out.push_str("<section>");
        } else {
            let _ = write!(out, "<section id=\"{}\">", attr(&id));
        }
        for child in children(section, None) {
            if child.tag_name().name() == "section" {
                self.section(child, depth + 1, out);
            } else {
                self.block(child, depth, out);
            }
        }
        out.push_str("</section>\n");
    }

    /// One block element of a section, as XHTML.
    fn block(&self, el: El<'_, '_>, depth: usize, out: &mut String) {
        let level = depth.clamp(1, 6);
        match el.tag_name().name() {
            "title" => {
                let lines: Vec<String> = children(el, Some("p"))
                    .into_iter()
                    .map(|p| self.inline(p))
                    .filter(|l| !kotlin::is_blank(l))
                    .collect();
                if !lines.is_empty() {
                    let _ = writeln!(out, "<h{level}>{}</h{level}>", lines.join("<br/>"));
                }
            }
            "subtitle" => {
                let sub = (level + 1).min(6);
                let _ = writeln!(out, "<h{sub}>{}</h{sub}>", self.inline(el));
            }
            "p" => {
                let _ = writeln!(out, "<p>{}</p>", self.inline(el));
            }
            "empty-line" => out.push_str("<div class=\"space\"></div>\n"),
            "image" => {
                if let Some(img) = self.image_tag(el) {
                    let _ = writeln!(out, "<div class=\"figure\">{img}</div>");
                }
            }
            "epigraph" => self.quote(el, depth, "<blockquote epub:type=\"epigraph\">", out),
            "cite" => self.quote(el, depth, "<blockquote>", out),
            "text-author" => {
                let _ = writeln!(out, "<p class=\"author\">{}</p>", self.inline(el));
            }
            "poem" => self.poem(el, depth, out),
            // A table reads a row at a time, its cells apart, since the reading text has no columns.
            "table" => {
                for row in children(el, Some("tr")) {
                    let cells: Vec<String> = children(row, None)
                        .into_iter()
                        .filter(|c| matches!(c.tag_name().name(), "td" | "th"))
                        .map(|c| self.inline(c))
                        .collect();
                    if !cells.is_empty() {
                        let _ = writeln!(out, "<p class=\"row\">{}</p>", cells.join(" \u{b7} "));
                    }
                }
            }
            "section" => self.section(el, depth + 1, out),
            "annotation" => {
                for child in children(el, None) {
                    self.block(child, depth, out);
                }
            }
            _ => {}
        }
    }

    fn quote(&self, el: El<'_, '_>, depth: usize, open: &str, out: &mut String) {
        out.push_str(open);
        for child in children(el, None) {
            self.block(child, depth, out);
        }
        out.push_str("</blockquote>\n");
    }

    fn poem(&self, el: El<'_, '_>, depth: usize, out: &mut String) {
        out.push_str("<div class=\"poem\">");
        for child in children(el, None) {
            match child.tag_name().name() {
                "stanza" => {
                    out.push_str("<div class=\"stanza\">");
                    for line in children(child, None) {
                        if line.tag_name().name() == "v" {
                            let _ = write!(out, "<p class=\"verse\">{}</p>", self.inline(line));
                        } else {
                            self.block(line, depth + 1, out);
                        }
                    }
                    out.push_str("</div>\n");
                }
                "title" => self.block(child, depth + 1, out),
                _ => self.block(child, depth, out),
            }
        }
        out.push_str("</div>\n");
    }

    /// A paragraph's words, with emphasis, notes, links and pictures.
    fn inline(&self, el: El<'_, '_>) -> String {
        let mut out = String::new();
        for node in el.children() {
            if node.is_text() {
                out.push_str(&text(&self.xml.text(node)));
                continue;
            }
            if !node.is_element() {
                continue;
            }
            let wrap = |tag: &str, out: &mut String| {
                let _ = write!(out, "<{tag}>{}</{tag}>", self.inline(node));
            };
            match node.tag_name().name() {
                "emphasis" => wrap("em", &mut out),
                "strong" => wrap("strong", &mut out),
                "strikethrough" => wrap("s", &mut out),
                "sub" => wrap("sub", &mut out),
                "sup" => wrap("sup", &mut out),
                "code" => wrap("code", &mut out),
                "image" => out.push_str(&self.image_tag(node).unwrap_or_default()),
                "a" => self.link(node, &mut out),
                _ => out.push_str(&self.inline(node)),
            }
        }
        out
    }

    fn link(&self, node: El<'_, '_>, out: &mut String) {
        let href = href(self.xml, node).unwrap_or_default();
        let target = href.strip_prefix('#').unwrap_or(&href);
        let words = self.inline(node);
        if href.starts_with('#') && (self.xml.attribute(node, "type") == "note" || self.note_ids.contains(target)) {
            let note_href = attr(&format!("{NOTE_FILE}#{target}"));
            let _ = write!(
                out,
                "<sup><a epub:type=\"noteref\" href=\"{note_href}\">{words}</a></sup>"
            );
        } else if href.starts_with("http://") || href.starts_with("https://") {
            let _ = write!(out, "<a href=\"{}\">{words}</a>", attr(&href));
        } else {
            out.push_str(&words);
        }
    }

    fn image_tag(&self, el: El<'_, '_>) -> Option<String> {
        let href = href(self.xml, el)?;
        let id = href.strip_prefix('#')?;
        let (name, _) = self.image(id)?;
        let alt = self.xml.attribute(el, "alt");
        Some(format!("<img src=\"../images/{name}\" alt=\"{}\"/>", attr(&alt)))
    }
}

/// A chapter page around `body`.
fn page(title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" \
         xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>{}</title></head>\n<body>\n{body}\n</body></html>\n",
        text(title)
    )
}

/// The first attribute (in DOM order) whose local name is `href`, whatever its prefix.
fn href(xml: &Xml<'_, '_>, el: El<'_, '_>) -> Option<String> {
    xml.dom_attributes(el)
        .into_iter()
        .find(|(qname, local, _)| local == "href" || qname.ends_with(":href") || qname == "href")
        .map(|(_, _, value)| value)
}

/// Element children, all or of one local name.
fn children<'a, 'input>(el: El<'a, 'input>, name: Option<&str>) -> Vec<El<'a, 'input>> {
    el.children()
        .filter(|c| c.is_element() && name.is_none_or(|n| c.tag_name().name() == n))
        .collect()
}

/// `getElementsByTagNameNS("*", name)`: descendants, not the element itself, in document order.
fn descendants<'a, 'input>(el: El<'a, 'input>, name: &str) -> Vec<El<'a, 'input>> {
    el.descendants()
        .skip(1)
        .filter(|c| c.is_element() && c.tag_name().name() == name)
        .collect()
}

/// `s.replace(Regex("\\s+"), " ").trim()`.
fn clean(s: &str) -> String {
    kotlin::trim(&replace_runs(s, is_regex_space)).to_owned()
}

/// `& < >` escaped, characters below U+0020 other than tab, line feed and carriage return dropped.
fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c < ' ' => {}
            c => out.push(c),
        }
    }
    out
}

fn attr(s: &str) -> String {
    text(s).replace('"', "&quot;")
}
