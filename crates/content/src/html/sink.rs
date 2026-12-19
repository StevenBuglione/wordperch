use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell};

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{Attribute, QualName, local_name, ns};

use super::Namespace;

pub type NodeId = usize;

#[derive(Debug)]
pub enum Kind {
    Document,
    Element {
        name: String,
        namespace: Namespace,
        attrs: Vec<(String, String)>,
        integration_point: bool,
    },
    Text {
        text: String,
        data: bool,
    },
    Other,
}

#[derive(Debug)]
pub struct Node {
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub kind: Kind,
    qual: QualName,
}

pub(super) static DETACHED: Node = Node {
    parent: None,
    children: Vec::new(),
    kind: Kind::Other,
    qual: QualName {
        prefix: None,
        ns: ns!(),
        local: local_name!(""),
    },
};

impl Node {
    pub fn is_text(&self) -> bool {
        matches!(self.kind, Kind::Text { data: false, .. })
    }

    pub fn is_element_node(&self) -> bool {
        matches!(self.kind, Kind::Element { .. })
    }

    pub fn is_html_named(&self, local: &str) -> bool {
        matches!(&self.kind, Kind::Element { name, namespace: Namespace::Html, .. } if name == local)
    }

    pub fn text(&self) -> Option<&str> {
        match &self.kind {
            Kind::Text { text, .. } => Some(text),
            Kind::Document | Kind::Element { .. } | Kind::Other => None,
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
        Kind::Element { .. } | Kind::Document | Kind::Text { .. } | Kind::Other => false,
    }
}

fn attribute_key(attribute: &Attribute) -> String {
    match &attribute.name.prefix {
        Some(prefix) => format!("{}:{}", &**prefix, &*attribute.name.local),
        None => attribute.name.local.to_string(),
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Appended {
    pub node: NodeId,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum After {
    Body,
    Html,
}

#[derive(Debug)]
pub(super) struct Sink {
    nodes: RefCell<Vec<Node>>,
    pub appended: RefCell<Vec<Appended>>,
    pub unexpected: RefCell<Vec<(Option<After>, usize)>>,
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
        let parent = nodes.get_mut(id).and_then(|node| node.parent.take());
        if let Some(parent) = parent.and_then(|parent| nodes.get_mut(parent)) {
            parent.children.retain(|&c| c != id);
        }
    }

    fn take_run(nodes: &mut [Node], run: Appended) -> Option<String> {
        let Some(Node {
            kind: Kind::Text { text, .. },
            ..
        }) = nodes.get_mut(run.node)
        else {
            return None;
        };
        if run.end > text.len() {
            return None;
        }
        let taken = text.drain(run.start..run.end).collect::<String>();
        if text.is_empty() {
            Self::detach(nodes, run.node);
        }
        Some(taken)
    }

    fn text_into(&self, parent: NodeId, merge_with: Option<NodeId>, text: &str) -> Option<NodeId> {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(previous) = merge_with
            && let Some(Node {
                kind: Kind::Text { text: existing, .. },
                ..
            }) = nodes.get_mut(previous)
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
        let data = nodes.get(parent).is_some_and(|node| is_data(&node.kind));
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

    pub(super) fn move_text(&self, runs: &[Appended], to: NodeId) {
        let mut moved = Vec::with_capacity(runs.len());
        let mut nodes = self.nodes.borrow_mut();
        for run in runs.iter().rev() {
            if let Some(taken) = Self::take_run(&mut nodes, *run) {
                moved.push(taken);
            }
        }
        drop(nodes);
        let text: String = moved.iter().rev().map(String::as_str).collect();
        if !text.is_empty() {
            self.append(&to, NodeOrText::AppendText(StrTendril::from(text)));
        }
    }

    pub(super) fn html_element(&self) -> Option<NodeId> {
        let nodes = self.nodes.borrow();
        nodes.first()?.children.iter().copied().find(
            |&c| matches!(nodes.get(c).map(|node| &node.kind), Some(Kind::Element { name, .. }) if name == "html"),
        )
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
        Ref::map(self.nodes.borrow(), |nodes| {
            nodes.get(*target).map_or(&DETACHED.qual, |node| &node.qual)
        })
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
                let last = self
                    .nodes
                    .borrow()
                    .get(*parent)
                    .and_then(|node| node.children.last().copied());
                match self.text_into(*parent, last, &text) {
                    Some(node) => node,
                    None => return,
                }
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        Self::detach(&mut nodes, child);
        if let Some(node) = nodes.get_mut(child) {
            node.parent = Some(*parent);
        }
        if let Some(node) = nodes.get_mut(*parent) {
            node.children.push(child);
        }
    }

    fn append_based_on_parent_node(&self, element: &NodeId, prev_element: &NodeId, child: NodeOrText<NodeId>) {
        if self
            .nodes
            .borrow()
            .get(*element)
            .is_some_and(|node| node.parent.is_some())
        {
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
        *target
    }

    fn same_node(&self, x: &NodeId, y: &NodeId) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &NodeId, new_node: NodeOrText<NodeId>) {
        let Some(parent) = self.nodes.borrow().get(*sibling).and_then(|node| node.parent) else {
            return;
        };
        let child = match new_node {
            NodeOrText::AppendNode(node) => node,
            NodeOrText::AppendText(text) => {
                let previous = {
                    let nodes = self.nodes.borrow();
                    let siblings = nodes.get(parent).map_or(&[][..], |node| node.children.as_slice());
                    siblings
                        .iter()
                        .position(|c| c == sibling)
                        .and_then(|at| at.checked_sub(1))
                        .and_then(|at| siblings.get(at).copied())
                };
                match self.text_into(parent, previous, &text) {
                    Some(node) => node,
                    None => return,
                }
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        Self::detach(&mut nodes, child);
        if let Some(node) = nodes.get_mut(parent) {
            let at = node
                .children
                .iter()
                .position(|c| c == sibling)
                .unwrap_or(node.children.len());
            node.children.insert(at, child);
        }
        if let Some(node) = nodes.get_mut(child) {
            node.parent = Some(parent);
        }
    }

    fn add_attrs_if_missing(&self, target: &NodeId, add: Vec<Attribute>) {
        let mut nodes = self.nodes.borrow_mut();
        let Some(Node {
            kind: Kind::Element { attrs, .. },
            ..
        }) = nodes.get_mut(*target)
        else {
            return;
        };
        for attribute in &add {
            let key = attribute_key(attribute);
            if !attrs.iter().any(|(k, _)| *k == key) {
                attrs.push((key, attribute.value.to_string()));
            }
        }
    }

    fn remove_from_parent(&self, target: &NodeId) {
        Self::detach(&mut self.nodes.borrow_mut(), *target);
    }

    fn reparent_children(&self, node: &NodeId, new_parent: &NodeId) {
        let mut nodes = self.nodes.borrow_mut();
        let Some(from) = nodes.get_mut(*node) else {
            return;
        };
        let children = std::mem::take(&mut from.children);
        for &child in &children {
            if let Some(moved) = nodes.get_mut(child) {
                moved.parent = Some(*new_parent);
            }
        }
        if let Some(to) = nodes.get_mut(*new_parent) {
            to.children.extend(children);
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &NodeId) -> bool {
        self.nodes.borrow().get(*handle).is_some_and(|node| {
            matches!(
                node.kind,
                Kind::Element {
                    integration_point: true,
                    ..
                }
            )
        })
    }
}
