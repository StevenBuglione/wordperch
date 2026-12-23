#![expect(
    clippy::expect_used,
    reason = "a missing file fails the test the way an assertion would"
)]

use std::path::Path;

use wordperch_architecture::{Workspace, tracked_rust_files};

const HTTP: &str = "crates/http/src";
const ONE_CHECK: &str = "crates/http/src/api/access.rs";

const DECIDES: &[(&str, &[&str])] = &[
    ("S::Permissions::allows(", &[]),
    ("AccountsStanding::administration(", &[]),
    ("Administration::Confirmed", &[]),
    ("Administration::ServerCode", &[]),
    ("\"wordperch-owner\"", &[]),
    ("AccountsOwner::for_session(", &[]),
    ("Who::Owner", &[]),
    ("Access::Owner", &["crates/http/src/api/plugins.rs"]),
    (
        "OWNER_COOKIE",
        &["crates/http/src/api/setup.rs", "crates/http/src/api/admin_access.rs"],
    ),
    (
        "AccountsPermissions::read(",
        &["crates/http/src/api/readers.rs", "crates/http/src/api/sessions.rs"],
    ),
];

fn is_a_test(path: &Path) -> bool {
    path.components()
        .any(|part| matches!(part.as_os_str().to_str(), Some("tests" | "tests.rs")))
}

fn shipped(text: &str) -> &str {
    text.split_once("#[cfg(test)]\nmod tests {")
        .map_or(text, |(before, _)| before)
}

fn found_in(path: &str, text: &str) -> Vec<String> {
    shipped(text)
        .lines()
        .enumerate()
        .flat_map(|(number, line)| {
            DECIDES
                .iter()
                .filter(move |(sign, allowed)| line.contains(sign) && !allowed.contains(&path))
                .map(move |(sign, _)| format!("{path}:{}: {sign}", number + 1))
        })
        .collect()
}

#[test]
fn only_the_one_check_decides_who_may_do_what() {
    let root = Workspace::load().expect("cargo metadata").root;
    let mut read = 0;
    let mut wrong = Vec::new();
    for path in tracked_rust_files(&root) {
        let name = path.to_string_lossy().into_owned();
        if !path.starts_with(HTTP) || name == ONE_CHECK || is_a_test(&path) {
            continue;
        }
        read += 1;
        wrong.extend(found_in(
            &name,
            &std::fs::read_to_string(root.join(&path)).expect("a source file"),
        ));
    }
    assert!(read > 100, "only {read} files were read");
    assert!(
        wrong.is_empty(),
        "declare what the operation needs and ask `access` (docs/v2.0/platform/permissions.md): {wrong:#?}"
    );
}

#[test]
fn a_handler_that_checks_for_itself_is_found() {
    let own = "let open = cookie(headers, \"wordperch-owner\");\nif S::AccountsOwner::for_session(db, open, now)? {}\n";
    assert_eq!(found_in("crates/http/src/api/books.rs", own).len(), 2);
    let sets = "name: super::access::OWNER_COOKIE,\n";
    assert_eq!(found_in("crates/http/src/api/setup.rs", sets), Vec::<String>::new());
    assert_eq!(found_in("crates/http/src/api/books.rs", sets).len(), 1);
}
