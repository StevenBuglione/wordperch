use std::collections::{HashMap, HashSet};

use wordperch_core::utf16;

use super::{Failure, safe_path};
use crate::html::text::{element_text, java_trim, traverse};
use crate::html::{Dom, NodeId};
use crate::java::text::is_regex_z_or_space;
use crate::java::uri::url_decode_units;

const REMOVED: &[&str] = &[
    "script", "style", "template", "noscript", "svg", "math", "iframe", "object",
];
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
    figures: Vec<(usize, Vec<u16>, Vec<u16>)>,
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
        match resolve(self.archive_path, &dom.units(src)) {
            Ok(Some(path)) => {
                let alt = dom.units(dom.attr(node, "alt"));
                let alt = alt.get(..alt.len().min(300)).unwrap_or_default().to_vec();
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
