//! HTML as `Jsoup.parse` (jsoup 1.24.1) reads it for the Kotlin server: html5ever builds the tree, and this module
//! keeps the parts of jsoup's model the EPUB code looks at.
//!
//! - The parse follows the HTML5 tree-construction rules on both sides, with scripting on, a leading byte order
//!   mark kept as text and `<template>` contents kept as ordinary children. Where jsoup departs from the rules,
//!   [`tokens`] follows jsoup: CR and CRLF kept, whitespace after `</body>` and `</html>` outside the body, and
//!   a `<noscript>` read as markup of its own.
//! - Text inside jsoup's "data" elements (`script`, `style`, `iframe`, `noembed`, `noframes`, `xmp`, SVG `script`)
//!   is a `DataNode` in jsoup, not text; [`Node::is_text`] says which is which.
//! - A numeric reference to a surrogate (`&#55296;`) is a lone UTF-16 unit in jsoup's strings, where html5ever
//!   gives U+FFFD. [`Surrogates`] swaps each such reference for a private-use stand-in before parsing, and
//!   [`Dom::units`] turns the stand-ins back into the code units jsoup holds, so every length, offset and comparison
//!   is jsoup's; `wordperch_domain::kotlin::from_units` then writes an unpaired one as `?`, as the JVM writes it.
//!
//! What html5ever does differently from jsoup, and which this module does not hide, is listed in
//! `docs/v2.0/platform/rust-server.md` (Book formats, EPUB).

mod island;
mod sink;
pub mod text;
mod tokens;

use std::collections::HashMap;

use html5ever::interface::TreeSink;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{BufferQueue, Tokenizer, TokenizerOpts};
use html5ever::tree_builder::{TreeBuilder, TreeBuilderOpts};
use html5ever::{ParseOpts, TokenizerResult};

pub use sink::{Kind, Node, NodeId};

/// The document node's id.
pub const DOCUMENT: NodeId = 0;

/// An element's namespace, as far as jsoup's tag options tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Namespace {
    Html,
    Svg,
    MathMl,
    Other,
}

/// A parsed HTML document.
#[derive(Debug)]
pub struct Dom {
    nodes: Vec<Node>,
    surrogates: Surrogates,
}

/// Scripting on; the tree builder's errors exact, so [`tokens`] can tell which insertion mode an unexpected token
/// came in.
fn options() -> ParseOpts {
    ParseOpts {
        tokenizer: TokenizerOpts {
            discard_bom: false,
            ..TokenizerOpts::default()
        },
        tree_builder: TreeBuilderOpts {
            scripting_enabled: true,
            exact_errors: true,
            ..TreeBuilderOpts::default()
        },
    }
}

/// `Jsoup.parse(html)`.
pub fn parse(html: &str) -> Dom {
    let (input, surrogates) = Surrogates::protect(html);
    let opts = options();
    let builder = TreeBuilder::new(sink::Sink::default(), opts.tree_builder);
    let tokenizer = Tokenizer::new(tokens::Jsoup::new(builder, &input), opts.tokenizer);
    let queue = BufferQueue::default();
    queue.push_back(StrTendril::from(input.as_str()));
    while !matches!(tokenizer.feed(&queue), TokenizerResult::Done) {}
    tokenizer.end();
    let nodes = tokenizer.sink.builder.sink.finish();
    let mut dom = Dom { nodes, surrogates };
    dom.restore_raw_references();
    dom
}

impl Dom {
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id].parent
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id].children
    }

    /// `Node.nextSibling()`.
    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes[id].parent?;
        let siblings = &self.nodes[parent].children;
        let at = siblings.iter().position(|&c| c == id)?;
        siblings.get(at + 1).copied()
    }

    /// `Element.normalName()`: the lower-case tag name; `#root` for the document, `None` for other nodes.
    pub fn normal_name(&self, id: NodeId) -> Option<&str> {
        match &self.nodes[id].kind {
            Kind::Document => Some("#root"),
            Kind::Element { name, .. } => Some(name),
            _ => None,
        }
    }

    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.nodes[id].kind, Kind::Element { .. } | Kind::Document)
    }

    /// `Node.attr(key)`: the first attribute whose key matches ignoring ASCII case, or the empty string.
    pub fn attr(&self, id: NodeId, key: &str) -> &str {
        match &self.nodes[id].kind {
            Kind::Element { attrs, .. } => attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map_or("", |(_, v)| v.as_str()),
            _ => "",
        }
    }

    /// `Node.hasAttr(key)`.
    pub fn has_attr(&self, id: NodeId, key: &str) -> bool {
        match &self.nodes[id].kind {
            Kind::Element { attrs, .. } => attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(key)),
            _ => false,
        }
    }

    /// `Document.body()`: the first `body` or `frameset` child of the `html` element; `None` where jsoup would add
    /// an empty one.
    pub fn body(&self) -> Option<NodeId> {
        let html = self.nodes[DOCUMENT]
            .children
            .iter()
            .copied()
            .find(|&c| self.normal_name(c) == Some("html"))?;
        self.nodes[html]
            .children
            .iter()
            .copied()
            .find(|&c| matches!(self.normal_name(c), Some("body" | "frameset")))
    }

    /// Every element under and including `root`, in document order.
    pub fn elements(&self, root: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if self.is_element(id) {
                found.push(id);
            }
            stack.extend(self.nodes[id].children.iter().rev());
        }
        found
    }

    /// `Element.select(...).remove()` for a selector list of tag names and `[attribute]`s.
    pub fn remove_matching(&mut self, names: &[&str], attributes: &[&str]) {
        let matching: Vec<NodeId> = self
            .elements(DOCUMENT)
            .into_iter()
            .filter(|&id| {
                self.normal_name(id).is_some_and(|n| names.contains(&n))
                    || attributes.iter().any(|a| self.has_attr(id, a))
            })
            .collect();
        for id in matching {
            if let Some(parent) = self.nodes[id].parent.take() {
                self.nodes[parent].children.retain(|&c| c != id);
            }
        }
    }

    /// `Element.getElementById(id)`: the first element under `root`, in document order, whose `id` is `id`.
    pub fn element_by_id(&self, root: NodeId, id: &[u16]) -> Option<NodeId> {
        self.elements(root)
            .into_iter()
            .find(|&e| self.nodes[e].is_element_node() && self.units(self.attr(e, "id")) == id)
    }

    /// Text from this document as jsoup holds it: UTF-16 units, with a surrogate reference's own unit.
    pub fn units(&self, text: &str) -> Vec<u16> {
        self.surrogates.units(text)
    }

    /// Text under the parsed elements of a raw-text element jsoup reads as text without decoding references
    /// (`plaintext`) gets the references back as written.
    fn restore_raw_references(&mut self) {
        if self.surrogates.is_empty() {
            return;
        }
        let raw: Vec<NodeId> = (0..self.nodes.len())
            .filter(|&id| {
                self.nodes[id].is_text()
                    && self.nodes[id]
                        .parent
                        .is_some_and(|p| self.nodes[p].is_html_named("plaintext"))
            })
            .collect();
        for id in raw {
            if let Kind::Text { text, .. } = &mut self.nodes[id].kind {
                *text = self.surrogates.literal(text);
            }
        }
    }
}

/// Numeric references to surrogate code points, each swapped for a private-use stand-in while html5ever parses.
#[derive(Debug, Default)]
pub struct Surrogates {
    /// stand-in → (the reference as written, the UTF-16 unit jsoup decodes it to)
    stand_ins: HashMap<char, (String, u16)>,
}

impl Surrogates {
    fn is_empty(&self) -> bool {
        self.stand_ins.is_empty()
    }

    /// `html` with each numeric reference to a surrogate replaced by a stand-in that occurs nowhere else in it,
    /// neither as a character nor through a reference.
    fn protect(html: &str) -> (String, Self) {
        let references = numeric_references(html);
        if !references.iter().any(|r| (0xD800..=0xDFFF).contains(&r.value)) {
            return (html.to_owned(), Self::default());
        }
        let mut taken: std::collections::HashSet<u32> = html.chars().map(u32::from).collect();
        taken.extend(references.iter().map(|r| r.value));
        let mut free = (0xE000..=0xF8FF_u32).filter(|c| !taken.contains(c));
        let mut by_literal: HashMap<&str, char> = HashMap::new();
        let mut stand_ins = HashMap::new();
        let mut out = String::with_capacity(html.len());
        let mut copied = 0;
        for (r, unit) in references.iter().filter_map(|r| {
            Some((
                r,
                u16::try_from(r.value).ok().filter(|u| (0xD800..=0xDFFF).contains(u))?,
            ))
        }) {
            let literal = &html[r.start..r.end];
            let stand_in = match by_literal.get(literal) {
                Some(&c) => c,
                // More distinct references than private-use characters: leave the rest to html5ever (U+FFFD).
                None => match free.next().and_then(char::from_u32) {
                    Some(c) => {
                        by_literal.insert(literal, c);
                        stand_ins.insert(c, (literal.to_owned(), unit));
                        c
                    }
                    None => continue,
                },
            };
            out.push_str(&html[copied..r.start]);
            out.push(stand_in);
            copied = r.end;
        }
        out.push_str(&html[copied..]);
        (out, Self { stand_ins })
    }

    fn units(&self, text: &str) -> Vec<u16> {
        let mut units = Vec::with_capacity(text.len());
        for c in text.chars() {
            match self.stand_ins.get(&c) {
                Some(&(_, unit)) => units.push(unit),
                None => units.extend(c.encode_utf16(&mut [0; 2]).iter()),
            }
        }
        units
    }

    fn literal(&self, text: &str) -> String {
        text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
            match self.stand_ins.get(&c) {
                Some((literal, _)) => out.push_str(literal),
                None => out.push(c),
            }
            out
        })
    }
}

/// A numeric character reference as jsoup's tokeniser reads one: `&#`, an optional `x`, digits, an optional `;`.
struct Reference {
    start: usize,
    end: usize,
    value: u32,
}

fn numeric_references(html: &str) -> Vec<Reference> {
    let bytes = html.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = html[at..].find("&#") {
        let start = at + offset;
        let mut p = start + 2;
        let hex = p < bytes.len() && (bytes[p] == b'x' || bytes[p] == b'X');
        if hex {
            p += 1;
        }
        let digits = p;
        while p < bytes.len()
            && (if hex {
                bytes[p].is_ascii_hexdigit()
            } else {
                bytes[p].is_ascii_digit()
            })
        {
            p += 1;
        }
        if p == digits {
            at = start + 2;
            continue;
        }
        let value = bytes[digits..p].iter().fold(0u32, |v, &b| {
            let digit = char::from(b).to_digit(16).unwrap_or(0);
            v.saturating_mul(if hex { 16 } else { 10 }).saturating_add(digit)
        });
        if p < bytes.len() && bytes[p] == b';' {
            p += 1;
        }
        found.push(Reference { start, end: p, value });
        at = p;
    }
    found
}
