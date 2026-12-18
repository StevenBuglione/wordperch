//! A plugin package: one WebAssembly component with its manifest in a top-level `wordperch-plugin` custom section,
//! read and checked without running any of its code (Kotlin's `PluginArchive`).
//!
//! The checks, in order: the size (64 MiB), the component preamble, exactly one manifest section of at most 64 KiB, the
//! manifest's [`problems`](crate::manifest::Manifest::problems), compiling the component, imports only from the
//! `wordperch-plugin` world (the test-only `testing` import only when the host was built for tests), and all seven
//! exports. Every refusal is an [`InvalidPlugin`] with a reason the owner can act on.

use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

use crate::engine;
use crate::manifest::Manifest;

/// A package is at most 64 MiB.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The manifest section is at most 64 KiB.
pub const MAX_MANIFEST: usize = 64 * 1024;
/// The custom section that holds `plugin.json`.
pub const SECTION: &str = "wordperch-plugin";

const COMPONENT: &[u8] = b"\0asm\x0d\0\x01\0";
const MODULE: &[u8] = b"\0asm\x01\0\0\0";
const VERSION: &str = "@2.0.0";
/// The imports a package may use: the `wordperch-plugin` world's.
pub const IMPORTS: &[&str] = &[
    "types",
    "log",
    "clock",
    "settings",
    "storage",
    "reader-storage",
    "http",
    "library",
];
/// The exports a package must offer: every one of the world's.
pub const EXPORTS: &[&str] = &[
    "plugin",
    "endpoints",
    "views",
    "hooks",
    "metadata",
    "assistants",
    "schedules",
];
/// The import only the server's own test fixtures may use.
pub const TESTING: &str = "wordperch:plugin/testing@2.0.0";

/// Why a file is not a plugin this host can run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidPlugin(pub String);

fn invalid(reason: impl Into<String>) -> InvalidPlugin {
    InvalidPlugin(reason.into())
}

/// A checked package: its manifest, the digest of its bytes and the compiled component.
#[derive(Clone)]
pub struct Package {
    pub manifest: Manifest,
    /// Lowercase hex SHA-256 of the whole file, which is what a registry signs.
    pub sha256: String,
    pub component: Component,
}

impl std::fmt::Debug for Package {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Package")
            .field("id", &self.manifest.id)
            .field("version", &self.manifest.version)
            .field("sha256", &self.sha256)
            .finish_non_exhaustive()
    }
}

/// Lowercase hex SHA-256.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            use std::fmt::Write;
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Reads the manifest without compiling anything: the size, preamble, section and manifest checks.
pub fn manifest(bytes: &[u8]) -> Result<Manifest, InvalidPlugin> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid("The plugin is larger than 64 MiB."));
    }
    if bytes.starts_with(MODULE) {
        return Err(invalid("This is a WebAssembly module, not a component."));
    }
    if !bytes.starts_with(COMPONENT) {
        return Err(invalid("The file is not a WebAssembly component."));
    }
    let sections = custom_sections(&bytes[COMPONENT.len()..])
        .ok_or_else(|| invalid("The file is not a WebAssembly component."))?;
    let mut found = sections.into_iter().filter(|(_, name, _)| *name == SECTION.as_bytes());
    let (Some((_, _, body)), None) = (found.next(), found.next()) else {
        return Err(invalid(
            "The component needs exactly one wordperch-plugin section holding its manifest.",
        ));
    };
    if body.len() > MAX_MANIFEST {
        return Err(invalid("The manifest is larger than 64 KiB."));
    }
    let manifest: Manifest = serde_json::from_slice(body)
        .map_err(|_| invalid("The wordperch-plugin section is not a readable plugin manifest."))?;
    let problems = manifest.problems();
    if !problems.is_empty() {
        return Err(invalid(problems.join("; ")));
    }
    Ok(manifest)
}

/// Reads, compiles and checks a package. `testing` lets the server's own fixtures import [`TESTING`].
pub fn read(engine: &Engine, bytes: &[u8], testing: bool) -> Result<Package, InvalidPlugin> {
    let manifest = manifest(bytes)?;
    let component = engine::compile(engine, bytes).map_err(|error| {
        let first = error.to_string();
        invalid(format!(
            "The component is not valid: {}",
            first.lines().next().unwrap_or("")
        ))
    })?;
    check_interfaces(engine, &component, testing)?;
    Ok(Package {
        manifest,
        sha256: sha256(bytes),
        component,
    })
}

fn check_interfaces(engine: &Engine, component: &Component, testing: bool) -> Result<(), InvalidPlugin> {
    let ty = component.component_type();
    for (name, _) in ty.imports(engine) {
        let allowed = name
            .strip_prefix("wordperch:plugin/")
            .and_then(|rest| rest.strip_suffix(VERSION))
            .is_some_and(|interface| IMPORTS.contains(&interface))
            || (testing && name == TESTING);
        if !allowed {
            return Err(invalid(format!(
                "The plugin imports {name}, which is not part of the WordPerch plugin API."
            )));
        }
    }
    let exports: Vec<&str> = ty.exports(engine).map(|(name, _)| name).collect();
    for export in EXPORTS {
        let name = format!("wordperch:plugin/{export}{VERSION}");
        if !exports.contains(&name.as_str()) {
            return Err(invalid(format!("The plugin does not export {name}.")));
        }
    }
    Ok(())
}

/// A custom section's offset, name and body.
type Section<'a> = (usize, &'a [u8], &'a [u8]);

/// Every top-level custom section's offset in `rest`, name and body, or `None` when the sections don't parse.
fn custom_sections(mut rest: &[u8]) -> Option<Vec<Section<'_>>> {
    let total = rest.len();
    let mut out = Vec::new();
    while let Some((&id, after)) = rest.split_first() {
        let start = total - rest.len();
        let (size, after) = leb128(after)?;
        let size = usize::try_from(size).ok()?;
        if after.len() < size {
            return None;
        }
        let (section, next) = after.split_at(size);
        if id == 0 {
            let (length, body) = leb128(section)?;
            let length = usize::try_from(length).ok()?;
            if body.len() < length {
                return None;
            }
            let (name, body) = body.split_at(length);
            out.push((start, name, body));
        }
        rest = next;
    }
    Some(out)
}

/// An unsigned LEB128 `u32` and the bytes after it.
fn leb128(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let mut value: u32 = 0;
    for (index, byte) in bytes.iter().take(5).enumerate() {
        value |= u32::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return Some((value, &bytes[index + 1..]));
        }
    }
    None
}

/// A component with its manifest section replaced by `manifest` (or added, when it has none): for tests that need
/// another version or id of the same code. A replaced section must be the last, as `plugins/fixtures/build` writes it.
pub fn with_manifest(bytes: &[u8], manifest: &str) -> Vec<u8> {
    let body = &bytes[COMPONENT.len().min(bytes.len())..];
    let end = custom_sections(body)
        .and_then(|sections| sections.into_iter().find(|(_, name, _)| *name == SECTION.as_bytes()))
        .map_or(bytes.len(), |(start, _, _)| COMPONENT.len() + start);
    let mut payload = encode(SECTION.len());
    payload.extend_from_slice(SECTION.as_bytes());
    payload.extend_from_slice(manifest.as_bytes());
    let mut out = bytes[..end].to_vec();
    out.push(0);
    out.extend(encode(payload.len()));
    out.extend(payload);
    out
}

fn encode(mut value: usize) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let byte = u8::try_from(value & 0x7f).unwrap_or(0);
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_that_are_not_components_are_refused_with_a_reason() {
        let reason = |bytes: &[u8]| manifest(bytes).map(|_| ()).unwrap_err().0;
        assert_eq!(reason(b"PK\x03\x04jar"), "The file is not a WebAssembly component.");
        assert_eq!(
            reason(b"\0asm\x01\0\0\0"),
            "This is a WebAssembly module, not a component."
        );
        assert_eq!(
            reason(COMPONENT),
            "The component needs exactly one wordperch-plugin section holding its manifest."
        );
        let broken = with_manifest(COMPONENT, "{not json");
        assert_eq!(
            reason(&broken),
            "The wordperch-plugin section is not a readable plugin manifest."
        );
        let old = with_manifest(COMPONENT, r#"{"id":"ab","name":"n","version":"1.0.0","api":1}"#);
        assert_eq!(reason(&old), "built for plugin API 1; this server provides 2");
        let mut twice = with_manifest(COMPONENT, r#"{"id":"ab","name":"n","version":"1.0.0","api":2}"#);
        twice.extend_from_slice(&twice.clone()[COMPONENT.len()..]);
        assert_eq!(
            reason(&twice),
            "The component needs exactly one wordperch-plugin section holding its manifest."
        );
        let mut truncated = with_manifest(COMPONENT, r#"{"id":"ab"}"#);
        truncated.pop();
        assert_eq!(reason(&truncated), "The file is not a WebAssembly component.");
        assert_eq!(reason(&vec![0; MAX_BYTES + 1]), "The plugin is larger than 64 MiB.");
    }

    #[test]
    fn a_manifest_section_is_replaced_in_place() {
        let first = with_manifest(COMPONENT, r#"{"id":"ab","name":"n","version":"1.0.0","api":2}"#);
        let second = with_manifest(&first, r#"{"id":"ab","name":"n","version":"2.0.0","api":2}"#);
        assert_eq!(manifest(&second).map(|m| m.version), Ok("2.0.0".to_owned()));
        assert_eq!(custom_sections(&second[COMPONENT.len()..]).map(|s| s.len()), Some(1));
        let big = format!(
            r#"{{"id":"ab","name":"n","version":"1.0.0","api":2,"description":"{}"}}"#,
            "x".repeat(MAX_MANIFEST)
        );
        assert_eq!(
            manifest(&with_manifest(COMPONENT, &big)).map(|_| ()),
            Err(invalid("The manifest is larger than 64 KiB."))
        );
    }
}
