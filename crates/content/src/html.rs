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

pub const DOCUMENT: NodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Namespace {
    Html,
    Svg,
    MathMl,
    Other,
}

#[derive(Debug)]
pub struct Dom {
    nodes: Vec<Node>,
    surrogates: Surrogates,
}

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
        self.nodes.get(id).unwrap_or(&sink::DETACHED)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.node(id).children
    }

    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.node(id).parent?;
        let siblings = &self.node(parent).children;
        let at = siblings.iter().position(|&c| c == id)?;
        siblings.get(at + 1).copied()
    }

    pub fn normal_name(&self, id: NodeId) -> Option<&str> {
        match &self.node(id).kind {
            Kind::Document => Some("#root"),
            Kind::Element { name, .. } => Some(name),
            Kind::Text { .. } | Kind::Other => None,
        }
    }

    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.node(id).kind, Kind::Element { .. } | Kind::Document)
    }

    pub fn attr(&self, id: NodeId, key: &str) -> &str {
        match &self.node(id).kind {
            Kind::Element { attrs, .. } => attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map_or("", |(_, v)| v.as_str()),
            Kind::Document | Kind::Text { .. } | Kind::Other => "",
        }
    }

    pub fn has_attr(&self, id: NodeId, key: &str) -> bool {
        match &self.node(id).kind {
            Kind::Element { attrs, .. } => attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(key)),
            Kind::Document | Kind::Text { .. } | Kind::Other => false,
        }
    }

    pub fn body(&self) -> Option<NodeId> {
        let html = self
            .node(DOCUMENT)
            .children
            .iter()
            .copied()
            .find(|&c| self.normal_name(c) == Some("html"))?;
        self.node(html)
            .children
            .iter()
            .copied()
            .find(|&c| matches!(self.normal_name(c), Some("body" | "frameset")))
    }

    pub fn elements(&self, root: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if self.is_element(id) {
                found.push(id);
            }
            stack.extend(self.node(id).children.iter().rev());
        }
        found
    }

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
            let parent = self.nodes.get_mut(id).and_then(|node| node.parent.take());
            if let Some(siblings) = parent.and_then(|parent| self.nodes.get_mut(parent)) {
                siblings.children.retain(|&c| c != id);
            }
        }
    }

    pub fn replace_with_inner(&mut self, outer: &str, inner: &str, attributes: &[&str], except: &[&str]) {
        for root in self.elements(DOCUMENT) {
            if self.normal_name(root) != Some(outer) || self.under(root, DOCUMENT, &[outer]) {
                continue;
            }
            let Some(parent) = self.parent(root) else {
                continue;
            };
            let kept: Vec<NodeId> = self
                .elements(root)
                .into_iter()
                .filter(|&id| self.normal_name(id) == Some(inner) && !self.under(id, root, except))
                .collect();
            for &id in &kept {
                self.bare(id, parent, attributes);
            }
            if let Some(node) = self.nodes.get_mut(root) {
                node.parent = None;
                node.children.clear();
            }
            if let Some(node) = self.nodes.get_mut(parent)
                && let Some(at) = node.children.iter().position(|&c| c == root)
            {
                node.children.splice(at..=at, kept);
            }
        }
    }

    fn bare(&mut self, id: NodeId, parent: NodeId, attributes: &[&str]) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        node.parent = Some(parent);
        node.children.clear();
        if let Kind::Element { attrs, .. } = &mut node.kind {
            attrs.retain(|(key, _)| attributes.contains(&key.as_str()));
        }
    }

    fn under(&self, id: NodeId, root: NodeId, names: &[&str]) -> bool {
        std::iter::successors(self.parent(id), |&at| self.parent(at))
            .take_while(|&at| at != root)
            .any(|at| self.normal_name(at).is_some_and(|name| names.contains(&name)))
    }

    pub fn element_by_id(&self, root: NodeId, id: &[u16]) -> Option<NodeId> {
        self.elements(root)
            .into_iter()
            .find(|&e| self.node(e).is_element_node() && self.units(self.attr(e, "id")) == id)
    }

    pub fn units(&self, text: &str) -> Vec<u16> {
        self.surrogates.units(text)
    }

    fn restore_raw_references(&mut self) {
        if self.surrogates.is_empty() {
            return;
        }
        let raw: Vec<NodeId> = (0..self.nodes.len())
            .filter(|&id| {
                let node = self.node(id);
                node.is_text() && node.parent.is_some_and(|p| self.node(p).is_html_named("plaintext"))
            })
            .collect();
        for id in raw {
            if let Some(Node {
                kind: Kind::Text { text, .. },
                ..
            }) = self.nodes.get_mut(id)
            {
                *text = self.surrogates.literal(text);
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Surrogates {
    stand_ins: HashMap<char, (String, u16)>,
}

impl Surrogates {
    fn is_empty(&self) -> bool {
        self.stand_ins.is_empty()
    }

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
            let (Some(literal), Some(before)) = (html.get(r.start..r.end), html.get(copied..r.start)) else {
                continue;
            };
            let stand_in = match by_literal.get(literal) {
                Some(&c) => c,
                None => match free.next().and_then(char::from_u32) {
                    Some(c) => {
                        by_literal.insert(literal, c);
                        stand_ins.insert(c, (literal.to_owned(), unit));
                        c
                    }
                    None => continue,
                },
            };
            out.push_str(before);
            out.push(stand_in);
            copied = r.end;
        }
        out.push_str(html.get(copied..).unwrap_or_default());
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

struct Reference {
    start: usize,
    end: usize,
    value: u32,
}

fn numeric_references(html: &str) -> Vec<Reference> {
    let bytes = html.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = html.get(at..).and_then(|rest| rest.find("&#")) {
        let start = at + offset;
        let mut p = start + 2;
        let hex = matches!(bytes.get(p), Some(b'x' | b'X'));
        if hex {
            p += 1;
        }
        let digits = p;
        while bytes
            .get(p)
            .is_some_and(|b| if hex { b.is_ascii_hexdigit() } else { b.is_ascii_digit() })
        {
            p += 1;
        }
        if p == digits {
            at = start + 2;
            continue;
        }
        let value = bytes.get(digits..p).unwrap_or_default().iter().fold(0u32, |v, &b| {
            let digit = char::from(b).to_digit(16).unwrap_or(0);
            v.saturating_mul(if hex { 16 } else { 10 }).saturating_add(digit)
        });
        if bytes.get(p) == Some(&b';') {
            p += 1;
        }
        found.push(Reference { start, end: p, value });
        at = p;
    }
    found
}
