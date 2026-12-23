use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method};

use super::tree::{Answer, Resolved};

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
    for line in include_str!("routes.txt").lines().filter(|l| !l.trim().is_empty()) {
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
                leaf.pieces.extend((at > 0).then_some(Piece::Slash));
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

fn fixed(path: &str) -> bool {
    matches!(path, "/health/live" | "/api/v2/release" | "/release-notes")
}

#[test]
fn every_route_in_the_tree_is_answered_here() {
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
            if resolved != Resolved::Found(Answer::Handled) || fixed(uri.path()) {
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

#[test]
fn every_route_declares_what_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let api = crate::api::served::tests::api(dir.path(), false, None);
    let mut asked = 0;
    let mut silent = Vec::new();
    for leaf in leaves() {
        let open_ended = leaf.pieces.iter().any(|piece| matches!(piece, Piece::Tailcard));
        let path: String = leaf
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Constant(name) => Some(format!("/{name}")),
                Piece::Parameter | Piece::Tailcard => Some("/x".to_owned()),
                Piece::Slash => None,
            })
            .collect();
        let Some(route) = api
            .route(&leaf.method, &path)
            .filter(|route| !route.answers_for_itself())
        else {
            continue;
        };
        asked += 1;
        if !crate::api::access::known(&leaf.method, &path) {
            silent.push(format!("{} {path} {route:?}", leaf.method));
        }
        for longer in [format!("{path}/y"), format!("{path}/")] {
            let answered = open_ended && api.route(&leaf.method, &longer).is_some();
            if answered && !crate::api::access::known(&leaf.method, &longer) {
                silent.push(format!("{} {longer} {route:?}", leaf.method));
            }
        }
    }
    assert!(asked > 400, "only {asked} routes were asked for");
    assert!(silent.is_empty(), "{silent:#?}");
}
