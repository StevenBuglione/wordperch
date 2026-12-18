//! No AI agent program can start outside the sandbox (#154; Kotlin's `NoHostProcessTest`, #268). The workspace's
//! shipped sources hold no process launcher except the two that start fixed WordPerch programs: the Kotlin child
//! (`wordperch-server/src/kotlin.rs`) and the content helper (`wordperch-content/src/helper.rs`). `wordperch-agents`
//! holds none: it runs every program as a container through the engine's API, whose gate refuses a weakened sandbox.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

/// What starts a host process: the standard and Tokio launchers, their Unix extensions and the raw system calls.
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

/// The only files that may start a process, each a fixed WordPerch program and never an agent.
const ALLOWED: &[&str] = &[
    "crates/wordperch-server/src/kotlin.rs",
    "crates/wordperch-content/src/helper.rs",
];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, found)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

pub(crate) fn check() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("the workspace root")?;
    let mut files = Vec::new();
    for krate in std::fs::read_dir(root.join("crates"))? {
        let src = krate?.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files)?;
        }
    }
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let names: Vec<String> = files.iter().map(|f| relative(f)).collect();
    // The scan must see the shipped sources, the agent runtime among them, or it proves nothing.
    for expected in [
        "crates/wordperch-agents/src/runtime.rs",
        "crates/wordperch-agents/src/engine.rs",
    ] {
        if !names.iter().any(|n| n == expected) {
            bail!("no-host-process: {expected} was not scanned");
        }
    }
    let mut offenders = Vec::new();
    for (file, name) in files.iter().zip(&names) {
        let text = std::fs::read_to_string(file)?;
        if let Some(launcher) = LAUNCHERS.iter().find(|l| text.contains(*l))
            && !ALLOWED.contains(&name.as_str())
        {
            offenders.push(format!("{name} ({launcher})"));
        }
    }
    if offenders.is_empty() {
        eprintln!(
            "no-host-process: {} source files start no host process outside the allowed two",
            files.len()
        );
        return Ok(());
    }
    for offender in &offenders {
        eprintln!("no-host-process: a host process launcher in {offender}");
    }
    bail!("{} source files may start a host process", offenders.len())
}
