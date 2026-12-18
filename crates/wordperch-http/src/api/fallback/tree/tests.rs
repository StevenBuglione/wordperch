//! Each case is where the server's routing leaves a request (the empty base path unless named).

use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};

use super::{Answer, Resolved, Tree};

fn resolve(tree: &Tree, request: &str, headers: &[(&'static str, &'static str)]) -> Resolved {
    let (method, path) = request.split_once(' ').unwrap();
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        map.append(*name, HeaderValue::from_static(value));
    }
    tree.resolve(&Method::from_bytes(method.as_bytes()).unwrap(), path, &map)
}

fn check(tree: &Tree, cases: &[(&str, Resolved)]) {
    for (request, expected) in cases {
        assert_eq!(resolve(tree, request, &[]), *expected, "{request}");
    }
}

const HANDLED: Resolved = Resolved::Found(Answer::Handled);
const REDIRECT: Resolved = Resolved::Found(Answer::Redirect);
const STATIC: Resolved = Resolved::Found(Answer::Static);
const NOT_FOUND: Resolved = Resolved::Missed(StatusCode::NOT_FOUND);
const NOT_ALLOWED: Resolved = Resolved::Missed(StatusCode::METHOD_NOT_ALLOWED);
const BAD: Resolved = Resolved::Missed(StatusCode::BAD_REQUEST);

#[test]
fn misses_get_404_or_405_by_the_best_failure() {
    check(
        &Tree::new(""),
        &[
            ("GET /no-such", NOT_FOUND),
            ("GET /x/%C3", NOT_FOUND),
            ("GET /%2e%2e/x", NOT_FOUND),
            ("DELETE /api/v2/release", NOT_ALLOWED),
            ("HEAD /health/live", NOT_ALLOWED),
            ("OPTIONS /api/v2/me", NOT_ALLOWED),
            ("PATCH /api/v2/me", NOT_ALLOWED),
            // Under the rate limits' wrappers a path's failure is deeper than the root's method failure.
            ("POST /", NOT_FOUND),
            ("HEAD /", NOT_FOUND),
            ("OPTIONS /", NOT_FOUND),
            ("POST /reader", NOT_ALLOWED),
            ("POST /opds", NOT_ALLOWED),
            ("POST /opds/", NOT_ALLOWED),
            ("PATCH /mcp", NOT_ALLOWED),
            ("POST /release-notes", NOT_ALLOWED),
            ("PATCH /api/v2/pairings", NOT_ALLOWED),
            ("GET /api/v2/pairings", NOT_ALLOWED),
            ("PATCH /api/v2/admin/plugins", NOT_ALLOWED),
            // A parameter or tailcard above a failure keeps it from counting.
            ("POST /api/v2/books/x", NOT_FOUND),
            ("HEAD /api/v2/books/x", NOT_FOUND),
            ("PUT /api/v2/editions/e/enrichments", NOT_FOUND),
            ("GET /api/v2/editions/e/enrichments/x", NOT_FOUND),
            ("GET /api/v2/editions/e/enrichments/x/y", NOT_FOUND),
            ("PATCH /api/v2/plugins/x/api/a", NOT_FOUND),
            ("GET /api/v2/admin/plugins/x", NOT_FOUND),
            ("GET /api/v2/intelligence/zzz", NOT_FOUND),
            ("OPTIONS /reader/", NOT_FOUND),
            ("OPTIONS /reader/index.html", NOT_FOUND),
            ("PUT /reader/missing", NOT_FOUND),
            ("POST /reader/index.html", NOT_FOUND),
        ],
    );
}

#[test]
fn trailing_slashes_and_empty_segments_follow_the_routing_rules() {
    check(
        &Tree::new(""),
        &[
            ("GET /health/live/", NOT_FOUND),
            ("GET /api", NOT_FOUND),
            ("GET /api/v2", NOT_FOUND),
            ("GET /api/v2/", NOT_FOUND),
            ("GET /api/v2/books/", NOT_FOUND),
            ("GET /api/v2/devices/", NOT_FOUND),
            ("DELETE /api/v2/devices/", NOT_FOUND),
            ("GET /api/v2/me//", NOT_FOUND),
            ("GET /api/v2%2Fme", NOT_FOUND),
            ("GET /api/v2/m%65", HANDLED),
            ("GET //api/v2/me", HANDLED),
            ("GET /api/v2//me", HANDLED),
            ("GET /opds/", HANDLED),
            ("GET /", REDIRECT),
            ("GET //", REDIRECT),
            ("GET ///", REDIRECT),
            ("GET /reader", REDIRECT),
        ],
    );
}

#[test]
fn routes_in_the_tree_are_found() {
    check(
        &Tree::new(""),
        &[
            ("GET /api/v2/me", HANDLED),
            ("PATCH /api/v2/editions/e/enrichments", HANDLED),
            ("PATCH /api/v2/editions/e/enrichments/a/b", HANDLED),
            ("GET /api/v2/plugins/x/api", HANDLED),
            ("GET /api/v2/plugins/x/api/a/b", HANDLED),
            ("DELETE /api/v2/plugins/x/api", HANDLED),
            ("POST /mcp", HANDLED),
            ("GET /health/live", HANDLED),
            ("GET /health/ready", Resolved::Found(Answer::Ready)),
            ("GET /reader/", STATIC),
            ("GET /reader/missing.js", STATIC),
            ("GET /reader/assets", STATIC),
            ("GET /reader/a/../index.html", STATIC),
        ],
    );
}

#[test]
fn the_voice_session_needs_its_upgrade_headers() {
    let tree = Tree::new("");
    let live = "GET /api/v2/me/voice/live";
    assert_eq!(resolve(&tree, live, &[]), BAD);
    assert_eq!(resolve(&tree, live, &[("connection", "upgrade")]), BAD);
    assert_eq!(
        resolve(&tree, live, &[("connection", "close"), ("upgrade", "websocket")]),
        BAD
    );
    let both = [("connection", "keep-alive, Upgrade"), ("upgrade", "WebSocket")];
    assert_eq!(resolve(&tree, live, &both), HANDLED);
    assert_eq!(resolve(&tree, "POST /api/v2/me/voice/live", &both), NOT_ALLOWED);
    assert_eq!(resolve(&tree, "HEAD /api/v2/me/voice/live", &[]), NOT_ALLOWED);
    assert_eq!(resolve(&tree, "GET /api/v2/me/voice/live/", &both), NOT_FOUND);
}

#[test]
fn a_base_path_moves_the_routes_below_it() {
    check(
        &Tree::new("/wp"),
        &[
            ("GET /wp", REDIRECT),
            ("GET /wp/", REDIRECT),
            ("GET /wp/reader", REDIRECT),
            ("GET /wp/reader/x.js", STATIC),
            ("GET /wp/api/v2/me", HANDLED),
            ("GET /api/v2/me", NOT_FOUND),
            ("GET /", NOT_FOUND),
            ("GET /reader", NOT_FOUND),
            ("GET /health/ready", Resolved::Found(Answer::Ready)),
            ("DELETE /wp/api/v2/release", NOT_ALLOWED),
        ],
    );
    check(
        &Tree::new("/a/b"),
        &[
            ("GET /a/b/", REDIRECT),
            ("GET /a/b/api/v2/me", HANDLED),
            ("GET /a/api/v2/me", NOT_FOUND),
        ],
    );
}

/// Every operation in the contract is a route in the tree, so none is ever answered as a miss.
#[test]
fn every_contract_operation_is_found() {
    let tree = Tree::new("");
    let concrete = |path: &str| {
        path.split('/')
            .map(|s| if s.starts_with('{') { "x" } else { s })
            .collect::<Vec<_>>()
            .join("/")
    };
    for item in wordperch_api::operations::paths() {
        for operation in item.operations {
            let request = format!(
                "{} {}",
                operation.method.key().to_ascii_uppercase(),
                concrete(item.path)
            );
            assert_eq!(resolve(&tree, &request, &[]), HANDLED, "{request}");
        }
    }
    let both = [("connection", "Upgrade"), ("upgrade", "websocket")];
    for socket in wordperch_api::operations::websockets() {
        assert_eq!(
            resolve(&tree, &format!("GET {}", concrete(socket.path)), &both),
            HANDLED,
            "{}",
            socket.path
        );
    }
}

/// Routing reads `/api/v2//me`, `//api/v2/me` and `/api/v2/m%65` as `/api/v2/me`;
/// a decoded `/` or `%` stays escaped, so a route's parameter reads back the same.
#[test]
fn plain_paths_are_what_routing_reads() {
    for (path, plain) in [
        ("/api/v2//me", "/api/v2/me"),
        ("//api/v2/me", "/api/v2/me"),
        ("/api/v2/m%65", "/api/v2/me"),
        ("/%61pi/v2///me", "/api/v2/me"),
        ("/reader/", "/reader/"),
        ("/reader//", "/reader/"),
        ("/", "/"),
        ("/api/v2/books/a%2Fb%25c", "/api/v2/books/a%2Fb%25c"),
        ("/api/v2/books/caf%c3%a9", "/api/v2/books/caf%C3%A9"),
        ("/api/v2/books/%FF", "/api/v2/books/%EF%BF%BD"),
        // One replacement for a surrogate's three bytes, as the JDK decodes them; runs of escapes decode apart.
        ("/api/v2/books/%ED%A0%80", "/api/v2/books/%EF%BF%BD"),
        ("/api/v2/books/%C3x%A9", "/api/v2/books/%EF%BF%BDx%EF%BF%BD"),
    ] {
        assert_eq!(super::plain(path), plain, "{path}");
        assert_eq!(super::plain(plain), plain, "{plain}");
    }
}
