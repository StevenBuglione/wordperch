use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};
use serde_json::Value;

type Counts = BTreeMap<String, BTreeMap<String, u64>>;

pub(crate) fn run() -> anyhow::Result<()> {
    let root = crate::contract::root();
    let mut counts = Counts::new();
    for manifest in ["Cargo.toml", "plugins/Cargo.toml"] {
        collect(&root, manifest, &mut counts)?;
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

fn collect(root: &std::path::Path, manifest: &str, counts: &mut Counts) -> anyhow::Result<()> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--message-format",
            "json",
            "--manifest-path",
        ])
        .arg(root.join(manifest))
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
        if seen.insert(key) {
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
