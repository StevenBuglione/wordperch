//! One chapter's reading text and markup: Kotlin's `Epub.chapter`, `normalize` and `resolve` (`content/Epub.kt`).
//!
//! Text is gathered in UTF-16 units, as Kotlin's `StringBuilder` holds it, so every offset is a Kotlin offset.

use std::collections::HashMap;

use wordperch_domain::kotlin;

use super::{Failure, safe_path};
use crate::html::text::{element_text, java_trim, traverse};
use crate::html::{Dom, NodeId};
use crate::java::text::is_regex_z_or_space;
use crate::java::uri::url_decode_units;

/// What Kotlin's `chapter` removes before reading (`select(...).remove()`).
const REMOVED: &[&str] = &[
    "script", "style", "template", "noscript", "svg", "math", "iframe", "object",
];
/// Tags that end one block of text and start the next.
const BLOCK_TAGS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "div",
    "li",
    "pre",
    "blockquote",
    "section",
    "article",
];

/// A mark on a chapter's text, offsets in UTF-16 units. Strings are Kotlin's (UTF-16 units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    pub start: usize,
    pub end: usize,
    pub kind: &'static str,
    pub level: Option<u32>,
    /// A note reference's `href`, until its note's words replace it.
    pub target: Option<Vec<u16>>,
    pub note: Option<Vec<u16>>,
    pub image: Option<Vec<u16>>,
    pub alt: Option<Vec<u16>>,
}

impl Mark {
    fn new(start: usize, end: usize, kind: &'static str) -> Self {
        Self {
            start,
            end,
            kind,
            level: None,
            target: None,
            note: None,
            image: None,
            alt: None,
        }
    }
}

/// Markup found in the block being gathered, at raw offsets into it (Kotlin's `Raw`).
struct Raw {
    kind: &'static str,
    start: usize,
    end: usize,
    target: Option<Vec<u16>>,
}

/// A chapter's text and, when asked for, its marks.
pub(crate) struct Chapter {
    pub text: Vec<u16>,
    pub marks: Vec<Mark>,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Reads the chapter in `dom` (parsed from `archive_path`), as `chapter(archivePath, withMarkup)` does after
/// `Jsoup.parse`.
pub(crate) fn read(mut dom: Dom, archive_path: &str, with_markup: bool) -> Result<Chapter, Failure> {
    dom.remove_matching(REMOVED, &["hidden"]);
    let mut walk = Walk {
        dom: &dom,
        archive_path,
        with_markup,
        blocks: Vec::new(),
        current: Vec::new(),
        raws: Vec::new(),
        raw: Vec::new(),
        open: HashMap::new(),
        marks: Vec::new(),
        figures: Vec::new(),
        heading: None,
        epigraph: None,
        prose: 0,
        at: 0,
        error: None,
    };
    if let Some(body) = dom.body() {
        let walk = std::cell::RefCell::new(&mut walk);
        traverse(
            &dom,
            body,
            |node| walk.borrow_mut().head(node),
            |node| walk.borrow_mut().tail(node),
        );
    }
    if let Some(error) = walk.error.take() {
        return Err(error);
    }
    walk.flush();
    Ok(walk.finish())
}

struct Walk<'a> {
    dom: &'a Dom,
    archive_path: &'a str,
    with_markup: bool,
    blocks: Vec<Vec<u16>>,
    current: Vec<u16>,
    raws: Vec<Raw>,
    /// Indices into `raws` of the marks in the block being gathered.
    raw: Vec<usize>,
    open: HashMap<NodeId, usize>,
    marks: Vec<Mark>,
    figures: Vec<(usize, Vec<u16>, Vec<u16>)>,
    heading: Option<String>,
    epigraph: Option<NodeId>,
    prose: usize,
    at: usize,
    /// The first failure inside the traversal (Kotlin's exception), which stops the chapter.
    error: Option<Failure>,
}

impl Walk<'_> {
    fn flush(&mut self) {
        let (normalized, map) = normalize(&self.current);
        if !normalized.is_empty() {
            let base = if self.blocks.is_empty() { 0 } else { self.at + 2 };
            if self.with_markup {
                self.place_marks(base, normalized.len(), &map);
            }
            self.at = base + normalized.len();
            self.blocks.push(normalized);
        }
        self.raw.clear();
        self.current.clear();
    }

    fn place_marks(&mut self, base: usize, length: usize, map: &[usize]) {
        if let Some(heading) = &self.heading {
            let mut mark = Mark::new(base, base + length, "heading");
            mark.level = heading[1..].parse().ok();
            self.marks.push(mark);
        }
        if self.epigraph.is_some() && self.heading.is_none() {
            self.marks.push(Mark::new(base, base + length, "epigraph"));
        } else if self.heading.is_none() {
            self.prose += 1;
        }
        let last = map.len() - 1;
        for &index in &self.raw {
            let r = &self.raws[index];
            let from = map[r.start.min(last)];
            let to = map[r.end.min(last)];
            if to > from {
                let mut mark = Mark::new(base + from, base + to, r.kind);
                mark.target.clone_from(&r.target);
                self.marks.push(mark);
            }
        }
    }

    fn head(&mut self, node: NodeId) {
        if self.error.is_some() {
            return;
        }
        let dom = self.dom;
        let n = dom.node(node);
        if n.is_text() {
            self.current.extend(dom.units(n.text().unwrap_or_default()));
            return;
        }
        if !n.is_element_node() {
            return;
        }
        let name = dom.normal_name(node).unwrap_or_default();
        if BLOCK_TAGS.contains(&name) || name == "br" {
            self.flush();
        }
        if !self.with_markup {
            return;
        }
        if name.len() == 2 && name.starts_with('h') && matches!(name.as_bytes()[1], b'1'..=b'6') {
            self.heading = Some(name.to_owned());
        }
        let kind = format!("{} {}", dom.attr(node, "epub:type"), dom.attr(node, "role"));
        let class = kotlin::from_units(java_trim(&dom.units(dom.attr(node, "class")))).to_lowercase();
        if self.epigraph.is_none()
            && (kind.contains("epigraph")
                || class.contains("epigraph")
                || (name == "blockquote" && self.prose == 0 && element_text(dom, node).len() < 400))
        {
            self.epigraph = Some(node);
        }
        if let Some(kind) = self.mark_kind(node, name, &kind) {
            let target = (kind == "note").then(|| dom.units(dom.attr(node, "href")));
            self.raws.push(Raw {
                kind,
                start: self.current.len(),
                end: self.current.len(),
                target,
            });
            self.open.insert(node, self.raws.len() - 1);
            self.raw.push(self.raws.len() - 1);
        }
        if name == "img" || name == "image" {
            self.figure(node);
        }
    }

    fn mark_kind(&self, node: NodeId, name: &str, kind: &str) -> Option<&'static str> {
        let dom = self.dom;
        let in_sup = || {
            dom.parent(node).and_then(|p| dom.normal_name(p)) == Some("sup")
                || dom
                    .elements(node)
                    .into_iter()
                    .any(|e| dom.normal_name(e) == Some("sup"))
        };
        if name == "a" && (kind.contains("noteref") || (dom.attr(node, "href").contains('#') && in_sup())) {
            Some("note")
        } else if matches!(name, "em" | "i" | "cite") {
            Some("em")
        } else if matches!(name, "strong" | "b") {
            Some("strong")
        } else {
            None
        }
    }

    fn figure(&mut self, node: NodeId) {
        let dom = self.dom;
        let src = [
            dom.attr(node, "src"),
            dom.attr(node, "xlink:href"),
            dom.attr(node, "href"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default();
        match resolve(self.archive_path, &dom.units(src)) {
            Ok(Some(path)) => {
                let alt = dom.units(dom.attr(node, "alt"));
                let alt = alt[..alt.len().min(300)].to_vec();
                self.figures.push((self.blocks.len(), path, alt));
            }
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
    }

    fn tail(&mut self, node: NodeId) {
        if self.error.is_some() || !self.dom.node(node).is_element_node() {
            return;
        }
        if let Some(index) = self.open.remove(&node) {
            self.raws[index].end = self.current.len();
        }
        let name = self.dom.normal_name(node).unwrap_or_default();
        if BLOCK_TAGS.contains(&name) || self.epigraph == Some(node) {
            self.flush();
        }
        if self.epigraph == Some(node) {
            self.epigraph = None;
        }
        if self.heading.as_deref() == Some(name) {
            self.heading = None;
        }
    }

    fn finish(mut self) -> Chapter {
        let separator = units("\n\n");
        let text = self.blocks.join(separator.as_slice());
        if !self.with_markup {
            return Chapter {
                text,
                marks: Vec::new(),
            };
        }
        // A picture sits where the block after it begins, or at the chapter's end.
        let mut offset = 0;
        let starts: Vec<usize> = self
            .blocks
            .iter()
            .map(|b| {
                let start = offset;
                offset += b.len() + 2;
                start
            })
            .collect();
        for (index, image, alt) in std::mem::take(&mut self.figures) {
            let place = starts.get(index).copied().unwrap_or(text.len());
            let mut mark = Mark::new(place, place, "figure");
            mark.image = Some(image);
            mark.alt = alt.iter().any(|&u| !is_whitespace_unit(u)).then_some(alt);
            self.marks.push(mark);
        }
        self.marks.sort_by_key(|m| m.start);
        Chapter {
            text,
            marks: self.marks,
        }
    }
}

/// Kotlin's `Char.isWhitespace()` on one UTF-16 unit.
fn is_whitespace_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace)
}

fn is_space_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_regex_z_or_space)
}

/// `normalize`: runs of `[\p{Z}\s]` as one space, one space trimmed from each end, and where each raw unit landed.
pub(crate) fn normalize(raw: &[u16]) -> (Vec<u16>, Vec<usize>) {
    let mut out = Vec::with_capacity(raw.len());
    let mut map = vec![0; raw.len() + 1];
    let mut i = 0;
    while i < raw.len() {
        if is_space_unit(raw[i]) {
            while i < raw.len() && is_space_unit(raw[i]) {
                map[i] = out.len();
                i += 1;
            }
            out.push(u16::from(b' '));
        } else {
            map[i] = out.len();
            out.push(raw[i]);
            i += 1;
        }
    }
    map[raw.len()] = out.len();
    let space = u16::from(b' ');
    let lead = usize::from(out.first() == Some(&space));
    let trail = usize::from(out.len() > lead && out.last() == Some(&space));
    let text = out[lead..out.len() - trail].to_vec();
    for m in &mut map {
        *m = m.saturating_sub(lead).min(text.len());
    }
    (text, map)
}

/// `resolve(from, src)`: the archive path `src` names from the chapter at `from`, `None` when it leaves the book.
/// A bad escape is `URLDecoder`'s `IllegalArgumentException`.
pub(crate) fn resolve(from: &str, src: &[u16]) -> Result<Option<Vec<u16>>, Failure> {
    let colon = u16::from(b':');
    if src.iter().all(|&u| is_whitespace_unit(u)) || src.contains(&colon) {
        return Ok(None);
    }
    let mut parts: Vec<Vec<u16>> = from
        .rsplit_once('/')
        .map_or("", |(dir, _)| dir)
        .split('/')
        .filter(|p| !p.is_empty())
        .map(units)
        .collect();
    let hash = src.iter().position(|&u| u == u16::from(b'#')).unwrap_or(src.len());
    let decoded = url_decode_units(&src[..hash]).map_err(|e| Failure::Invalid(e.to_string()))?;
    let (dot, slash) = (u16::from(b'.'), u16::from(b'/'));
    for part in decoded.split(|&u| u == slash) {
        match part {
            [] | [_] if part.iter().all(|&u| u == dot) => {}
            [a, b] if *a == dot && *b == dot => {
                if parts.pop().is_none() {
                    return Ok(None);
                }
            }
            part => parts.push(part.to_vec()),
        }
    }
    let joined = parts.join(&u16::from(b'/'));
    Ok(safe_path(&kotlin::from_units(&joined)).then_some(joined))
}
