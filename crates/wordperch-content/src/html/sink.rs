//! The tree html5ever builds: an arena of nodes, the way jsoup links them.

use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell};

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{Attribute, QualName};

use super::Namespace;

pub type NodeId = usize;

/// What a node is.
#[derive(Debug)]
pub enum Kind {
    Document,
    Element {
        /// jsoup's `normalName()`: the tag name in lower case.
        name: String,
        namespace: Namespace,
        /// Keys as jsoup writes them (`xlink:href` for a prefixed one), values as decoded.
        attrs: Vec<(String, String)>,
        integration_point: bool,
    },
    /// A text node; `data` when jsoup makes it a `DataNode` (the text of `script`, `style` and the like).
    Text {
        text: String,
        data: bool,
    },
    /// A comment, doctype or processing instruction: a sibling, but never text.
    Other,
}

/// One node of the tree.
#[derive(Debug)]
pub struct Node {
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub kind: Kind,
    qual: QualName,
}

impl Node {
    /// A jsoup `TextNode` (not a `DataNode`).
    pub fn is_text(&self) -> bool {
        matches!(self.kind, Kind::Text { data: false, .. })
    }

    /// An element (not the document).
    pub fn is_element_node(&self) -> bool {
        matches!(self.kind, Kind::Element { .. })
    }

    /// An HTML element named `local`.
    pub fn is_html_named(&self, local: &str) -> bool {
        matches!(&self.kind, Kind::Element { name, namespace: Namespace::Html, .. } if name == local)
    }

    /// The text of a text node (data or not).
    pub fn text(&self) -> Option<&str> {
        match &self.kind {
            Kind::Text { text, .. } => Some(text),
            _ => None,
        }
    }
}

fn namespace_of(name: &QualName) -> Namespace {
    match &*name.ns {
        "http://www.w3.org/1999/xhtml" => Namespace::Html,
        "http://www.w3.org/2000/svg" => Namespace::Svg,
        "http://www.w3.org/1998/Math/MathML" => Namespace::MathMl,
        _ => Namespace::Other,
    }
}

/// jsoup's `Tag.Data` tags: their text is a `DataNode`.
fn is_data(kind: &Kind) -> bool {
    match kind {
        Kind::Element {
            name,
            namespace: Namespace::Html,
            ..
        } => matches!(
            name.as_str(),
            "iframe" | "noembed" | "noframes" | "script" | "style" | "xmp"
        ),
        Kind::Element {
            name,
            namespace: Namespace::Svg,
            ..
        } => name == "script",
        _ => false,
    }
}

fn attribute_key(attribute: &Attribute) -> String {
    match &attribute.name.prefix {
        Some(prefix) => format!("{}:{}", &**prefix, &*attribute.name.local),
        None => attribute.name.local.to_string(),
    }
}

/// Where an appended run of text landed: the text node, and the byte range of the run in its text.
#[derive(Debug, Clone, Copy)]
pub(super) struct Appended {
    pub node: NodeId,
    pub start: usize,
    pub end: usize,
}

/// The insertion modes after `</body>` and after `</html>`, where jsoup sends whitespace elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum After {
    Body,
    Html,
}

/// The tree sink: nodes in a `RefCell` because html5ever's `TreeSink` takes `&self`.
#[derive(Debug)]
pub(super) struct Sink {
    nodes: RefCell<Vec<Node>>,
    /// Every run of text appended, in order.
    pub appended: RefCell<Vec<Appended>>,
    /// Each "unexpected token" parse error: in which of the after modes it came (if one), and how many runs of text
    /// had been appended by then.
    pub unexpected: RefCell<Vec<(Option<After>, usize)>>,
    /// The element made last.
    pub last_element: Cell<NodeId>,
}

impl Default for Sink {
    fn default() -> Self {
        Self {
            nodes: RefCell::new(vec![Node {
                parent: None,
                children: Vec::new(),
                kind: Kind::Document,
                qual: QualName::new(None, "".into(), "".into()),
            }]),
            appended: RefCell::default(),
            unexpected: RefCell::default(),
            last_element: Cell::new(0),
        }
    }
}

impl Sink {
    fn push(&self, kind: Kind, qual: QualName) -> NodeId {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node {
            parent: None,
            children: Vec::new(),
            kind,
            qual,
        });
        nodes.len() - 1
    }

    fn other(&self) -> NodeId {
        self.push(Kind::Other, QualName::new(None, "".into(), "".into()))
    }

    fn detach(nodes: &mut [Node], id: NodeId) {
        if let Some(parent) = nodes[id].parent.take() {
            nodes[parent].children.retain(|&c| c != id);
        }
    }

    /// Adds text to `merge_with` when that is a text node, else makes a new text node for `parent`.
    fn text_into(&self, parent: NodeId, merge_with: Option<NodeId>, text: &str) -> Option<NodeId> {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(previous) = merge_with
            && let Kind::Text { text: existing, .. } = &mut nodes[previous].kind
        {
            let start = existing.len();
            existing.push_str(text);
            self.appended.borrow_mut().push(Appended {
                node: previous,
                start,
                end: existing.len(),
            });
            return None;
        }
        let data = is_data(&nodes[parent].kind);
        nodes.push(Node {
            parent: None,
            children: Vec::new(),
            kind: Kind::Text {
                text: text.to_owned(),
                data,
            },
            qual: QualName::new(None, "".into(), "".into()),
        });
        let node = nodes.len() - 1;
        self.appended.borrow_mut().push(Appended {
            node,
            start: 0,
            end: text.len(),
        });
        Some(node)
    }

    /// Takes the given runs of text out of the nodes they went to and appends them, in order, to `to`, as jsoup
    /// puts whitespace after `</body>` in the `html` element and after `</html>` in the document. A text node left
    /// empty goes too.
    pub(super) fn move_text(&self, runs: &[Appended], to: NodeId) {
        let mut moved = Vec::with_capacity(runs.len());
        {
            let mut nodes = self.nodes.borrow_mut();
            for run in runs.iter().rev() {
                if let Kind::Text { text, .. } = &mut nodes[run.node].kind
                    && run.end <= text.len()
                {
                    moved.push(text.drain(run.start..run.end).collect::<String>());
                    if text.is_empty() {
                        Self::detach(&mut nodes, run.node);
                    }
                }
            }
        }
        let text: String = moved.iter().rev().map(String::as_str).collect();
        if !text.is_empty() {
            self.append(&to, NodeOrText::AppendText(StrTendril::from(text)));
        }
    }

    /// The `html` element, if the document has one.
    pub(super) fn html_element(&self) -> Option<NodeId> {
        let nodes = self.nodes.borrow();
        nodes[0]
            .children
            .iter()
            .copied()
            .find(|&c| matches!(&nodes[c].kind, Kind::Element { name, .. } if name == "html"))
    }
}

impl TreeSink for Sink {
    type Handle = NodeId;
    type Output = Vec<Node>;
    type ElemName<'a> = Ref<'a, QualName>;

    fn finish(self) -> Vec<Node> {
        self.nodes.into_inner()
    }

    fn parse_error(&self, msg: Cow<'static, str>) {
        // "Unexpected token" (with `exact_errors`, naming the mode), and the end tags ignored for want of a body.
        if msg.starts_with("Unexpected token") || msg.ends_with("with no <body> in scope") {
            let after = if msg.ends_with(" in insertion mode AfterBody") {
                Some(After::Body)
            } else if msg.ends_with(" in insertion mode AfterAfterBody") {
                Some(After::Html)
            } else {
                None
            };
            let appended = self.appended.borrow().len();
            self.unexpected.borrow_mut().push((after, appended));
        }
    }

    fn get_document(&self) -> NodeId {
        0
    }

    fn elem_name<'a>(&'a self, target: &'a NodeId) -> Ref<'a, QualName> {
        Ref::map(self.nodes.borrow(), |nodes| &nodes[*target].qual)
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> NodeId {
        let kind = Kind::Element {
            name: name.local.to_string().to_ascii_lowercase(),
            namespace: namespace_of(&name),
            attrs: attrs.iter().map(|a| (attribute_key(a), a.value.to_string())).collect(),
            integration_point: flags.mathml_annotation_xml_integration_point,
        };
        let element = self.push(kind, name);
        self.last_element.set(element);
        element
    }

    fn create_comment(&self, _text: StrTendril) -> NodeId {
        self.other()
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> NodeId {
        self.other()
    }

    fn append(&self, parent: &NodeId, child: NodeOrText<NodeId>) {
        let child = match child {
            NodeOrText::AppendNode(node) => node,
            NodeOrText::AppendText(text) => {
                let last = self.nodes.borrow()[*parent].children.last().copied();
                match self.text_into(*parent, last, &text) {
                    Some(node) => node,
                    None => return,
                }
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        Self::detach(&mut nodes, child);
        nodes[child].parent = Some(*parent);
        nodes[*parent].children.push(child);
    }

    fn append_based_on_parent_node(&self, element: &NodeId, prev_element: &NodeId, child: NodeOrText<NodeId>) {
        if self.nodes.borrow()[*element].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(&self, _name: StrTendril, _public_id: StrTendril, _system_id: StrTendril) {
        let node = self.other();
        self.append(&0, NodeOrText::AppendNode(node));
    }

    fn get_template_contents(&self, target: &NodeId) -> NodeId {
        // jsoup keeps a template's contents as its children.
        *target
    }

    fn same_node(&self, x: &NodeId, y: &NodeId) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &NodeId, new_node: NodeOrText<NodeId>) {
        let Some(parent) = self.nodes.borrow()[*sibling].parent else {
            return;
        };
        let child = match new_node {
            NodeOrText::AppendNode(node) => node,
            NodeOrText::AppendText(text) => {
                let previous = {
                    let nodes = self.nodes.borrow();
                    let siblings = &nodes[parent].children;
                    siblings
                        .iter()
                        .position(|c| c == sibling)
                        .and_then(|at| at.checked_sub(1))
                        .map(|at| siblings[at])
                };
                match self.text_into(parent, previous, &text) {
                    Some(node) => node,
                    None => return,
                }
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        Self::detach(&mut nodes, child);
        let at = nodes[parent]
            .children
            .iter()
            .position(|c| c == sibling)
            .unwrap_or(nodes[parent].children.len());
        nodes[parent].children.insert(at, child);
        nodes[child].parent = Some(parent);
    }

    fn add_attrs_if_missing(&self, target: &NodeId, add: Vec<Attribute>) {
        let mut nodes = self.nodes.borrow_mut();
        if let Kind::Element { attrs, .. } = &mut nodes[*target].kind {
            for attribute in &add {
                let key = attribute_key(attribute);
                if !attrs.iter().any(|(k, _)| *k == key) {
                    attrs.push((key, attribute.value.to_string()));
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &NodeId) {
        Self::detach(&mut self.nodes.borrow_mut(), *target);
    }

    fn reparent_children(&self, node: &NodeId, new_parent: &NodeId) {
        let mut nodes = self.nodes.borrow_mut();
        let children = std::mem::take(&mut nodes[*node].children);
        for &child in &children {
            nodes[child].parent = Some(*new_parent);
        }
        nodes[*new_parent].children.extend(children);
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &NodeId) -> bool {
        matches!(
            self.nodes.borrow()[*handle].kind,
            Kind::Element {
                integration_point: true,
                ..
            }
        )
    }
}
