use axum::http::{HeaderMap, Method, StatusCode};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use wordperch_core::numeric::Saturate as _;

const ROUTES: &str = include_str!("routes.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    Handled,
    Redirect,
    Ready,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Resolved {
    Found(Answer),
    Missed(StatusCode),
}

#[derive(Debug, Clone, PartialEq)]
enum Selector {
    Root,
    Constant(String),
    Parameter,
    Tailcard,
    TrailingSlash,
    Method(Method),
    Header(String, String),
    Transparent,
    StaticContent,
}

#[derive(Debug)]
struct Node {
    selector: Selector,
    answer: Option<Answer>,
    children: Vec<usize>,
}

#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

type Quality = i32;

const MIN: Quality = Quality::MIN;
const ONE: Quality = 1000;
const TRANSPARENT_QUALITY: Quality = -1000;

enum Evaluation {
    Success(Quality, usize),
    Failure(Quality, StatusCode),
}

const CONSTANT: Evaluation = Evaluation::Success(ONE, 0);
const CONSTANT_PATH: Evaluation = Evaluation::Success(ONE, 1);
const TRANSPARENT: Evaluation = Evaluation::Success(TRANSPARENT_QUALITY, 0);
const FAILED_PATH: Evaluation = Evaluation::Failure(0, StatusCode::NOT_FOUND);
const FAILED_METHOD: Evaluation = Evaluation::Failure(20, StatusCode::METHOD_NOT_ALLOWED);
const FAILED_PARAMETER: Evaluation = Evaluation::Failure(10, StatusCode::BAD_REQUEST);

struct Request<'a> {
    method: &'a Method,
    headers: &'a HeaderMap,
    segments: Vec<String>,
    trailing_slash: bool,
}

struct Search {
    found: Vec<Answer>,
    failed: Option<(Quality, StatusCode)>,
    depth: usize,
    trail: Vec<Quality>,
}

impl Tree {
    pub(crate) fn new(base: &str) -> Self {
        let mut nodes = vec![Node {
            selector: Selector::Root,
            answer: None,
            children: Vec::new(),
        }];
        let mut stack: Vec<(usize, String)> = vec![(0, String::new())];
        for line in ROUTES.lines().filter(|l| !l.trim().is_empty()) {
            let text = line.trim_start();
            let depth = (line.len() - text.len()) / 2 + 1;
            let (text, handled) = text.strip_suffix(" *").map_or((text, false), |t| (t, true));
            stack.truncate(depth);
            let Some(&(parent, ref above)) = stack.get(depth - 1) else {
                continue;
            };
            let signature = format!("{above}/{text}");
            let id = nodes.len();
            nodes.push(Node {
                selector: selector(text),
                answer: handled.then(|| answer(&signature)),
                children: Vec::new(),
            });
            if let Some(node) = nodes.get_mut(parent) {
                node.children.push(id);
            }
            stack.push((id, signature));
        }
        let mut tree = Self { nodes };
        tree.rebase(base);
        tree
    }

    fn rebase(&mut self, base: &str) {
        let segments: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
        let Some((last, rest)) = segments.split_last() else {
            return;
        };
        let Some(root) = self.nodes.first() else {
            return;
        };
        let root_children = root.children.clone();
        let Some(&slash) = root_children.iter().find(|&&c| {
            self.nodes
                .get(c)
                .is_some_and(|node| node.selector == Selector::TrailingSlash)
        }) else {
            return;
        };
        let Some(node) = self.nodes.get_mut(slash) else {
            return;
        };
        node.selector = Selector::Constant(decoded(last));
        let redirect = self.push(Selector::Method(Method::GET), Some(Answer::Redirect), vec![]);
        let first = self.push(Selector::TrailingSlash, None, vec![redirect]);
        if let Some(node) = self.nodes.get_mut(slash) {
            node.children.insert(0, first);
        }
        let mut top = slash;
        for segment in rest.iter().rev() {
            top = self.push(Selector::Constant(decoded(segment)), None, vec![top]);
        }
        let position = root_children.iter().position(|&c| c == slash).unwrap_or(0);
        if let Some(child) = self.nodes.first_mut().and_then(|root| root.children.get_mut(position)) {
            *child = top;
        }
    }

    fn push(&mut self, selector: Selector, answer: Option<Answer>, children: Vec<usize>) -> usize {
        self.nodes.push(Node {
            selector,
            answer,
            children,
        });
        self.nodes.len() - 1
    }

    pub(super) fn resolve(&self, method: &Method, path: &str, headers: &HeaderMap) -> Resolved {
        let request = Request {
            method,
            headers,
            segments: segments(path),
            trailing_slash: path.ends_with('/') && path.len() > 1,
        };
        let mut search = Search {
            found: Vec::new(),
            failed: Some((0, StatusCode::NOT_FOUND)),
            depth: 0,
            trail: Vec::new(),
        };
        self.handle(0, 0, &request, MIN, &mut search);
        match search.found.first() {
            Some(_) if search.found.contains(&Answer::Handled) => Resolved::Found(Answer::Handled),
            Some(&answer) => Resolved::Found(answer),
            None => Resolved::Missed(search.failed.map_or(StatusCode::NOT_FOUND, |(_, status)| status)),
        }
    }

    fn handle(&self, id: usize, index: usize, request: &Request<'_>, matched: Quality, search: &mut Search) -> Quality {
        let Some(node) = self.nodes.get(id) else {
            return MIN;
        };
        let size = request.segments.len();
        let (quality, increment) = match evaluate(&node.selector, request, index) {
            Evaluation::Failure(quality, status) => {
                if index == size {
                    search.fail(quality, status);
                }
                return MIN;
            }
            Evaluation::Success(quality, increment) => (quality, increment),
        };
        if quality != TRANSPARENT_QUALITY && quality < matched {
            return MIN;
        }
        let next = index + increment;
        if node.children.is_empty() && next != size {
            return MIN;
        }
        search.trail.push(quality);
        let mut best = MIN;
        if let Some(answer) = node.answer
            && next == size
        {
            best = quality;
            search.found.push(answer);
            search.failed = None;
        }
        for &child in &node.children {
            let child_quality = self.handle(child, next, request, best, search);
            if child_quality > 0 {
                best = best.max(child_quality);
            }
        }
        search.trail.pop();
        if best > 0 { quality } else { MIN }
    }
}

impl Search {
    fn fail(&mut self, quality: Quality, status: StatusCode) {
        let Some((current, _)) = self.failed else {
            return;
        };
        if (current < quality || self.depth < self.trail.len())
            && self.trail.iter().all(|&q| q == TRANSPARENT_QUALITY || q == ONE)
        {
            self.failed = Some((quality, status));
            self.depth = self.trail.len();
        }
    }
}

pub(super) fn segments(path: &str) -> Vec<String> {
    if path.is_empty() || path == "/" {
        return Vec::new();
    }
    let mut segments: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(decoded).collect();
    if path.ends_with('/') {
        segments.push(String::new());
    }
    segments
}

pub(crate) fn decoded(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let hex = |at: usize| bytes.get(at).and_then(|&b| char::from(b).to_digit(16));
    let (mut out, mut at) = (String::with_capacity(segment.len()), 0);
    while let Some(rest) = segment.get(at..).filter(|r| !r.is_empty()) {
        let mut run = Vec::new();
        while let (Some(b'%'), Some(high), Some(low)) = (bytes.get(at), hex(at + 1), hex(at + 2)) {
            run.push(u8::try_from(high << 4 | low).unwrap_or_default());
            at += 3;
        }
        if run.is_empty() {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            at += c.len_utf8();
        } else {
            out.push_str(&wordperch_core::java::utf8::lossy(&run));
        }
    }
    out
}

const SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

pub(super) fn plain(path: &str) -> String {
    let segments = segments(path);
    let escaped: Vec<String> = segments
        .iter()
        .map(|s| utf8_percent_encode(s, SEGMENT).to_string())
        .collect();
    format!("/{}", escaped.join("/"))
}

fn evaluate(selector: &Selector, request: &Request<'_>, index: usize) -> Evaluation {
    let segments = &request.segments;
    match selector {
        Selector::Root => CONSTANT,
        Selector::Transparent => TRANSPARENT,
        Selector::StaticContent => Evaluation::Success(100, 0),
        Selector::Constant(value) if segments.get(index) == Some(value) => CONSTANT_PATH,
        Selector::Parameter if segments.get(index).is_some_and(|s| !s.is_empty()) => Evaluation::Success(800, 1),
        Selector::Constant(_) | Selector::Parameter => FAILED_PATH,
        Selector::Tailcard => Evaluation::Success(100, segments.len().saturating_sub(index)),
        Selector::TrailingSlash => trailing_slash(request, index),
        Selector::Method(method) if method == request.method => CONSTANT,
        Selector::Method(_) => FAILED_METHOD,
        Selector::Header(name, value) => {
            header(request.headers, name, value).map_or(FAILED_PARAMETER, |q| Evaluation::Success(q, 0))
        }
    }
}

fn trailing_slash(request: &Request<'_>, index: usize) -> Evaluation {
    let segments = &request.segments;
    let (Some(last), Some(final_segment)) = (segments.len().checked_sub(1), segments.last()) else {
        return CONSTANT;
    };
    if index < last {
        TRANSPARENT
    } else if index > last || (final_segment.is_empty() && !request.trailing_slash) {
        FAILED_PATH
    } else if !final_segment.is_empty() {
        TRANSPARENT
    } else {
        CONSTANT_PATH
    }
}

pub(super) fn header(headers: &HeaderMap, name: &str, value: &str) -> Option<Quality> {
    let first = headers.get(name)?;
    let text: String = first.as_bytes().iter().map(|&b| char::from(b)).collect();
    text.split(',').find_map(|item| {
        let mut parts = item.split(';');
        if !parts.next()?.trim().eq_ignore_ascii_case(value) {
            return None;
        }
        let quality = parts
            .filter_map(|p| p.trim().strip_prefix("q="))
            .find_map(|q| q.trim().parse::<f64>().ok())
            .map_or(ONE, thousandths);
        Some(quality)
    })
}

fn thousandths(q: f64) -> Quality {
    (q.clamp(-1.0, 1.0) * 1000.0).round().saturate()
}

fn selector(text: &str) -> Selector {
    if let Some(method) = text
        .strip_prefix("(method:")
        .and_then(|t| t.strip_suffix(')'))
        .and_then(|method| Method::from_bytes(method.as_bytes()).ok())
    {
        return Selector::Method(method);
    }
    if let Some((name, value)) = text
        .strip_prefix("(header:")
        .and_then(|t| t.strip_suffix(')'))
        .and_then(|header| header.split_once(" = "))
    {
        return Selector::Header(name.to_owned(), value.to_owned());
    }
    match text {
        "<slash>" => Selector::TrailingSlash,
        "(static-content)" => Selector::StaticContent,
        "{...}" => Selector::Tailcard,
        _ if text.starts_with("(RateLimit ") => Selector::Transparent,
        _ if text.starts_with('{') && text.ends_with('}') && !text.contains('?') => Selector::Parameter,
        _ => {
            assert!(!text.contains(['(', '{', '<']), "a selector Rust doesn't know: {text}");
            Selector::Constant(text.to_owned())
        }
    }
}

fn answer(signature: &str) -> Answer {
    match signature {
        "/<slash>/(method:GET)" | "/<slash>/reader/(method:GET)" => Answer::Redirect,
        "/health/ready/(method:GET)" => Answer::Ready,
        _ if signature.starts_with("/<slash>/(static-content)/") => Answer::Static,
        _ => Answer::Handled,
    }
}

#[cfg(test)]
mod tests;
