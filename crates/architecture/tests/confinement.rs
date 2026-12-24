use std::collections::BTreeSet;

use cargo_metadata::DependencyKind;
use wordperch_architecture::Workspace;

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
    ("cedar-policy", &["wordperch-permissions"]),
    ("oci-client", &["wordperch-artifacts"]),
    ("bollard", &["wordperch-agents", "wordperch-testkit"]),
    ("pdfium-render", &["wordperch-content-helper"]),
    ("symphonia", &["wordperch-content-helper"]),
    ("unrar", &["wordperch-content-helper"]),
    ("rmcp", &["wordperch-mcp", "wordperch-testkit"]),
    ("utoipa-axum", &["wordperch-http"]),
    ("tar", &["wordperch-manager"]),
    ("zstd", &["wordperch-manager"]),
];

const PURE: &[&str] = &[
    "wordperch-core",
    "wordperch-contract",
    "wordperch-crypto",
    "wordperch-content",
    "wordperch-openui",
];
const PURE_MAY_USE: &[&str] = &["wordperch-core", "wordperch-wire-derive", "workspace-hack"];
const IO: &[&str] = &[
    "tokio", "rusqlite", "reqwest", "hyper", "axum", "tower", "wasmtime", "bollard",
];
const HELPER: &str = "wordperch-content-helper";
const HELPER_MAY_USE: &[&str] = &["wordperch-content", "wordperch-core", "workspace-hack"];
const CONFORMANCE: &str = "wordperch-conformance";
const CONFORMANCE_MAY_USE: &[&str] = &["wordperch-contract", "wordperch-testkit", "workspace-hack"];
const HTTP_WIRED_BY: &[&str] = &["wordperch-server", "wordperch-testkit"];

fn shipped_edges(workspace: &Workspace) -> Vec<(String, String, bool)> {
    let members: BTreeSet<&str> = workspace.members().map(|p| p.name.as_str()).collect();
    workspace
        .members()
        .flat_map(|package| {
            package
                .dependencies
                .iter()
                .filter(|d| d.kind == DependencyKind::Normal)
                .map(|d| {
                    (
                        package.name.to_string(),
                        d.name.clone(),
                        members.contains(d.name.as_str()),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn heavy_crates_stay_where_they_belong() {
    let workspace = Workspace::load().expect("cargo metadata");
    let wrong: Vec<String> = shipped_edges(&workspace)
        .into_iter()
        .filter_map(|(from, to, _)| {
            let (_, allowed) = CONFINED.iter().find(|(confined, _)| *confined == to)?;
            (!allowed.contains(&from.as_str())).then(|| format!("{from}: {to} belongs only in {}", allowed.join(", ")))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn pure_crates_and_the_content_helper_do_no_io() {
    let workspace = Workspace::load().expect("cargo metadata");
    let wrong: Vec<String> = shipped_edges(&workspace)
        .into_iter()
        .filter(|(from, to, member)| {
            let pure = PURE.contains(&from.as_str());
            let helper = from == HELPER;
            ((pure || helper) && IO.contains(&to.as_str()))
                || (*member && pure && !PURE_MAY_USE.contains(&to.as_str()))
                || (*member && helper && !HELPER_MAY_USE.contains(&to.as_str()))
        })
        .map(|(from, to, _)| format!("{from} -> {to}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "pure crates and the content helper may not use: {wrong:#?}"
    );
}

#[test]
fn only_the_root_and_testkit_wire_http() {
    let workspace = Workspace::load().expect("cargo metadata");
    let wrong: Vec<String> = shipped_edges(&workspace)
        .into_iter()
        .filter(|(from, to, _)| to == "wordperch-http" && !HTTP_WIRED_BY.contains(&from.as_str()))
        .map(|(from, _, _)| from)
        .collect();
    assert!(
        wrong.is_empty(),
        "only the composition root wires the HTTP adapter: {wrong:#?}"
    );
}

#[test]
fn the_conformance_suite_only_speaks_http() {
    let workspace = Workspace::load().expect("cargo metadata");
    let wrong: Vec<String> = shipped_edges(&workspace)
        .into_iter()
        .filter(|(from, to, member)| from == CONFORMANCE && *member && !CONFORMANCE_MAY_USE.contains(&to.as_str()))
        .map(|(_, to, _)| to)
        .collect();
    assert!(wrong.is_empty(), "the conformance suite may not use: {wrong:#?}");
}
