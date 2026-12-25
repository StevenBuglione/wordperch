use std::path::Path;

use cargo_metadata::DependencyKind;
use wordperch_architecture::{Workspace, tracked_rust_files};

const LIBRARY: &[&str] = &["wordperch-manager-api", "wordperch-manager"];
const FOLDERS: &[&str] = &["crates/manager-api/src", "crates/manager/src"];
const TERMINAL: &[&str] = &[
    "stdout()",
    "stderr()",
    "stdin()",
    "println!",
    "print!",
    "IsTerminal",
    "ExitCode",
    "process::exit",
    "env::args",
];
const TERMINAL_CRATES: &[&str] = &["clap", "anstream", "anstyle", "crossterm", "dialoguer", "indicatif"];

#[test]
fn the_managers_library_has_no_terminal_code() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut scanned = 0;
    let mut wrong = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        if !FOLDERS.iter().any(|folder| path.starts_with(Path::new(folder))) {
            continue;
        }
        scanned += 1;
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        let found = TERMINAL.iter().filter(|word| text.contains(**word));
        wrong.extend(found.map(|word| format!("{}: {word}", path.display())));
    }
    for package in workspace.members().filter(|p| LIBRARY.contains(&p.name.as_str())) {
        let shipped = package.dependencies.iter().filter(|d| d.kind == DependencyKind::Normal);
        wrong.extend(
            shipped
                .filter(|d| TERMINAL_CRATES.contains(&d.name.as_str()))
                .map(|d| format!("{}: {}", package.name, d.name)),
        );
    }
    assert!(scanned > 20, "only {scanned} files were looked at");
    assert!(
        wrong.is_empty(),
        "words, prompts and exit statuses belong in crates/manager-cli: {wrong:#?}"
    );
}
