use super::{Dom, Kind, Namespace, NodeId};

const HTML_BLOCK: &[&str] = &[
    "html",
    "head",
    "body",
    "frameset",
    "script",
    "noscript",
    "style",
    "meta",
    "link",
    "title",
    "frame",
    "noframes",
    "section",
    "nav",
    "aside",
    "hgroup",
    "header",
    "footer",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "dialog",
    "search",
    "ul",
    "ol",
    "pre",
    "div",
    "blockquote",
    "hr",
    "address",
    "figure",
    "figcaption",
    "form",
    "fieldset",
    "dl",
    "dt",
    "dd",
    "li",
    "table",
    "caption",
    "thead",
    "tfoot",
    "tbody",
    "colgroup",
    "col",
    "tr",
    "th",
    "td",
    "details",
    "menu",
    "plaintext",
    "template",
    "article",
    "main",
    "center",
    "dir",
    "applet",
    "marquee",
    "listing",
    "#root",
];
const HTML_TEXT_BOUNDARY: &[&str] = &[
    "button", "input", "select", "textarea", "option", "output", "progress", "meter", "img", "picture", "audio",
    "video", "canvas", "object", "embed", "iframe",
];
const HTML_PRESERVE_WHITESPACE: &[&str] = &["pre", "listing", "plaintext", "title", "textarea", "script"];

fn tag(dom: &Dom, id: NodeId) -> Option<(Namespace, &str)> {
    match &dom.node(id).kind {
        Kind::Document => Some((Namespace::Html, "#root")),
        Kind::Element { name, namespace, .. } => Some((*namespace, name.as_str())),
        Kind::Text { .. } | Kind::Other => None,
    }
}

pub fn is_block(dom: &Dom, id: NodeId) -> bool {
    match tag(dom, id) {
        Some((Namespace::Html, name)) => HTML_BLOCK.contains(&name),
        Some((Namespace::MathMl, name)) => name == "math",
        Some((Namespace::Svg, name)) => matches!(name, "svg" | "femerge" | "femergenode"),
        _ => false,
    }
}

fn is_text_boundary(dom: &Dom, id: NodeId) -> bool {
    matches!(tag(dom, id), Some((Namespace::Html, name)) if HTML_TEXT_BOUNDARY.contains(&name))
}

fn preserves_whitespace(dom: &Dom, parent: Option<NodeId>) -> bool {
    let mut at = parent;
    for _ in 0..6 {
        let Some(id) = at else {
            return false;
        };
        if !dom.is_element(id) {
            return false;
        }
        if matches!(tag(dom, id), Some((Namespace::Html, name)) if HTML_PRESERVE_WHITESPACE.contains(&name)) {
            return true;
        }
        at = dom.parent(id);
    }
    false
}

fn is_jsoup_whitespace(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0A | 0x0C | 0x0D)
}

fn is_actually_whitespace(unit: u16) -> bool {
    is_jsoup_whitespace(unit) || unit == 0xA0
}

fn is_blank(units: &[u16]) -> bool {
    units.iter().all(|&u| is_jsoup_whitespace(u))
}

pub fn has_text(dom: &Dom, id: NodeId) -> bool {
    dom.elements(id).into_iter().any(|e| {
        dom.children(e).iter().any(|&c| {
            let node = dom.node(c);
            node.is_text() && node.text().is_some_and(|t| !is_blank(&dom.units(t)))
        })
    })
}

fn append_normalised(accum: &mut Vec<u16>, text: &[u16], strip_leading: bool) {
    let mut last_was_white = false;
    let mut reached_non_white = false;
    for &unit in text {
        if is_actually_whitespace(unit) {
            if (strip_leading && !reached_non_white) || last_was_white {
                continue;
            }
            accum.push(u16::from(b' '));
            last_was_white = true;
        } else if unit != 0x200B && unit != 0xAD {
            accum.push(unit);
            last_was_white = false;
            reached_non_white = true;
        }
    }
}

fn last_is_space(accum: &[u16]) -> bool {
    accum.last() == Some(&u16::from(b' '))
}

fn is_inline_element(dom: &Dom, id: NodeId) -> bool {
    dom.node(id).is_element_node() && !is_block(dom, id)
}

fn needs_leading_separator(dom: &Dom, id: NodeId) -> bool {
    is_block(dom, id)
        || dom.normal_name(id) == Some("br")
        || (is_text_boundary(dom, id) && !dom.children(id).is_empty() && has_text(dom, id))
}

fn needs_trailing_separator(dom: &Dom, id: NodeId) -> bool {
    is_text_boundary(dom, id)
        || !is_inline_element(dom, id) && dom.is_element(id)
        || dom
            .children(id)
            .iter()
            .any(|&c| dom.node(c).is_element_node() && is_block(dom, c))
}

pub fn traverse(dom: &Dom, root: NodeId, mut head: impl FnMut(NodeId), mut tail: impl FnMut(NodeId)) {
    let mut stack: Vec<(NodeId, bool)> = vec![(root, false)];
    while let Some((id, visited)) = stack.pop() {
        if visited {
            tail(id);
            continue;
        }
        head(id);
        stack.push((id, true));
        stack.extend(dom.children(id).iter().rev().map(|&c| (c, false)));
    }
}

pub fn element_text(dom: &Dom, id: NodeId) -> Vec<u16> {
    let accum = std::cell::RefCell::new(Vec::new());
    traverse(
        dom,
        id,
        |node| {
            let mut accum = accum.borrow_mut();
            let n = dom.node(node);
            if n.is_text() {
                let text = dom.units(n.text().unwrap_or_default());
                if preserves_whitespace(dom, n.parent) {
                    accum.extend_from_slice(&text);
                } else {
                    let strip = last_is_space(&accum);
                    append_normalised(&mut accum, &text, strip);
                }
            } else if dom.is_element(node)
                && !accum.is_empty()
                && needs_leading_separator(dom, node)
                && !last_is_space(&accum)
            {
                accum.push(u16::from(b' '));
            }
        },
        |node| {
            if !dom.is_element(node) {
                return;
            }
            let mut accum = accum.borrow_mut();
            let next = dom.next_sibling(node);
            let next_counts = next.is_some_and(|n| dom.node(n).is_text() || is_inline_element(dom, n));
            if needs_trailing_separator(dom, node) && next_counts && !last_is_space(&accum) {
                accum.push(u16::from(b' '));
            }
        },
    );
    java_trim(&accum.into_inner()).to_vec()
}

pub fn java_trim(units: &[u16]) -> &[u16] {
    let start = units.iter().position(|&u| u > 0x20).unwrap_or(units.len());
    let end = units.iter().rposition(|&u| u > 0x20).map_or(start, |e| e + 1);
    units.get(start..end).unwrap_or_default()
}
