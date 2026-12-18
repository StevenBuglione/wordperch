//! Ktor 3's route resolution over Kotlin's routing tree (`kotlin-routes.txt`, written and checked by Kotlin's
//! `RouteTreeVectorsTest` and frozen at M10): which route a request reaches, and for a miss the status Ktor answers it
//! with.
//!
//! This follows `RoutingResolveContext`: each node's selector is evaluated at the segment it stands on; a route is
//! found when a node with a handler ends on the last segment. A failing selector at the last segment is remembered
//! when it is better than the one before (a higher quality, or deeper), but only below nodes whose quality is exactly
//! 1 or -1, so a failure below a parameter, a tailcard or the static files never counts. The best remembered failure
//! gives the status: a path's 404, a method's 405, a header's 400.

use axum::http::{HeaderMap, Method, StatusCode};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

const KOTLIN_ROUTES: &str = include_str!("kotlin-routes.txt");

/// What a found route does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// A route Kotlin had: a handler here answers it, else the fallback answers Ktor's bare 500.
    Kotlin,
    /// `GET {base}` (and `{base}/`), `GET {base}/reader`: the redirect to `{base}/reader/`.
    Redirect,
    /// `GET /health/ready`.
    Ready,
    /// `GET {base}/reader/{...}`: the web reader's files.
    Static,
}

/// Where Ktor's routing leaves a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Resolved {
    Found(Answer),
    /// No route: Ktor answers this status with an empty body.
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
    /// A plugin's wrapper, such as `RateLimit`: quality -1, no segment.
    Transparent,
    /// `staticFiles`' marker: quality 0.1, no segment.
    StaticContent,
}

#[derive(Debug)]
struct Node {
    selector: Selector,
    answer: Option<Answer>,
    children: Vec<usize>,
}

/// Kotlin's routing tree under one base path.
#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

/// A selector's quality in thousandths, as Ktor's `Double`s are exact at this scale: 1 is 1000.
type Quality = i32;

const MIN: Quality = Quality::MIN;
const ONE: Quality = 1000;
const TRANSPARENT_QUALITY: Quality = -1000;

/// A selector's evaluation: quality, then segments consumed or the failure's status.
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

/// One request as routing sees it.
struct Request<'a> {
    method: &'a Method,
    headers: &'a HeaderMap,
    segments: Vec<String>,
    trailing_slash: bool,
}

/// The resolution's state: the routes found, the best failure and the depth it was found at.
struct Search {
    found: Vec<Answer>,
    failed: Option<(Quality, StatusCode)>,
    depth: usize,
}

impl Tree {
    /// Kotlin's tree with its routes under `base` (`""` or `/wp`).
    pub(crate) fn new(base: &str) -> Self {
        let mut nodes = vec![Node {
            selector: Selector::Root,
            answer: None,
            children: Vec::new(),
        }];
        let mut stack: Vec<(usize, String)> = vec![(0, String::new())];
        for line in KOTLIN_ROUTES.lines().filter(|l| !l.trim().is_empty()) {
            let text = line.trim_start();
            let depth = (line.len() - text.len()) / 2 + 1;
            let (text, handled) = text.strip_suffix(" *").map_or((text, false), |t| (t, true));
            stack.truncate(depth);
            let signature = format!("{}/{text}", stack[depth - 1].1);
            let id = nodes.len();
            nodes.push(Node {
                selector: selector(text),
                answer: handled.then(|| answer(&signature)),
                children: Vec::new(),
            });
            nodes[stack[depth - 1].0].children.push(id);
            stack.push((id, signature));
        }
        let mut tree = Self { nodes };
        tree.rebase(base);
        tree
    }

    /// Kotlin's `route(base.ifEmpty { "/" })`: the tree is written for `/`; under a base path that node is the base's
    /// segments, and `get("/")` comes first under them.
    fn rebase(&mut self, base: &str) {
        let segments: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
        let Some((last, rest)) = segments.split_last() else {
            return;
        };
        let root_children = self.nodes[0].children.clone();
        let Some(&slash) = root_children
            .iter()
            .find(|&&c| self.nodes[c].selector == Selector::TrailingSlash)
        else {
            return;
        };
        self.nodes[slash].selector = Selector::Constant(decoded(last));
        let redirect = self.push(Selector::Method(Method::GET), Some(Answer::Redirect), vec![]);
        let first = self.push(Selector::TrailingSlash, None, vec![redirect]);
        self.nodes[slash].children.insert(0, first);
        let mut top = slash;
        for segment in rest.iter().rev() {
            top = self.push(Selector::Constant(decoded(segment)), None, vec![top]);
        }
        let position = root_children.iter().position(|&c| c == slash).unwrap_or(0);
        self.nodes[0].children[position] = top;
    }

    fn push(&mut self, selector: Selector, answer: Option<Answer>, children: Vec<usize>) -> usize {
        self.nodes.push(Node {
            selector,
            answer,
            children,
        });
        self.nodes.len() - 1
    }

    /// Where Ktor's routing takes `method path` with these headers. `path` must decode (see
    /// `support::malformed_escape`): Ktor refuses one that doesn't before routing.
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
        };
        self.handle(0, 0, &request, &mut Vec::new(), MIN, &mut search);
        // A request two routes take is a Kotlin route whenever one is: a handler here answers it, as Kotlin's did.
        match search.found.first() {
            Some(_) if search.found.contains(&Answer::Kotlin) => Resolved::Found(Answer::Kotlin),
            Some(&answer) => Resolved::Found(answer),
            None => Resolved::Missed(search.failed.map_or(StatusCode::NOT_FOUND, |(_, status)| status)),
        }
    }

    /// `handleRoute`: the quality this node matched with, or [`MIN`].
    fn handle(
        &self,
        id: usize,
        index: usize,
        request: &Request,
        trait_: &mut Vec<Quality>,
        matched: Quality,
        search: &mut Search,
    ) -> Quality {
        let node = &self.nodes[id];
        let size = request.segments.len();
        let (quality, increment) = match evaluate(&node.selector, request, index) {
            Evaluation::Failure(quality, status) => {
                if index == size {
                    search.fail(quality, status, trait_);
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
        trait_.push(quality);
        let mut best = MIN;
        if let Some(answer) = node.answer
            && next == size
        {
            best = quality;
            search.found.push(answer);
            search.failed = None;
        }
        for &child in &node.children {
            let child_quality = self.handle(child, next, request, trait_, best, search);
            if child_quality > 0 {
                best = best.max(child_quality);
            }
        }
        trait_.pop();
        if best > 0 { quality } else { MIN }
    }
}

impl Search {
    /// `updateFailedEvaluation`.
    fn fail(&mut self, quality: Quality, status: StatusCode, trait_: &[Quality]) {
        let Some((current, _)) = self.failed else {
            return;
        };
        if (current < quality || self.depth < trait_.len())
            && trait_.iter().all(|&q| q == TRANSPARENT_QUALITY || q == ONE)
        {
            self.failed = Some((quality, status));
            self.depth = trait_.len();
        }
    }
}

/// `SegmentedPath.parse`: the decoded non-empty segments, then an empty one when the path ends with `/`.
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

/// `decodeURLPart`: each run of escapes decoded as `String(bytes, UTF_8)` decodes it, a bad sequence becoming U+FFFD
/// as the JDK replaces it; everything else kept. (A `%` without two hex digits after it, which Ktor refuses, is kept.)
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
            out.push_str(&wordperch_domain::java::utf8::lossy(&run));
        }
    }
    out
}

/// What a decoded segment escapes again: anything a path segment can't hold as itself.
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

/// The path as Ktor's routing reads it, written plainly: its [`segments`] escaped again only where a segment must
/// be, joined with `/` (`/api/v2//me` and `/api/v2/m%65` are `/api/v2/me`; `/reader/` keeps its `/`).
pub(super) fn plain(path: &str) -> String {
    let segments = segments(path);
    let escaped: Vec<String> = segments
        .iter()
        .map(|s| utf8_percent_encode(s, SEGMENT).to_string())
        .collect();
    format!("/{}", escaped.join("/"))
}

fn evaluate(selector: &Selector, request: &Request, index: usize) -> Evaluation {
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

/// `TrailingSlashRouteSelector`, without `IgnoreTrailingSlash`.
fn trailing_slash(request: &Request, index: usize) -> Evaluation {
    let segments = &request.segments;
    let Some(last) = segments.len().checked_sub(1) else {
        return CONSTANT;
    };
    if index < last {
        TRANSPARENT
    } else if index > last || (segments[last].is_empty() && !request.trailing_slash) {
        FAILED_PATH
    } else if !segments[last].is_empty() {
        TRANSPARENT
    } else {
        CONSTANT_PATH
    }
}

/// `HttpHeaderRouteSelector`: the first `name` header, split as `parseAndSortHeader` does, holds `value` in any case;
/// the quality is that item's `q`.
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

#[allow(clippy::cast_possible_truncation, reason = "clamped to a thousand either way")]
fn thousandths(q: f64) -> Quality {
    (q.clamp(-1.0, 1.0) * 1000.0).round() as Quality
}

#[allow(clippy::expect_used, reason = "the tree Kotlin writes, which its tests read")]
fn selector(text: &str) -> Selector {
    if let Some(method) = text.strip_prefix("(method:").and_then(|t| t.strip_suffix(')')) {
        return Selector::Method(Method::from_bytes(method.as_bytes()).expect("Ktor writes a method"));
    }
    if let Some(header) = text.strip_prefix("(header:").and_then(|t| t.strip_suffix(')')) {
        let (name, value) = header.split_once(" = ").expect("Ktor writes `name = value`");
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

/// The answer of a handler at `signature`, its selectors from the root joined with `/`.
fn answer(signature: &str) -> Answer {
    match signature {
        "/<slash>/(method:GET)" | "/<slash>/reader/(method:GET)" => Answer::Redirect,
        "/health/ready/(method:GET)" => Answer::Ready,
        _ if signature.starts_with("/<slash>/(static-content)/") => Answer::Static,
        _ => Answer::Kotlin,
    }
}

#[cfg(test)]
mod tests;
