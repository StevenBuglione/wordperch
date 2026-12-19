use std::collections::{BTreeMap, BTreeSet};

const HTTP_SQL_EXEMPT: &str = "crates/http/sql-exempt.json";

use wordperch_architecture::{ALLOWLIST, MAX_LINES, Workspace, allowed_counts, tracked_rust_files};

#[test]
fn source_files_stay_small() {
    let workspace = Workspace::load();
    let allowed = allowed_counts(&workspace.allowlist(), "long_files");
    let mut over = Vec::new();
    let mut found = BTreeMap::new();
    for path in tracked_rust_files(&workspace.root) {
        let lines = std::fs::read_to_string(workspace.root.join(&path))
            .unwrap_or_default()
            .lines()
            .count();
        if lines <= MAX_LINES {
            continue;
        }
        let key = path.to_string_lossy().into_owned();
        let limit = allowed.get(&key).copied().unwrap_or(0);
        if u64::try_from(lines).unwrap_or(u64::MAX) > limit.max(u64::try_from(MAX_LINES).unwrap_or(0)) {
            over.push(format!("{key}: {lines} lines (limit {})", limit.max(600)));
        }
        found.insert(key, lines);
    }
    let gone: Vec<&String> = allowed.keys().filter(|k| !found.contains_key(*k)).collect();
    assert!(
        over.is_empty(),
        "split these files into modules of at most {MAX_LINES} lines: {over:#?}"
    );
    assert!(
        gone.is_empty(),
        "remove these fixed entries from {ALLOWLIST} long_files: {gone:#?}"
    );
}

#[test]
fn modules_do_not_reexport_globs() {
    let workspace = Workspace::load();
    let allowed = allowed_counts(&workspace.allowlist(), "glob_reexports");
    let mut over = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        let count = text
            .lines()
            .filter(|l| {
                let l = l.trim_start();
                (l.starts_with("pub use ") || l.starts_with("pub(crate) use ")) && l.contains("::*")
            })
            .count();
        let key = path.to_string_lossy().into_owned();
        let limit = allowed.get(&key).copied().unwrap_or(0);
        if u64::try_from(count).unwrap_or(u64::MAX) > limit {
            over.push(format!("{key}: {count} glob re-exports"));
        }
    }
    assert!(over.is_empty(), "name what a module re-exports: {over:#?}");
}

#[test]
fn http_reaches_sql_only_in_its_exempt_files() {
    let workspace = Workspace::load();
    let listed: BTreeSet<String> = std::fs::read_to_string(workspace.root.join(HTTP_SQL_EXEMPT))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let found: BTreeSet<String> = tracked_rust_files(&workspace.root)
        .into_iter()
        .filter(|path| path.starts_with("crates/http/src"))
        .filter(|path| {
            std::fs::read_to_string(workspace.root.join(path)).is_ok_and(|text| text.contains("disallowed_methods"))
        })
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let unlisted: Vec<&String> = found.difference(&listed).collect();
    let fixed: Vec<&String> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty(),
        "move this SQL into its domain crate and call it through the api trait: {unlisted:#?}"
    );
    assert!(
        fixed.is_empty(),
        "remove these fixed entries from {HTTP_SQL_EXEMPT}: {fixed:#?}"
    );
}

#[test]
fn http_clippy_extends_the_workspace_config() {
    let workspace = Workspace::load();
    let root = std::fs::read_to_string(workspace.root.join("clippy.toml")).unwrap_or_default();
    let http = std::fs::read_to_string(workspace.root.join("crates/http/clippy.toml")).unwrap_or_default();
    let shared: String = http
        .lines()
        .filter(|line| !line.contains("\"rusqlite::"))
        .flat_map(|line| [line, "\n"])
        .collect();
    assert!(http.contains("\"rusqlite::Connection::query_row\""));
    assert_eq!(
        shared, root,
        "crates/http/clippy.toml must be clippy.toml plus the rusqlite methods"
    );
}

const LAUNCHERS: &[&str] = &[
    "process::Command",
    "Command::new",
    "tokio::process",
    "CommandExt",
    "process::Child",
    "posix_spawn",
    "libc::fork",
    "libc::vfork",
    "libc::exec",
    "unistd::fork",
    "unistd::exec",
    "pre_exec",
];

const LAUNCHES: &[&str] = &["crates/content/src/helper.rs", "crates/architecture/src/lib.rs"];

#[test]
fn only_the_helper_and_the_architecture_tests_start_host_processes() {
    let workspace = Workspace::load();
    let shipped: Vec<String> = tracked_rust_files(&workspace.root)
        .into_iter()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .filter(|path| path.split('/').nth(2) == Some("src") && path.starts_with("crates/"))
        .collect();
    for expected in ["crates/agents/src/runtime.rs", "crates/agents/src/engine.rs"] {
        assert!(shipped.iter().any(|p| p == expected), "{expected} was not scanned");
    }
    let offenders: Vec<String> = shipped
        .iter()
        .filter(|path| !LAUNCHES.contains(&path.as_str()))
        .filter_map(|path| {
            let text = std::fs::read_to_string(workspace.root.join(path)).unwrap_or_default();
            LAUNCHERS
                .iter()
                .find(|launcher| text.contains(*launcher))
                .map(|launcher| format!("{path} ({launcher})"))
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "agent programs run in a container, never as a host process: {offenders:#?}"
    );
}
