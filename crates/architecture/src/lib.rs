use std::path::{Path, PathBuf};

use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, Package};
use serde_json::Value;

pub mod modules;

pub const LAYERS: [&str; 6] = ["platform", "api", "domain", "adapter", "root", "tooling"];

pub const BANNED: [(&str, &str); 4] = [
    ("async-trait", "boxes every call: return impl Future + Send"),
    ("lazy_static", "use std::sync::LazyLock"),
    ("once_cell", "use std::sync::OnceLock or LazyLock"),
    ("openssl", "the workspace uses rustls"),
];

pub const MAX_LINES: usize = 600;

#[derive(Debug)]
pub struct Workspace {
    pub root: PathBuf,
    pub metadata: Metadata,
}

impl Workspace {
    pub fn load() -> Result<Self, cargo_metadata::Error> {
        Self::at("Cargo.toml")
    }

    pub fn load_plugins() -> Result<Self, cargo_metadata::Error> {
        Self::at("plugins/Cargo.toml")
    }

    fn at(manifest: &str) -> Result<Self, cargo_metadata::Error> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let metadata = MetadataCommand::new()
            .manifest_path(root.join(manifest))
            .no_deps()
            .exec()?;
        Ok(Self { root, metadata })
    }

    pub fn members(&self) -> impl Iterator<Item = &Package> {
        self.metadata.workspace_packages().into_iter()
    }

    pub fn layer(&self, package: &str) -> Option<String> {
        self.members()
            .find(|p| p.name.as_str() == package)
            .and_then(|p| p.metadata.pointer("/wordperch/layer"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }
}

pub fn may_depend(from: &str, to: &str) -> bool {
    match from {
        "platform" => to == "platform",
        "api" => matches!(to, "api" | "platform"),
        "domain" | "adapter" => matches!(to, "api" | "platform"),
        "root" | "tooling" => to != "root",
        _ => false,
    }
}

pub fn may_dev_depend(from: &str, to: &str) -> bool {
    may_depend(from, to)
        || (to == "tooling" && from != "platform")
        || from == "tooling"
        || (from == "adapter" && to == "domain")
}

pub fn kind_name(kind: DependencyKind) -> &'static str {
    match kind {
        DependencyKind::Development => "dev",
        DependencyKind::Build => "build",
        DependencyKind::Normal | DependencyKind::Unknown => "normal",
    }
}

pub fn tracked_rust_files(root: &Path) -> Vec<PathBuf> {
    let output = std::process::Command::new("git")
        .args(["ls-files", "-z", "--", "*.rs"])
        .current_dir(root)
        .output();
    let Some(output) = output.ok().filter(|o| o.status.success()) else {
        let mut found = Vec::new();
        walk(root, root, &mut found);
        found.sort();
        return found;
    };
    output
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(String::from_utf8_lossy(p).into_owned()))
        .filter(|p| root.join(p).exists())
        .collect()
}

const SKIPPED: [&str; 4] = ["target", "build", "node_modules", "generated"];

fn walk(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !name.starts_with('.') && !SKIPPED.contains(&name.as_str()) {
                walk(root, &path, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && let Ok(relative) = path.strip_prefix(root)
        {
            found.push(relative.to_path_buf());
        }
    }
}
