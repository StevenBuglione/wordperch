use std::path::PathBuf;

use serde_json::Value;

const FILE: &str = "containers/policy.json";
const SYSTEM: [&str; 2] = ["/etc", "/usr/share"];

pub const MISSING: &str =
    "Podman has no policy.json, the file that says which images it may use, so it can't build the sandbox";
pub const WRITE: &str = r#"mkdir -p ~/.config/containers && echo '{"default":[{"type":"insecureAcceptAnything"}]}' > ~/.config/containers/policy.json"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageRules {
    Present(PathBuf),
    Unusable(PathBuf),
    Missing,
}

pub fn places(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let home = env("HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    home.map(|home| home.join(".config"))
        .into_iter()
        .chain(SYSTEM.map(PathBuf::from))
        .map(|folder| folder.join(FILE))
        .collect()
}

pub fn look(places: &[PathBuf]) -> ImageRules {
    let Some(found) = places.iter().find(|path| path.exists()) else {
        return ImageRules::Missing;
    };
    let rules = std::fs::read(found)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let usable = rules
        .as_ref()
        .and_then(|rules| rules.get("default"))
        .and_then(Value::as_array)
        .is_some_and(|rules| !rules.is_empty());
    if usable {
        ImageRules::Present(found.clone())
    } else {
        ImageRules::Unusable(found.clone())
    }
}
