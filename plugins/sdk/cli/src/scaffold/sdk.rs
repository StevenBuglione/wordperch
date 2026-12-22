use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::Kind;

const CORE: &str = "wordperch-plugin";

fn is_crate(folder: &Path, name: &str) -> bool {
    let manifest = fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
    let after = manifest.lines().skip_while(|line| line.trim() != "[package]").skip(1);
    let mut package = after.take_while(|line| !line.trim_start().starts_with('['));
    package.any(|line| line.trim() == format!("name = \"{name}\""))
}

fn folder_of(from: &Path, name: &str) -> Result<PathBuf, String> {
    let children = fs::read_dir(from).map_err(|error| format!("--sdk {}: {error}", from.display()))?;
    let mut folders: Vec<PathBuf> = children.filter_map(|entry| Some(entry.ok()?.path())).collect();
    folders.push(from.to_path_buf());
    let found = folders.iter().find(|folder| is_crate(folder, name));
    let found = found.ok_or_else(|| {
        format!(
            "--sdk {}: the {name} crate isn't there. Name the folder that holds the SDK crates, such as plugins/sdk in \
             a WordPerch checkout.",
            from.display()
        )
    })?;
    found
        .canonicalize()
        .map_err(|error| format!("{}: {error}", found.display()))
}

pub(super) fn patch(kind: &Kind, from: &str) -> Result<String, String> {
    let mut crates = vec![CORE];
    if kind.sdk != CORE {
        crates.push(&kind.sdk);
    }
    let remote = from.contains("://") || from.starts_with("git@");
    let mut text =
        String::from("\n# Where the SDK comes from. Remove this once you use it from crates.io.\n[patch.crates-io]\n");
    for name in crates {
        let (key, place) = if remote {
            ("git", from.to_owned())
        } else {
            ("path", folder_of(Path::new(from), name)?.display().to_string())
        };
        let _ = writeln!(text, "{name} = {{ {key} = {} }}", Value::from(place));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_is_known_by_its_package_not_by_a_program_it_builds() {
        let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let command = fs::read_to_string(sdk.join("cli/Cargo.toml")).expect("the command's manifest");
        assert!(command.contains("\nname = \"wordperch-plugin\""), "{command}");
        assert!(!is_crate(&sdk.join("cli"), CORE));
        assert!(is_crate(&sdk.join("cli"), "wordperch-plugin-cli"));
        assert!(is_crate(&sdk.join("rust"), CORE));
    }
}
