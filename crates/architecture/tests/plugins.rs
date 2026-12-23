use std::collections::BTreeSet;
use std::path::Path;

use wordperch_architecture::{Workspace, tracked_rust_files};

fn lints(manifest: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(manifest).unwrap_or_default();
    let mut inside = false;
    let mut found = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.starts_with("[workspace.lints");
        }
        if inside && !line.is_empty() && !line.starts_with('#') {
            found.push(line.to_owned());
        }
    }
    found
}

#[test]
fn plugins_follow_the_servers_lints() {
    let root = Workspace::load().expect("cargo metadata").root;
    let mut server = lints(&root.join("Cargo.toml"));
    let forbidden = server
        .iter_mut()
        .find(|line| *line == "unsafe_code = \"forbid\"")
        .expect("the server forbids unsafe code");
    "unsafe_code = \"deny\"".clone_into(forbidden);
    assert_eq!(
        lints(&root.join("plugins/Cargo.toml")),
        server,
        "plugins/Cargo.toml carries the server's lint tables, line for line; generated exports need deny, not forbid"
    );
}

const EXPORTS: &str =
    "#[expect(unsafe_code, reason = \"wit-bindgen generates this code\")]\nmod component {\n    use super::{";

const UNSAFE: [&str; 6] = [
    "unsafe_code",
    "unsafe {",
    "unsafe fn",
    "unsafe impl",
    "unsafe extern",
    "#[unsafe(",
];

fn holds_own_unsafe(text: &str) -> bool {
    let exports = |after: &str| {
        after.split_once("\n}").is_some_and(|(module, _)| {
            module
                .lines()
                .skip(1)
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .all(|line| line.starts_with("bindings::export!("))
        })
    };
    text.split(EXPORTS).skip(1).any(|after| !exports(after)) || {
        let rest = text.replace(EXPORTS, "");
        UNSAFE.iter().any(|word| rest.contains(word))
    }
}

#[test]
fn only_generated_exports_hold_unsafe_code() {
    let root = Workspace::load().expect("cargo metadata").root;
    let read = |path: &Path| std::fs::read_to_string(root.join(path)).unwrap_or_default();
    let guests: Vec<_> = tracked_rust_files(&root)
        .into_iter()
        .filter(|path| path.starts_with("plugins"))
        .collect();
    assert!(
        guests.iter().any(|path| read(path).contains(EXPORTS)),
        "no generated exports were found"
    );
    let wrong: Vec<_> = guests.iter().filter(|path| holds_own_unsafe(&read(path))).collect();
    assert!(
        wrong.is_empty(),
        "a plugin writes no unsafe code of its own: {wrong:#?}"
    );
}

#[test]
fn unsafe_code_beside_the_exports_is_found() {
    let module = |inside: &str| format!("{EXPORTS}Lab, bindings}};\n\n    {inside}\n}}\n");
    assert!(!holds_own_unsafe(&module("bindings::export!(Lab);")));
    assert!(holds_own_unsafe(&module("pub fn read() { danger() }")));
    assert!(holds_own_unsafe("fn read() { unsafe { danger() } }"));
}

#[test]
fn only_the_server_sets_the_lint_and_format_limits() {
    let workspace = Workspace::load_plugins().expect("cargo metadata");
    let own: Vec<String> = workspace
        .members()
        .filter_map(|package| package.manifest_path.parent())
        .flat_map(|dir| dir.ancestors())
        .filter(|dir| dir.as_std_path().starts_with(workspace.root.join("plugins")) || dir.ends_with("plugins"))
        .flat_map(|dir| {
            [
                "clippy.toml",
                ".clippy.toml",
                "rustfmt.toml",
                ".rustfmt.toml",
                "deny.toml",
            ]
            .map(|name| dir.join(name))
        })
        .filter(|file| file.exists())
        .map(|file| file.to_string())
        .collect();
    assert!(own.is_empty(), "plugins use the files at the root: {own:#?}");
}

#[test]
fn new_plugins_start_with_the_same_lints() {
    let templates = Workspace::load()
        .expect("cargo metadata")
        .root
        .join("tools/plugin-kit/templates");
    let mut seen = 0;
    for entry in std::fs::read_dir(&templates).expect("the templates").flatten() {
        let manifest = entry.path().join("Cargo.toml");
        if !manifest.exists() {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&manifest).unwrap_or_default();
        assert!(text.contains("[lints]\nworkspace = true"), "{}", manifest.display());
    }
    assert!(seen > 0, "the templates were not found");
}

const OUTSIDE: &[&str] = &[
    "std::fs",
    "std::net",
    "std::process",
    "std::env",
    "std::thread::spawn",
    "extern \"C\"",
];

const NATIVE: &[&str] = &["plugins/sdk/cli/", "plugins/fixtures/host-lab/"];

#[test]
fn plugins_reach_outside_only_through_the_sdk() {
    let root = Workspace::load().expect("cargo metadata").root;
    let guests: Vec<String> = tracked_rust_files(&root)
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .filter(|path| path.starts_with("plugins/") && path.contains("/src/") && !path.ends_with("tests.rs"))
        .filter(|path| !NATIVE.iter().any(|native| path.starts_with(native)))
        .collect();
    assert!(guests.iter().any(|path| path.starts_with("plugins/sdk/rust/")));
    let offenders: Vec<String> = guests
        .iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
            OUTSIDE
                .iter()
                .find(|name| text.contains(*name))
                .map(|name| format!("{path} ({name})"))
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "a plugin has no files, network or processes of its own: use the SDK's imports: {offenders:#?}"
    );
}

fn plugin_files(source: &str) -> impl Iterator<Item = String> {
    source
        .split('"')
        .filter_map(|literal| literal.split_once("../plugins/"))
        .filter(|(before, _)| before.trim_start_matches(['.', '/']).is_empty())
        .map(|(_, file)| format!("plugins/{file}"))
}

#[test]
fn the_release_build_copies_every_plugin_file_the_server_includes() {
    let root = Workspace::load().expect("cargo metadata").root;
    let read = |file: &str| std::fs::read_to_string(root.join(file)).expect("a build file");
    let (flake, copied) = (read("flake.nix"), read("tools/dev/rust-flake"));
    let server = copied.split("$kind == plugins").next().expect("the server's files");
    let (_, sources) = flake.split_once("serverSources = pkgs:").expect("the server's sources");
    let (sources, _) = sources.split_once("server = pkgs:").expect("the server's derivation");
    let included: BTreeSet<String> = tracked_rust_files(&root)
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .filter(|path| path.contains("crates/") && !path.contains("/tests/") && !path.contains("crates/architecture"))
        .flat_map(|path| {
            plugin_files(&std::fs::read_to_string(root.join(path)).expect("a source file")).collect::<Vec<_>>()
        })
        .collect();
    let connectors: Vec<&String> = included
        .iter()
        .filter(|file| file.starts_with("plugins/harnesses/"))
        .collect();
    assert!(
        connectors.is_empty(),
        "AI connectors ship on the plugin shelf, not in the server: {connectors:?}"
    );
    let missing: Vec<&String> = included
        .iter()
        .filter(|file| !sources.contains(&format!("./{file}\n")) || !server.contains(file.as_str()))
        .collect();
    assert!(
        !included.is_empty() && missing.is_empty(),
        "add {missing:?} to the server's sources in flake.nix and tools/dev/rust-flake; found {included:?}"
    );
}
