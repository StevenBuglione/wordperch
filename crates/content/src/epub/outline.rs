use std::collections::{HashMap, HashSet};

use super::package::{OPF_NS, read_xml, rootfile, spine_path};
use super::{Book, Failure, chapter, stored};
use crate::contents::{Contents, Heading, MAX_ENTRIES, Shared};
use crate::html::{self, DOCUMENT, Dom, NodeId};
use crate::java::text::decode_utf8;
use crate::java::uri::url_decode_units;

const NCX: &str = "application/x-dtbncx+xml";
const MAX_LABEL: usize = 4096;

type Reads<'a> = (Option<&'a str>, fn(&str) -> Vec<Link>);

struct Files {
    nav: Option<String>,
    ncx: Option<String>,
    sections: Vec<(String, String)>,
}

#[derive(Debug, Default)]
struct Link {
    title: String,
    parent: Option<usize>,
    target: Option<String>,
}

pub(super) fn contents(book: &mut Book) -> Result<Contents, Failure> {
    let files = files(book)?;
    let readers: [Reads<'_>; 2] = [(files.nav.as_deref(), navigation), (files.ncx.as_deref(), control)];
    for (path, read) in readers {
        let Some(path) = path else { continue };
        let Ok(bytes) = book.text(path) else { continue };
        let links = read(&decode_utf8(&bytes));
        let headings = placed(book, path, &files.sections, links);
        let found = Contents::new(hrefs(&files.sections), headings, Shared::Deepest);
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Contents::default())
}

pub(super) fn headings(book: &mut Book) -> Result<Contents, Failure> {
    let files = files(book)?;
    let mut headings = Vec::new();
    for (section, (_, path)) in files.sections.iter().enumerate() {
        let Ok(bytes) = book.text(path) else { continue };
        let dom = chapter::readable(html::parse(&decode_utf8(&bytes)));
        titles(&dom, section, &mut headings);
        if headings.len() >= MAX_ENTRIES {
            break;
        }
    }
    Ok(Contents::new(hrefs(&files.sections), headings, Shared::Deepest))
}

fn hrefs(sections: &[(String, String)]) -> Vec<String> {
    sections.iter().map(|(href, _)| href.clone()).collect()
}

fn files(book: &mut Book) -> Result<Files, Failure> {
    let opf = rootfile(book)?;
    read_xml(book, &opf, |doc| {
        let mut items: HashMap<String, (String, String)> = HashMap::new();
        let (mut nav, mut ncx) = (None, None);
        let toc = doc
            .elements_by_tag_name_ns(OPF_NS, "spine")
            .next()
            .map(|spine| doc.attribute(spine, "toc"));
        for item in doc.elements_by_tag_name_ns(OPF_NS, "item") {
            let Ok(place) = spine_path(&opf, &doc.attribute(item, "href")) else {
                continue;
            };
            let id = doc.attribute(item, "id");
            if nav.is_none()
                && doc
                    .attribute(item, "properties")
                    .split_ascii_whitespace()
                    .any(|p| p == "nav")
            {
                nav = Some(place.1.clone());
            }
            if toc.as_ref().is_some_and(|toc| *toc == id && !id.is_empty())
                || ncx.is_none() && doc.attribute(item, "media-type") == NCX
            {
                ncx = Some(place.1.clone());
            }
            items.insert(id, place);
        }
        let sections = doc
            .elements_by_tag_name_ns(OPF_NS, "itemref")
            .filter_map(|r| items.get(&doc.attribute(r, "idref")).cloned())
            .collect();
        Files { nav, ncx, sections }
    })
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn below(dom: &Dom, root: NodeId, wanted: &[&str], stops: &[&str]) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut stack: Vec<NodeId> = dom.children(root).iter().rev().copied().collect();
    while let Some(node) = stack.pop() {
        let name = local(dom.normal_name(node).unwrap_or_default());
        if wanted.contains(&name) {
            found.push(node);
        } else if !stops.contains(&name) {
            stack.extend(dom.children(node).iter().rev());
        }
    }
    found
}

fn label(dom: &Dom, root: NodeId, stops: &[&str]) -> String {
    let mut out = String::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if out.len() >= MAX_LABEL {
            break;
        }
        if let Some(text) = dom.node(node).text() {
            let units = dom.units(text);
            out.push_str(&stored(units.get(..MAX_LABEL).unwrap_or(&units)));
            continue;
        }
        let name = local(dom.normal_name(node).unwrap_or_default());
        let skipped = matches!(name, "script" | "style" | "rt" | "rp" | "template")
            || dom.attr(node, "epub:type").contains("noteref")
            || node != root && stops.contains(&name);
        if skipped {
            continue;
        }
        if matches!(name, "br" | "p" | "div") {
            out.push(' ');
        }
        if name == "img" {
            out.push_str(dom.attr(node, "alt"));
        }
        stack.extend(dom.children(node).iter().rev());
    }
    out
}

fn navigation(text: &str) -> Vec<Link> {
    let dom = html::parse(text);
    let navs: Vec<NodeId> = dom
        .elements(DOCUMENT)
        .into_iter()
        .filter(|&e| dom.normal_name(e) == Some("nav"))
        .collect();
    let kind = |nav: NodeId| format!("{} {}", dom.attr(nav, "epub:type"), dom.attr(nav, "role"));
    let toc = navs
        .iter()
        .copied()
        .find(|&nav| kind(nav).split_ascii_whitespace().any(|k| k == "toc" || k == "doc-toc"))
        .or_else(|| navs.iter().copied().find(|&nav| kind(nav).trim().is_empty()));
    let Some(toc) = toc else {
        return Vec::new();
    };
    let lists = |root| below(&dom, root, &["ol", "ul"], &[]);
    let items = |root| -> Vec<NodeId> {
        lists(root)
            .into_iter()
            .flat_map(|list| below(&dom, list, &["li"], &["ol", "ul"]))
            .collect()
    };
    outline(items(toc), items, |item| {
        let links = below(&dom, item, &["a"], &["ol", "ul"]);
        let link = links.iter().copied().find(|&a| !dom.attr(a, "href").is_empty());
        let named = link.unwrap_or(item);
        let title = label(&dom, named, &["ol", "ul"]);
        Link {
            title: if title.trim().is_empty() {
                dom.attr(named, "title").to_owned()
            } else {
                title
            },
            parent: None,
            target: link.map(|a| dom.attr(a, "href").to_owned()),
        }
    })
}

fn control(text: &str) -> Vec<Link> {
    let dom = html::parse(&without_cdata(text));
    let points = |root| below(&dom, root, &["navpoint"], &["navlist", "pagelist"]);
    let Some(&map) = below(&dom, DOCUMENT, &["navmap"], &[]).first() else {
        return Vec::new();
    };
    outline(points(map), points, |point| {
        let one = |name: &str| below(&dom, point, &[name], &["navpoint"]).first().copied();
        Link {
            title: one("navlabel").map_or_else(String::new, |l| label(&dom, l, &["content", "navpoint"])),
            parent: None,
            target: one("content")
                .map(|c| dom.attr(c, "src").to_owned())
                .filter(|s| !s.is_empty()),
        }
    })
}

fn outline(roots: Vec<NodeId>, children: impl Fn(NodeId) -> Vec<NodeId>, read: impl Fn(NodeId) -> Link) -> Vec<Link> {
    let mut links = Vec::new();
    let mut stack: Vec<(NodeId, Option<usize>)> = roots.into_iter().rev().map(|r| (r, None)).collect();
    while let Some((node, parent)) = stack.pop() {
        if links.len() >= MAX_ENTRIES {
            break;
        }
        let at = links.len();
        links.push(Link { parent, ..read(node) });
        stack.extend(children(node).into_iter().rev().map(|c| (c, Some(at))));
    }
    links
}

fn without_cdata(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("<![CDATA[") {
        let (inside, following) = after.split_once("]]>").unwrap_or((after, ""));
        out.push_str(before);
        out.push_str(&inside.replace('&', "&amp;").replace('<', "&lt;"));
        rest = following;
    }
    out.push_str(rest);
    out
}

struct Target {
    section: usize,
    fragment: Option<Vec<u16>>,
}

fn target(from: &str, src: &str, by_path: &HashMap<&str, usize>) -> Option<Target> {
    let units: Vec<u16> = src.trim().encode_utf16().collect();
    let hash = u16::from(b'#');
    let path = if units.first() == Some(&hash) {
        from.to_owned()
    } else {
        String::from_utf16(&chapter::resolve(from, &units).ok()??).ok()?
    };
    let fragment = units
        .iter()
        .position(|&u| u == hash)
        .and_then(|at| units.get(at + 1..))
        .filter(|f| !f.is_empty())
        .map(<[u16]>::to_vec);
    Some(Target {
        section: *by_path.get(path.as_str())?,
        fragment,
    })
}

fn placed(book: &mut Book, from: &str, sections: &[(String, String)], links: Vec<Link>) -> Vec<Heading> {
    let mut by_path = HashMap::new();
    for (at, (_, path)) in sections.iter().enumerate() {
        by_path.entry(path.as_str()).or_insert(at);
    }
    let mut anchors: HashMap<usize, HashMap<Vec<u16>, usize>> = HashMap::new();
    let mut offset = |target: &Target| -> Option<usize> {
        let fragment = target.fragment.as_ref()?;
        let (_, path) = sections.get(target.section)?;
        let ids = anchors.entry(target.section).or_insert_with(|| fragments(book, path));
        ids.get(fragment)
            .or_else(|| ids.get(&url_decode_units(fragment).ok()?))
            .copied()
    };
    links
        .into_iter()
        .map(|link| {
            let target = link.target.as_deref().and_then(|src| target(from, src, &by_path));
            let place = target.map(|target| (target.section, offset(&target).unwrap_or(0)));
            Heading {
                title: link.title,
                parent: link.parent,
                place,
            }
        })
        .collect()
}

fn fragments(book: &mut Book, path: &str) -> HashMap<Vec<u16>, usize> {
    let Ok(bytes) = book.text(path) else {
        return HashMap::new();
    };
    let dom = chapter::readable(html::parse(&decode_utf8(&bytes)));
    let mut nodes: HashMap<Vec<u16>, NodeId> = HashMap::new();
    for element in dom.elements(DOCUMENT) {
        let name = if dom.normal_name(element) == Some("a") {
            "name"
        } else {
            "id"
        };
        for id in [dom.attr(element, "id"), dom.attr(element, name)] {
            if !id.is_empty() {
                nodes.entry(dom.units(id)).or_insert(element);
            }
        }
    }
    let places = chapter::places(&dom, &nodes.values().copied().collect::<HashSet<_>>());
    nodes
        .into_iter()
        .filter_map(|(id, node)| Some((id, *places.get(&node)?)))
        .collect()
}

fn titles(dom: &Dom, section: usize, headings: &mut Vec<Heading>) {
    let Some(body) = dom.body() else { return };
    let mut found: Vec<(NodeId, Option<usize>)> = Vec::new();
    let base = headings.len();
    let mut stack: Vec<(NodeId, Option<usize>)> = vec![(body, None)];
    while let Some((node, mut parent)) = stack.pop() {
        let elements: Vec<NodeId> = dom
            .children(node)
            .iter()
            .copied()
            .filter(|&c| dom.node(c).is_element_node())
            .collect();
        let named = dom.normal_name(node) == Some("section") || node == body && section > 0;
        if let Some(&first) = elements.first().filter(|_| named)
            && matches!(dom.normal_name(first), Some("h1" | "h2" | "h3" | "h4" | "h5" | "h6"))
        {
            found.push((first, parent));
            parent = Some(base + found.len() - 1);
        }
        stack.extend(
            elements
                .into_iter()
                .filter(|&c| dom.normal_name(c) == Some("section"))
                .rev()
                .map(|c| (c, parent)),
        );
    }
    let places = chapter::places(dom, &found.iter().map(|&(node, _)| node).collect());
    headings.extend(found.into_iter().map(|(node, parent)| Heading {
        title: label(dom, node, &[]),
        parent,
        place: Some((section, places.get(&node).copied().unwrap_or(0))),
    }));
}
