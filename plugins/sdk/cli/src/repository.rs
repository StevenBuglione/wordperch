use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wordperch_plugin::manifest;

use crate::package::sha256;

pub const FILE: &str = "repository.json";
const CONFIG: &str = r#"[patch.crates-io]
wordperch-plugin = { path = "../sdk/rust" }
wordperch-plugin-library = { path = "../sdk/library" }
wordperch-harness = { path = "../sdk/harness" }
"#;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Repository {
    format: u32,
    id: String,
    publisher: String,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn pin(bundle: &Path) -> Result<String, String> {
    let index = read(&bundle.join("SHA256SUMS"))?;
    let version = read(&bundle.join("sdk.toml"))?;
    let api = format!("api = \"{}.{}\"", manifest::API_MAJOR, manifest::API_MINOR);
    if !version.lines().any(|line| line == api) || !index.contains("  ./sdk/cli/Cargo.toml\n") {
        return Err("Initialize from the root of an extracted, verified SDK of the current API.".into());
    }
    Ok(format!("{version}index_sha256 = \"{}\"\n", sha256(index.as_bytes())))
}

pub fn init(bundle: &Path, name: &str) -> Result<(), String> {
    if !manifest::id(name) {
        return Err("Choose a plugin-style identifier for the repository.".into());
    }
    let config = Repository {
        format: 1,
        id: name.to_owned(),
        publisher: name.to_owned(),
    };
    let lock = pin(bundle)?;
    let json = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
    let root = bundle.join(name);
    let create = || -> std::io::Result<()> {
        fs::create_dir(&root)?;
        for folder in [".cargo", "plugins", "channels", "policy"] {
            fs::create_dir(root.join(folder))?;
        }
        fs::write(root.join(FILE), json)?;
        fs::write(root.join("sdk.lock"), lock)?;
        fs::write(root.join(".cargo/config.toml"), CONFIG)?;
        fs::write(root.join(".gitignore"), "target/\n*.key\n*.pem\n*.wasm\n")?;
        fs::write(
            root.join("policy/blocked.json"),
            r#"{"format":1,"serial":0,"versions":[],"keys":[],"packages":[]}"#,
        )?;
        for channel in ["stable", "beta", "nightly"] {
            fs::write(root.join(format!("channels/{channel}.lock")), "[]\n")?;
        }
        Ok(())
    };
    create().map_err(|error| format!("{}: {error}", root.display()))
}

pub fn check_pin(root: &Path) -> Result<(), String> {
    if pin(&root.join(".."))? != read(&root.join("sdk.lock"))? {
        return Err("The extracted SDK differs from sdk.lock.".into());
    }
    Ok(())
}

pub fn validate(root: &Path) -> Result<Vec<String>, String> {
    check_pin(root)?;
    let config: Repository = serde_json::from_str(&read(&root.join(FILE))?).map_err(|e| e.to_string())?;
    if config.format != 1 || !manifest::id(&config.id) || config.publisher.trim().is_empty() {
        return Err("Check the repository format, id and publisher.".into());
    }
    let mut ids = Vec::new();
    let problem = |error: std::io::Error| error.to_string();
    for item in fs::read_dir(root.join("plugins")).map_err(problem)? {
        let folder = item.map_err(problem)?;
        if !folder.file_type().map_err(problem)?.is_dir() {
            return Err(format!("Expected a plugin folder at {}.", folder.path().display()));
        }
        let path = folder.path().join("plugin.json");
        let (plugin, report) = manifest::check(&read(&path)?);
        let Some(manifest) = plugin.filter(|_| report.ok()) else {
            return Err(crate::report_text(&path.to_string_lossy(), &report));
        };
        if folder.file_name() != manifest.id.as_str() {
            return Err(format!("Use the plugin id as its folder name at {}.", path.display()));
        }
        ids.push(manifest.id);
    }
    ids.sort();
    Ok(ids)
}
