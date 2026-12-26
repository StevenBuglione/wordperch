use std::collections::{HashMap, HashSet};

use wordperch_core::utf16;

use super::{Failure, safe_path};
use crate::html::text::{element_text, java_trim, traverse};
use crate::html::{Dom, NodeId};
use crate::java::text::is_regex_z_or_space;
use crate::java::uri::url_decode_units;

const REMOVED: &[&str] = &["script", "style", "template", "noscript", "math", "iframe", "object"];
const DRAWN_FROM: &[&str] = &["xlink:href", "href"];
const UNSEEN: &[&str] = &["defs", "symbol", "pattern", "mask", "clippath"];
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    pub start: usize,
    pub end: usize,
    pub kind: &'static str,
    pub level: Option<u32>,
    pub target: Option<Vec<u16>>,
    pub note: Option<Vec<u16>>,
    pub image: Option<Vec<u16>>,
    pub alt: Option<Vec<u16>>,
    pub drawn: bool,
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
            drawn: false,
        }
    }
}

struct Raw {
    kind: &'static str,
    start: usize,
    end: usize,
    target: Option<Vec<u16>>,
}

pub(crate) struct Chapter {
    pub text: Vec<u16>,
    pub marks: Vec<Mark>,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn readable(mut dom: Dom) -> Dom {
    dom.remove_matching(REMOVED, &["hidden"]);
    dom.replace_with_inner("svg", "image", DRAWN_FROM, UNSEEN);
    dom
}

pub(crate) fn read(dom: Dom, archive_path: &str, with_markup: bool) -> Result<Chapter, Failure> {
    let dom = readable(dom);
    let nowhere = HashSet::new();
    let mut walk = walked(&dom, archive_path, with_markup, &nowhere);
    match walk.error.take() {
        Some(error) => Err(error),
        None => Ok(walk.finish()),
    }
}

pub(crate) fn places(readable: &Dom, wanted: &HashSet<NodeId>) -> HashMap<NodeId, usize> {
    let walk = walked(readable, "", false, wanted);
    let end = walk.at;
    let mut found = walk.found;
    found.extend(walk.waiting.into_iter().map(|(node, _)| (node, end)));
    found
}

fn walked<'a>(dom: &'a Dom, archive_path: &'a str, with_markup: bool, wanted: &'a HashSet<NodeId>) -> Walk<'a> {
    let mut walk = Walk {
        dom,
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
        wanted,
        waiting: Vec::new(),
        found: HashMap::new(),
    };
    if let Some(body) = dom.body() {
        let walk = std::cell::RefCell::new(&mut walk);
        traverse(
            dom,
            body,
            |node| walk.borrow_mut().head(node),
            |node| walk.borrow_mut().tail(node),
        );
    }
    if walk.error.is_none() {
        walk.flush();
    }
    walk
}

struct Walk<'a> {
    dom: &'a Dom,
    archive_path: &'a str,
    with_markup: bool,
    blocks: Vec<Vec<u16>>,
    current: Vec<u16>,
    raws: Vec<Raw>,
    raw: Vec<usize>,
    open: HashMap<NodeId, usize>,
    marks: Vec<Mark>,
    figures: Vec<(usize, Mark)>,
    heading: Option<String>,
    epigraph: Option<NodeId>,
    prose: usize,
    at: usize,
    error: Option<Failure>,
    wanted: &'a HashSet<NodeId>,
    waiting: Vec<(NodeId, usize)>,
    found: HashMap<NodeId, usize>,
}

impl Walk<'_> {
    fn flush(&mut self) {
        let (normalized, map) = normalize(&self.current);
        if normalized.is_empty() {
            for (_, raw) in &mut self.waiting {
                *raw = 0;
            }
        } else {
            let base = if self.blocks.is_empty() { 0 } else { self.at + 2 };
            if self.with_markup {
                self.place_marks(base, normalized.len(), &map);
            }
            self.settle(base, normalized.len(), &map);
            self.at = base + normalized.len();
            self.blocks.push(normalized);
        }
        self.raw.clear();
        self.current.clear();
    }

    fn settle(&mut self, base: usize, length: usize, map: &[usize]) {
        for (node, raw) in std::mem::take(&mut self.waiting) {
            match map.get(raw) {
                Some(&at) if at < length => {
                    self.found.insert(node, base + at);
                }
                _ => self.waiting.push((node, 0)),
            }
        }
    }

    fn place_marks(&mut self, base: usize, length: usize, map: &[usize]) {
        if let Some(heading) = &self.heading {
            let mut mark = Mark::new(base, base + length, "heading");
            mark.level = heading.get(1..).and_then(|level| level.parse().ok());
            self.marks.push(mark);
        }
        if self.epigraph.is_some() && self.heading.is_none() {
            self.marks.push(Mark::new(base, base + length, "epigraph"));
        } else if self.heading.is_none() {
            self.prose += 1;
        }
        let Some(last) = map.len().checked_sub(1) else {
            return;
        };
        for &index in &self.raw {
            let Some(r) = self.raws.get(index) else {
                continue;
            };
            let (Some(&from), Some(&to)) = (map.get(r.start.min(last)), map.get(r.end.min(last))) else {
                continue;
            };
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
        if self.wanted.contains(&node) {
            self.waiting.push((node, self.current.len()));
        }
        if !self.with_markup {
            return;
        }
        if matches!(name.as_bytes(), [b'h', b'1'..=b'6']) {
            self.heading = Some(name.to_owned());
        }
        let kind = format!("{} {}", dom.attr(node, "epub:type"), dom.attr(node, "role"));
        let class = utf16::from_units(java_trim(&dom.units(dom.attr(node, "class")))).to_lowercase();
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
        let drawn = dom.normal_name(node) == Some("image");
        if drawn && src.trim_start().starts_with(['/', '\\']) {
            return;
        }
        match resolve(self.archive_path, &dom.units(src)) {
            Ok(Some(path)) => {
                let alt = dom.units(dom.attr(node, "alt"));
                let alt = alt.get(..alt.len().min(300)).unwrap_or_default().to_vec();
                let mut mark = Mark::new(0, 0, "figure");
                mark.image = Some(path);
                mark.alt = alt.iter().any(|&u| !is_whitespace_unit(u)).then_some(alt);
                mark.drawn = drawn;
                self.figures.push((self.blocks.len(), mark));
            }
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
    }

    fn tail(&mut self, node: NodeId) {
        if self.error.is_some() || !self.dom.node(node).is_element_node() {
            return;
        }
        if let Some(index) = self.open.remove(&node)
            && let Some(raw) = self.raws.get_mut(index)
        {
            raw.end = self.current.len();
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
        for (index, mut mark) in std::mem::take(&mut self.figures) {
            let place = starts.get(index).copied().unwrap_or(text.len());
            (mark.start, mark.end) = (place, place);
            self.marks.push(mark);
        }
        self.marks.sort_by_key(|m| m.start);
        Chapter {
            text,
            marks: self.marks,
        }
    }
}

fn is_whitespace_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}

fn is_space_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_regex_z_or_space)
}

pub(crate) fn normalize(raw: &[u16]) -> (Vec<u16>, Vec<usize>) {
    let mut out = Vec::with_capacity(raw.len());
    let mut map = vec![0; raw.len() + 1];
    let space = u16::from(b' ');
    let mut i = 0;
    while let Some(&unit) = raw.get(i) {
        let written = out.len();
        if is_space_unit(unit) {
            let run = raw.iter().skip(i).take_while(|&&u| is_space_unit(u)).count();
            map.get_mut(i..i + run).unwrap_or_default().fill(written);
            i += run;
            out.push(space);
        } else {
            if let Some(slot) = map.get_mut(i) {
                *slot = written;
            }
            out.push(unit);
            i += 1;
        }
    }
    if let Some(slot) = map.last_mut() {
        *slot = out.len();
    }
    let lead = usize::from(out.first() == Some(&space));
    let trail = usize::from(out.len() > lead && out.last() == Some(&space));
    let text = out.get(lead..out.len() - trail).unwrap_or_default().to_vec();
    for m in &mut map {
        *m = m.saturating_sub(lead).min(text.len());
    }
    (text, map)
}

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
    let decoded = url_decode_units(src.get(..hash).unwrap_or_default()).map_err(|e| Failure::Invalid(e.to_string()))?;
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
    Ok(safe_path(&utf16::from_units(&joined)).then_some(joined))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html;

    fn pictures(body: &str) -> (String, Vec<(usize, String)>) {
        let page = format!("<html><body>{body}</body></html>");
        let chapter = read(html::parse(&page), "text/cover.xhtml", true).unwrap_or_else(|_| Chapter {
            text: Vec::new(),
            marks: Vec::new(),
        });
        let found = chapter
            .marks
            .iter()
            .filter_map(|m| Some((m.start, utf16::from_units(m.image.as_ref()?))))
            .collect();
        (utf16::from_units(&chapter.text), found)
    }

    #[test]
    fn a_cover_drawn_with_svg_is_a_picture() {
        let cover = r#"<div><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
            viewBox="0 0 600 900"><title>Cover</title><g><image width="600" height="900"
            xlink:href="../images/cover.jpg"/></g></svg></div>"#;
        assert_eq!(
            pictures(cover),
            (String::new(), vec![(0, "images/cover.jpg".to_owned())])
        );
    }

    #[test]
    fn an_svg_without_a_picture_leaves_nothing_behind() {
        let drawing = r#"<p>Low tide.</p><svg><text>Not book text</text><defs><image href="mask.png"/></defs>
            <path d="M0 0"/></svg><p>High tide.</p><svg hidden><image href="gone.png"/></svg>"#;
        assert_eq!(pictures(drawing), ("Low tide.\n\nHigh tide.".to_owned(), Vec::new()));
    }

    #[test]
    fn nothing_but_the_picture_leaves_an_svg() {
        let page = r#"<p>One.</p><svg onload="run()"><script>run()</script><style>p{color:red}</style>
            <a xlink:href="https://example.test/"><text>Follow me</text>
            <image id="c" class="epigraph" epub:type="noteref" onclick="run()" alt="run" xlink:href="map.png">
            <title>Hidden</title></image></a><foreignObject><p>Smuggled</p></foreignObject></svg><p>Two.</p>"#;
        let dom = readable(html::parse(&format!("<html><body>{page}</body></html>")));
        let left: Vec<(String, String)> = dom
            .elements(html::DOCUMENT)
            .into_iter()
            .filter(|&id| dom.normal_name(id) == Some("image"))
            .flat_map(|id| match &dom.node(id).kind {
                html::Kind::Element { attrs, .. } => attrs.clone(),
                html::Kind::Document | html::Kind::Text { .. } | html::Kind::Other => Vec::new(),
            })
            .collect();
        assert_eq!(left, [("xlink:href".to_owned(), "map.png".to_owned())]);
        for gone in ["svg", "script", "style", "a", "text", "title", "foreignobject"] {
            assert!(
                !dom.elements(html::DOCUMENT)
                    .into_iter()
                    .any(|id| dom.normal_name(id) == Some(gone)),
                "{gone}"
            );
        }
        assert_eq!(
            pictures(page),
            ("One.\n\nTwo.".to_owned(), vec![(6, "text/map.png".to_owned())])
        );
    }

    #[test]
    fn an_svg_picture_from_outside_the_book_is_left_out() {
        for address in [
            "https://example.test/a.png",
            "//example.test/a.png",
            " //example.test/a.png",
            "\\\\example.test\\a.png",
            "/etc/a.png",
            "../../a.png",
            "data:image/png;base64,AAAA",
            "javascript:run()",
            "file:///etc/a.png",
            "",
        ] {
            let page = format!(r#"<svg><image xlink:href="{address}"/></svg>"#);
            assert_eq!(pictures(&page), (String::new(), Vec::new()), "{address}");
        }
    }

    #[test]
    fn a_drawing_never_breaks_the_line_it_stands_in() {
        let page = r#"<p>Low<svg class="epigraph"><svg><image href="map.png"/></svg></svg>tide.</p>"#;
        assert_eq!(
            pictures(page),
            ("Lowtide.".to_owned(), vec![(0, "text/map.png".to_owned())])
        );
    }

    #[test]
    fn a_picture_in_an_svg_keeps_its_place_between_paragraphs() {
        let page = r#"<p>One.</p><svg><image href="map.png"/></svg><p>Two.</p>"#;
        assert_eq!(
            pictures(page),
            ("One.\n\nTwo.".to_owned(), vec![(6, "text/map.png".to_owned())])
        );
    }
}
