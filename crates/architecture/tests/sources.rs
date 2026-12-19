use std::collections::BTreeMap;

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
