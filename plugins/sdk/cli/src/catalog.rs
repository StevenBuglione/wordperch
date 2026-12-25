use serde_json::{Value, json};

use crate::package::inspect;

pub const MEDIA_TYPE: &str = "application/vnd.wordperch.plugin.catalog.v1+json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub repository: String,
    pub digest: String,
    pub file: String,
}

impl Listed {
    pub fn read(text: &str) -> Result<Self, String> {
        let wrong = || format!("{text}: write <repository>@sha256:<digest>=<package.wasm>");
        let (published, file) = text.split_once('=').ok_or_else(wrong)?;
        let (repository, digest) = published.split_once('@').ok_or_else(wrong)?;
        let hex = digest.strip_prefix("sha256:").ok_or_else(wrong)?;
        let lowercase_hex = hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if repository.is_empty() || file.is_empty() || !lowercase_hex {
            return Err(wrong());
        }
        let first = repository.split('/').next().unwrap_or_default();
        if first.contains(['.', ':']) {
            return Err(format!(
                "{text}: leave out the registry's host; packages live on the catalog's own registry"
            ));
        }
        Ok(Self {
            repository: repository.to_owned(),
            digest: digest.to_owned(),
            file: file.to_owned(),
        })
    }

    pub fn entry(&self, package: &[u8]) -> Result<Value, Vec<String>> {
        self.entry_with_publisher(package, None)
    }

    pub fn entry_with_publisher(&self, package: &[u8], fallback: Option<&str>) -> Result<Value, Vec<String>> {
        let found = inspect(package, false);
        let Some(manifest) = found.manifest.filter(|_| found.report.problems.is_empty()) else {
            return Err(found.report.problems);
        };
        let publisher = if manifest.author.trim().is_empty() {
            fallback.unwrap_or_default().trim()
        } else {
            &manifest.author
        };
        if publisher.is_empty() {
            return Err(vec![
                "plugin.json: a listed plugin names its author; owners see it as the publisher".to_owned(),
            ]);
        }
        Ok(json!({
            "id": manifest.id,
            "name": manifest.name,
            "version": manifest.version,
            "description": manifest.description,
            "publisher": publisher,
            "pluginApi": {"min": format!("{}.{}", manifest.api, manifest.api_minor)},
            "permissions": manifest.permissions,
            "package": {"repository": self.repository, "digest": self.digest, "size": package.len()},
        }))
    }
}

pub fn document(name: &str, entries: &[Value]) -> String {
    format!("{:#}\n", json!({"name": name, "plugins": entries}))
}
