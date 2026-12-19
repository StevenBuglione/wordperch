use std::collections::BTreeSet;

use wordperch_architecture::{
    ALLOWLIST, BANNED, LAYERS, Workspace, allowed_set, kind_name, may_depend, may_dev_depend,
};

#[test]
fn every_member_declares_a_known_layer() {
    let workspace = Workspace::load();
    let missing: Vec<String> = workspace
        .members()
        .filter(|p| workspace.layer(&p.name).is_none_or(|l| !LAYERS.contains(&l.as_str())))
        .map(|p| p.name.to_string())
        .collect();
    assert!(
        missing.is_empty(),
        "set [package.metadata.wordperch] layer in: {missing:?}"
    );
}

#[test]
fn dependencies_follow_the_layers() {
    let workspace = Workspace::load();
    let allowed = allowed_set(&workspace.allowlist(), "edges");
    let mut found = BTreeSet::new();
    for package in workspace.members() {
        let Some(from) = workspace.layer(&package.name) else {
            continue;
        };
        for dependency in &package.dependencies {
            let Some(to) = workspace.layer(&dependency.name) else {
                continue;
            };
            let kind = kind_name(dependency.kind);
            let ok = if kind == "dev" {
                may_dev_depend(&from, &to)
            } else {
                may_depend(&from, &to)
            };
            let same_domain_api = dependency.name.strip_suffix("-api") == Some(package.name.as_str());
            if !ok && !same_domain_api {
                found.insert(format!(
                    "{} -> {} ({kind}, {from} -> {to})",
                    package.name, dependency.name
                ));
            }
        }
    }
    let new: Vec<&String> = found.difference(&allowed).collect();
    let gone: Vec<&String> = allowed.difference(&found).collect();
    assert!(
        new.is_empty(),
        "dependencies that cross the layers (see docs/contributing/rust-architecture.md): {new:#?}"
    );
    assert!(
        gone.is_empty(),
        "remove these fixed entries from {ALLOWLIST}: {gone:#?}"
    );
}

#[test]
fn nothing_depends_on_the_composition_root() {
    let workspace = Workspace::load();
    let dependents: Vec<String> = workspace
        .members()
        .filter(|p| {
            p.dependencies
                .iter()
                .any(|d| workspace.layer(&d.name).as_deref() == Some("root"))
        })
        .map(|p| p.name.to_string())
        .collect();
    assert!(dependents.is_empty(), "the composition root is a leaf: {dependents:?}");
}

#[test]
fn banned_crates_are_not_dependencies() {
    let workspace = Workspace::load();
    let mut found = Vec::new();
    for package in workspace.members().filter(|p| p.name.as_str() != "workspace-hack") {
        for dependency in &package.dependencies {
            if let Some((_, why)) = BANNED.iter().find(|(name, _)| *name == dependency.name) {
                found.push(format!("{} uses {}: {why}", package.name, dependency.name));
            }
            let layer = workspace.layer(&package.name).unwrap_or_default();
            if dependency.name == "anyhow" && !matches!(layer.as_str(), "root" | "tooling") {
                found.push(format!(
                    "{} uses anyhow: library crates return typed errors",
                    package.name
                ));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn members_share_the_workspace_settings() {
    let workspace = Workspace::load();
    let mut wrong = Vec::new();
    for package in workspace.members() {
        let manifest = std::fs::read_to_string(&package.manifest_path).unwrap_or_default();
        if package.name.as_str() != "workspace-hack" && !manifest.contains("[lints]\nworkspace = true") {
            wrong.push(format!("{}: [lints] workspace = true", package.name));
        }
        if package.publish.as_ref().is_none_or(|p| !p.is_empty()) {
            wrong.push(format!("{}: publish = false", package.name));
        }
        if package.edition.as_str() != "2024" {
            wrong.push(format!("{}: edition 2024", package.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const IO_CRATES: &[&str] = &[
    "rusqlite",
    "tokio",
    "reqwest",
    "hyper",
    "axum",
    "wasmtime",
    "bollard",
    "wordperch-store",
];

#[test]
fn contracts_stay_free_of_io() {
    let workspace = Workspace::load();
    let mut found = Vec::new();
    for package in workspace.members() {
        if workspace.layer(&package.name).as_deref() != Some("api") {
            continue;
        }
        for dependency in &package.dependencies {
            if dependency.kind == cargo_metadata::DependencyKind::Normal
                && IO_CRATES.contains(&dependency.name.as_str())
            {
                found.push(format!("{} -> {}", package.name, dependency.name));
            }
        }
    }
    assert!(
        found.is_empty(),
        "api crates hold value types and traits only: {found:?}"
    );
}
