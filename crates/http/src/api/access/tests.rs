use axum::http::Method;
use wordperch_contract::contract::Needs;
use wordperch_contract::operations;
use wordperch_permissions_api::{Permission, Scope};

use super::declared::{Declared, declared};

fn needs(method: &str, path: &str) -> Option<Needs> {
    declared(&Method::from_bytes(method.as_bytes()).unwrap(), path).map(|found| found.needs)
}

fn scope(method: &str, path: &str) -> Option<Scope> {
    needs(method, path).and_then(Needs::scope)
}

#[test]
fn every_declared_operation_is_found_with_its_own_needs() {
    for item in operations::paths() {
        let path = item
            .path
            .split('/')
            .map(|segment| if segment.starts_with('{') { "x-1" } else { segment })
            .collect::<Vec<_>>()
            .join("/");
        for operation in item.operations {
            let found = needs(&operation.method.key().to_uppercase(), &path);
            assert_eq!(found, Some(operation.needs), "{}", operation.id);
        }
    }
    for socket in operations::websockets() {
        assert_eq!(needs("GET", socket.path), Some(socket.needs), "{}", socket.path);
    }
}

#[test]
fn a_literal_segment_wins_over_a_name() {
    let order = needs("PUT", "/api/v2/admin/libraries/order");
    assert_eq!(order, Some(Needs::Scoped(Permission::ManageLibraries, Scope::Admin)));
}

#[test]
fn an_unknown_request_declares_nothing() {
    for (method, path) in [
        ("GET", "/api/v2/books/"),
        ("GET", "/api/v2/books//cover"),
        ("GET", "/api/v2/nothing"),
        ("get", "/api/v2/books"),
        ("OPTIONS", "/api/v2/books"),
        ("GET", "/api/v2/plugins//api/x"),
        ("GET", "/api/v2/plugins/a/b/api/x"),
        ("GET", "/api/v2/plugins/a/apiary"),
        ("GET", ""),
    ] {
        assert_eq!(needs(method, path), None, "{method} {path}");
    }
}

#[test]
fn a_plugin_endpoint_may_have_any_number_of_segments() {
    let wanted = Some(Needs::Permission(Permission::UsePlugins));
    for path in ["/api", "/api/", "/api/a", "/api/a/b/c"] {
        assert_eq!(needs("GET", &format!("/api/v2/plugins/p{path}")), wanted, "{path}");
    }
}

#[test]
fn reading_the_headers_needs_what_reading_the_body_needs() {
    let found: Option<Declared> = declared(&Method::HEAD, "/api/v2/books/b-1/cover");
    assert_eq!(found, declared(&Method::GET, "/api/v2/books/b-1/cover"));
    assert!(found.is_some());
}

#[test]
fn a_key_reaches_an_operation_only_through_its_declared_scope() {
    assert_eq!(scope("GET", "/api/v2/books"), Some(Scope::LibraryRead));
    assert_eq!(scope("HEAD", "/api/v2/books/b-1/cover"), Some(Scope::LibraryRead));
    assert_eq!(scope("GET", "/api/v2/books/%2F/notes"), Some(Scope::NotesRead));
    assert_eq!(scope("POST", "/api/v2/books/b/notes"), Some(Scope::NotesWrite));
    assert_eq!(scope("PATCH", "/api/v2/admin/feedback/f"), Some(Scope::Admin));
    assert_eq!(scope("POST", "/api/v2/admin/jobs/j/cancel"), Some(Scope::Admin));
    assert_eq!(scope("POST", "/api/v2/admin/jobs/backup"), Some(Scope::Admin));
    assert_eq!(scope("GET", "/api/v2/admin/backups"), Some(Scope::Admin));
    assert_eq!(scope("DELETE", "/api/v2/admin/backups/b"), None);
    assert_eq!(scope("POST", "/api/v2/admin/backups/b/restore"), None);
    assert_eq!(scope("GET", "/api/v2/me/keys"), None);
    assert_eq!(scope("POST", "/api/v2/books"), None);
}

const OPEN_TO_ANYONE: [&str; 24] = [
    "askForAgentAccess",
    "beginPasskeySignIn",
    "cancelDisplayPairing",
    "capabilities",
    "claimInstallation",
    "currentOwner",
    "disconnectDisplay",
    "enrollAccount",
    "exchangeAgentAccess",
    "exchangeDisplayPairing",
    "finishOidcSignIn",
    "receiveOidcBackChannelLogout",
    "recoverAccount",
    "release",
    "requestDisplayPairing",
    "sessionState",
    "setupStatus",
    "showcase",
    "showcaseCover",
    "signInMethods",
    "signInWithPasskey",
    "signInWordPerch",
    "signOut",
    "startOidcSignIn",
];

#[test]
fn an_operation_that_takes_a_ticket_says_so() {
    for operation in operations::paths().iter().flat_map(|item| item.operations) {
        let takes = operation.parameters.iter().any(|parameter| parameter.name == "ticket");
        assert_eq!(
            matches!(operation.needs, Needs::Ticketed(..)),
            takes,
            "{}",
            operation.id
        );
    }
}

#[test]
fn only_these_operations_are_open_to_anyone() {
    let mut open: Vec<&str> = operations::paths()
        .iter()
        .flat_map(|item| item.operations)
        .filter(|operation| matches!(operation.needs, Needs::Nobody(_)))
        .map(|operation| operation.id)
        .collect();
    open.sort_unstable();
    assert_eq!(open, OPEN_TO_ANYONE);
}
