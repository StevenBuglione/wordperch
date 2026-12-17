//! The layer rules of the workspace, checked against `cargo metadata`.
//!
//! The rules keep each heavy or framework dependency in the one crate that adapts it, keep the pure
//! crates free of IO, and keep the conformance suite a black box that only speaks HTTP.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::{Context, bail};
use serde::Deserialize;

/// Third-party crates that only the named workspace crates may depend on directly.
const CONFINED: &[(&str, &[&str])] = &[
    (
        "axum",
        &[
            "wordperch-http",
            "wordperch-server",
            "wordperch-mcp",
            "wordperch-testkit",
        ],
    ),
    ("axum-extra", &["wordperch-http", "wordperch-server"]),
    ("tower-http", &["wordperch-http", "wordperch-server"]),
    ("wasmtime", &["wordperch-plugins"]),
    ("wasmtime-wasi", &["wordperch-plugins"]),
    ("bollard", &["wordperch-agents", "wordperch-testkit"]),
    // Native format libraries run only in the helper process the server starts for one job (M6, #266).
    ("pdfium-render", &["wordperch-content-helper"]),
    ("unrar", &["wordperch-content-helper"]),
    ("rmcp", &["wordperch-mcp", "wordperch-testkit"]),
    ("utoipa-axum", &["wordperch-http"]),
];

/// Crates that must stay free of IO and async runtimes.
const PURE: &[&str] = &[
    "wordperch-domain",
    "wordperch-api",
    "wordperch-crypto",
    "wordperch-content",
    "wordperch-openui",
];
const IO: &[&str] = &[
    "tokio", "rusqlite", "reqwest", "hyper", "axum", "tower", "wasmtime", "bollard",
];

/// The only workspace crates the content helper may use: it gets a path and answers in JSON, and has no business
/// with the database, the network or keys.
const HELPER: &str = "wordperch-content-helper";
const HELPER_MAY_USE: &[&str] = &["wordperch-content", "wordperch-domain", "workspace-hack"];

/// The only workspace crates the black-box conformance suite may use.
const CONFORMANCE_MAY_USE: &[&str] = &["wordperch-api", "wordperch-testkit", "workspace-hack"];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
}

pub(crate) fn check() -> anyhow::Result<()> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .output()
        .context("running cargo metadata")?;
    if !output.status.success() {
        bail!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr));
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout)?;
    let members: Vec<&Package> = metadata
        .packages
        .iter()
        .filter(|p| metadata.workspace_members.contains(&p.id))
        .collect();
    let workspace: Vec<&str> = members.iter().map(|p| p.name.as_str()).collect();
    let mut problems: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for package in &members {
        let name = package.name.as_str();
        // Test and build helpers may use anything; the rules guard what ships.
        let normal = package.dependencies.iter().filter(|d| d.kind.is_none());
        for dependency in normal {
            let dep = dependency.name.as_str();
            if let Some((_, allowed)) = CONFINED.iter().find(|(confined, _)| *confined == dep)
                && !allowed.contains(&name)
            {
                problems
                    .entry(name)
                    .or_default()
                    .push(format!("{dep} belongs only in {}", allowed.join(", ")));
            }
            if (PURE.contains(&name) || name == HELPER) && IO.contains(&dep) {
                problems
                    .entry(name)
                    .or_default()
                    .push(format!("{dep} brings IO into a pure crate or the content helper"));
            }
            if workspace.contains(&dep) {
                if dep == "wordperch-server" {
                    problems
                        .entry(name)
                        .or_default()
                        .push("nothing depends on the binary crate".into());
                }
                if dep == "wordperch-http" && !["wordperch-server", "wordperch-testkit"].contains(&name) {
                    problems
                        .entry(name)
                        .or_default()
                        .push("only the binary wires the HTTP adapter".into());
                }
                // Compile-time derives are pure by nature.
                if PURE.contains(&name)
                    && !["wordperch-domain", "wordperch-wire-derive", "workspace-hack"].contains(&dep)
                {
                    problems
                        .entry(name)
                        .or_default()
                        .push(format!("a pure crate may not use {dep}"));
                }
                if name == HELPER && !HELPER_MAY_USE.contains(&dep) {
                    problems
                        .entry(name)
                        .or_default()
                        .push(format!("the content helper may not use {dep}"));
                }
                if name == "wordperch-conformance" && !CONFORMANCE_MAY_USE.contains(&dep) {
                    problems
                        .entry(name)
                        .or_default()
                        .push(format!("the conformance suite only speaks HTTP, not {dep}"));
                }
            }
        }
    }
    if problems.is_empty() {
        eprintln!("deps-check: {} crates keep their layer boundaries", members.len());
        return Ok(());
    }
    for (crate_name, list) in &problems {
        for problem in list {
            eprintln!("deps-check: {crate_name}: {problem}");
        }
    }
    bail!("{} crates cross a layer boundary", problems.len())
}
