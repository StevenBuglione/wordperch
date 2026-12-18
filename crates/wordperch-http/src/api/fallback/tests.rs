//! Every route of Kotlin's tree has a handler here that takes the request: no request Kotlin routed reaches the
//! fallback's bare 500. Each route is tried with parameters and tails of several shapes, with and without a trailing
//! slash, as [`Api::respell`] then gives them to the routes.
#![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method};

use super::tree::{Answer, Resolved};

/// One handled route of `kotlin-routes.txt`: its method, its path's pieces and the headers it selects on.
struct Leaf {
    method: Method,
    pieces: Vec<Piece>,
    headers: Vec<(String, String)>,
}

#[derive(Clone)]
enum Piece {
    Constant(String),
    Parameter,
    Tailcard,
    Slash,
}

fn leaves() -> Vec<Leaf> {
    let mut stack: Vec<String> = Vec::new();
    let mut leaves = Vec::new();
    for line in include_str!("kotlin-routes.txt")
        .lines()
        .filter(|l| !l.trim().is_empty())
    {
        let text = line.trim_start();
        let depth = (line.len() - text.len()) / 2;
        stack.truncate(depth);
        let (text, handled) = text.strip_suffix(" *").map_or((text, false), |t| (t, true));
        stack.push(text.to_owned());
        if !handled || stack.iter().any(|s| s == "(static-content)") {
            continue;
        }
        let mut leaf = Leaf {
            method: Method::GET,
            pieces: Vec::new(),
            headers: Vec::new(),
        };
        for (at, selector) in stack.iter().enumerate() {
            if let Some(method) = selector.strip_prefix("(method:").and_then(|m| m.strip_suffix(')')) {
                leaf.method = Method::from_bytes(method.as_bytes()).unwrap();
            } else if let Some(header) = selector.strip_prefix("(header:").and_then(|h| h.strip_suffix(')')) {
                let (name, value) = header.split_once(" = ").unwrap();
                leaf.headers.push((name.to_owned(), value.to_owned()));
            } else if selector.starts_with("(RateLimit ") {
            } else if selector == "<slash>" {
                if at > 0 {
                    leaf.pieces.push(Piece::Slash);
                }
            } else if selector == "{...}" {
                leaf.pieces.push(Piece::Tailcard);
            } else if selector.starts_with('{') {
                leaf.pieces.push(Piece::Parameter);
            } else {
                leaf.pieces.push(Piece::Constant(selector.clone()));
            }
        }
        leaves.push(leaf);
    }
    leaves
}

/// The parameter values tried: plain, an id, escaped, an escaped slash, bytes that aren't UTF-8, a number, a space.
const VALUES: &[&str] = &[
    "x",
    "5eed0000-0000-0000-0000-000000000001",
    "a%20b",
    "a%2Fb",
    "%FF",
    "12",
    "-1",
    "%E2%82%AC",
    "a.b",
    "~",
];
const TAILS: &[&str] = &["", "x", "x/y", "%FF", "a%2Fb"];

fn paths(pieces: &[Piece]) -> Vec<String> {
    let mut paths = vec![String::new()];
    for piece in pieces {
        let options: Vec<String> = match piece {
            Piece::Constant(c) => vec![format!("/{c}")],
            Piece::Parameter => VALUES.iter().map(|v| format!("/{v}")).collect(),
            Piece::Tailcard => TAILS
                .iter()
                .map(|t| if t.is_empty() { String::new() } else { format!("/{t}") })
                .collect(),
            Piece::Slash => vec!["/".to_owned()],
        };
        paths = paths
            .iter()
            .flat_map(|p| options.iter().map(move |o| format!("{p}{o}")))
            .collect();
    }
    let mut out = Vec::new();
    for path in paths {
        let path = if path.is_empty() { "/".to_owned() } else { path };
        out.push(path.clone());
        if !path.ends_with('/') {
            out.push(format!("{path}/"));
        }
    }
    out
}

/// Whether the front door answers `path` before the API (`lib.rs` `fixed`): health, the release and its notes.
fn fixed(path: &str) -> bool {
    matches!(path, "/health/live" | "/api/v2/release" | "/release-notes")
}

#[test]
fn every_route_kotlin_had_is_answered_here() {
    let dir = tempfile::tempdir().unwrap();
    let api = crate::api::served::tests::api(dir.path(), false, None);
    let mut unanswered = Vec::new();
    for leaf in leaves() {
        for path in paths(&leaf.pieces) {
            let mut request = Request::builder().method(leaf.method.clone()).uri(&path);
            for (name, value) in &leaf.headers {
                request = request.header(name.as_str(), HeaderValue::from_str(value).unwrap());
            }
            let request = api.respell(request.body(Body::empty()).unwrap());
            let (method, uri) = (request.method().clone(), request.uri().clone());
            let resolved = api.routes.resolve(&method, uri.path(), request.headers());
            if resolved != Resolved::Found(Answer::Kotlin) || fixed(uri.path()) {
                continue;
            }
            if !api.owns(&request) {
                unanswered.push(format!("{method} {path}"));
            }
        }
    }
    assert!(
        unanswered.is_empty(),
        "{} unanswered:\n{}",
        unanswered.len(),
        unanswered.join("\n")
    );
}
