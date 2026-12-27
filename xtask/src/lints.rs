use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};
use serde_json::Value;

type Counts = BTreeMap<String, BTreeMap<String, u64>>;

const RUNS: [(&str, &[&str]); 3] = [
    ("Cargo.toml", &["--all-targets"]),
    ("plugins/Cargo.toml", &["--all-targets"]),
    (
        "plugins/Cargo.toml",
        &[
            "--lib",
            "--exclude",
            "wordperch-plugin-cli",
            "--target",
            "wasm32-wasip2",
        ],
    ),
];

pub(crate) fn run() -> anyhow::Result<()> {
    let root = crate::contract::root();
    let mut counts = Counts::new();
    for (manifest, targets) in RUNS {
        collect(&root, manifest, targets, &mut counts)?;
    }
    let found: u64 = counts.values().flat_map(BTreeMap::values).sum();
    if found > 0 {
        for (package, lints) in &counts {
            for (lint, count) in lints {
                writeln!(std::io::stderr(), "lints: {package}: {lint}: {count}")?;
            }
        }
        bail!("{found} lint findings: fix them, or silence one with #[expect(lint, reason = \"...\")]");
    }
    writeln!(std::io::stderr(), "lints: no findings")?;
    Ok(())
}

fn collect(root: &std::path::Path, manifest: &str, targets: &[&str], counts: &mut Counts) -> anyhow::Result<()> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args([
            "clippy",
            "--workspace",
            "--locked",
            "--message-format",
            "json",
            "--manifest-path",
        ])
        .arg(root.join(manifest))
        .args(targets)
        .stderr(Stdio::inherit())
        .output()
        .context("running cargo clippy")?;
    let mut seen = BTreeSet::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if message.get("reason").and_then(Value::as_str) != Some("compiler-message") {
            continue;
        }
        let Some(diagnostic) = message.get("message") else {
            continue;
        };
        let Some(code) = diagnostic.pointer("/code/code").and_then(Value::as_str) else {
            continue;
        };
        if !matches!(
            diagnostic.get("level").and_then(Value::as_str),
            Some("warning" | "error")
        ) {
            continue;
        }
        let Some(span) = diagnostic.get("spans").and_then(Value::as_array).and_then(|s| {
            s.iter()
                .find(|s| s.get("is_primary").and_then(Value::as_bool) == Some(true))
        }) else {
            continue;
        };
        let file = span
            .get("file_name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if file.starts_with('/') || file.contains("workspace-hack") {
            continue;
        }
        let package = package_of(&file);
        let key = (
            code.to_owned(),
            file,
            span.get("line_start").and_then(Value::as_u64),
            span.get("column_start").and_then(Value::as_u64),
        );
        let place = format!("{}:{}: {code}", key.1, key.2.unwrap_or_default());
        if seen.insert(key) {
            writeln!(std::io::stderr(), "lints: {place}")?;
            *counts.entry(package).or_default().entry(code.to_owned()).or_default() += 1;
        }
    }
    if !output.status.success() {
        bail!("cargo clippy failed in {manifest}");
    }
    Ok(())
}

fn package_of(file: &str) -> String {
    let parts: Vec<&str> = file.split('/').collect();
    match parts.as_slice() {
        ["crates" | "plugins", name, ..] => (*name).to_owned(),
        [first, ..] => (*first).to_owned(),
        [] => String::new(),
    }
}
