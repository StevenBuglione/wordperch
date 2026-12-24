#![expect(
    clippy::expect_used,
    reason = "a missing file fails the test the way an assertion would"
)]

use std::collections::BTreeSet;
use std::path::Path;

use wordperch_architecture::{Workspace, tracked_rust_files};

const LIST: &str = "docs/v2.0/platform/independent-accounts.md";
const HEADING: &str = "## Every way in";

const OPENS: [&str; 2] = ["open_session(", "adopt("];
const ANSWERS: [&str; 8] = [
    "signed_in_reply(",
    "name: READER_COOKIE,",
    "AccountsLocal::login(",
    "AccountsLocal::enroll(",
    "AccountsLocal::finish(",
    "AccountsAdminTrust::begin(",
    "AccountsOutside::open(",
    ".authenticate(",
];

struct Way {
    route: String,
    accounts: String,
    http: Vec<String>,
}

fn listed(root: &Path) -> Vec<Way> {
    let text = std::fs::read_to_string(root.join(LIST)).expect("the account guide");
    let section = text.split_once(HEADING).expect("the list of ways in").1;
    let code = |cell: &str| cell.trim().trim_matches('`').to_owned();
    section
        .lines()
        .skip_while(|line| !line.starts_with("| `"))
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
            let [route, _, accounts, http] = cells[..] else {
                unreachable!("four columns: {line}")
            };
            Way {
                route: code(route),
                accounts: code(accounts),
                http: http.split(',').map(code).collect(),
            }
        })
        .collect()
}

fn defined(line: &str) -> Option<&str> {
    let name = line.split_once("fn ")?;
    let words = ["", "pub", "const", "async", "pub(crate)", "pub(super)"];
    name.0
        .split_whitespace()
        .all(|word| words.contains(&word))
        .then(|| name.1.split(['(', '<']).next().unwrap_or_default())
}

fn functions_with(root: &Path, folder: &str, markers: &[&str]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in tracked_rust_files(root) {
        let Ok(inside) = path.strip_prefix(folder) else {
            continue;
        };
        let module = inside.with_extension("").to_string_lossy().replace('/', "::");
        if module.split("::").any(|part| part == "tests") {
            continue;
        }
        let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
        let mut function = "";
        for line in text.lines() {
            if let Some(name) = defined(line) {
                function = name;
            }
            let own = defined(line).is_some_and(|name| markers.iter().any(|m| m.trim_end_matches('(') == name));
            if !own && markers.iter().any(|marker| line.contains(marker)) {
                found.insert(format!("{module}::{function}"));
            }
        }
    }
    found
}

#[test]
fn every_way_to_open_a_reader_session_is_on_the_list() {
    let root = Workspace::load().expect("cargo metadata").root;
    let ways = listed(&root);
    let help = format!("a new way to sign in needs a decision and a row under \"{HEADING}\" in {LIST}");
    assert_eq!(
        functions_with(&root, "crates/accounts/src", &OPENS),
        ways.iter().map(|way| way.accounts.clone()).collect(),
        "{help}"
    );
    let served: BTreeSet<String> = functions_with(&root, "crates/http/src/api", &ANSWERS)
        .into_iter()
        .filter(|name| name != "sessions::cleared" && name != "sessions::signed_in_reply")
        .collect();
    assert_eq!(served, ways.into_iter().flat_map(|way| way.http).collect(), "{help}");
}

#[test]
fn only_one_function_writes_a_reader_session() {
    let root = Workspace::load().expect("cargo metadata").root;
    let crates = tracked_rust_files(&root)
        .into_iter()
        .filter_map(|path| {
            let mut parts = path
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned());
            (parts.next()? == "crates").then(|| parts.next())?
        })
        .collect::<BTreeSet<_>>();
    let writers: BTreeSet<String> = crates
        .into_iter()
        .filter(|name| !["conformance", "testkit", "architecture"].contains(&name.as_str()))
        .flat_map(|name| functions_with(&root, &format!("crates/{name}/src"), &["INTO reader_session"]))
        .collect();
    assert_eq!(writers, BTreeSet::from(["local::open_session".to_owned()]));
}

#[test]
fn the_listed_routes_are_the_ones_served() {
    let root = Workspace::load().expect("cargo metadata").root;
    let text = std::fs::read_to_string(root.join("contracts/v2/setup.openapi.json")).expect("the API description");
    let ways = listed(&root);
    assert!(!ways.is_empty(), "no way in is listed");
    for way in ways {
        let (method, path) = way.route.split_once(' ').expect("a method and a path");
        let served = text
            .split_once(&format!("\"{path}\": {{"))
            .is_some_and(|(_, rest)| rest.trim_start().starts_with(&format!("\"{}\"", method.to_lowercase())));
        assert!(served, "{} isn't in the API", way.route);
    }
}
