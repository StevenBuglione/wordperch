use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;
use wasmtime::Engine;
use wasmtime::component::Component;
use wordperch_contract::types::PluginStatus;

use super::providers::PIN;
use super::status::{Standing, blocker};
use crate::harness::{Bounds, Refusal, Translator};
use crate::library_provider::WasmLibraryProvider;
use crate::manifest::{
    BACKGROUND_MUSIC, BACKUP_STORAGE, DRAFT, DRAFTS, FACTS, Manifest, MusicSpec, READING_ALOUD, VIDEO, VideoSpec,
};
use crate::reviewed::may_use_drafts;
use crate::state::Record;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_MANIFEST: usize = 64 * 1024;
pub const SECTION: &str = "wordperch-plugin";

const COMPONENT: &[u8] = b"\0asm\x0d\0\x01\0";
const MODULE: &[u8] = b"\0asm\x01\0\0\0";
const VERSION: &str = "@2.0.0";
pub const IMPORTS: &[&str] = &[
    "types",
    "log",
    "clock",
    "settings",
    "storage",
    "reader-storage",
    "http",
    "library",
    "service",
    "media",
    "music-types",
    "records",
    "folders",
    "audio-files",
    "storage-service",
    "fact-types",
];
pub const EXPORTS: &[&str] = &[
    "plugin",
    "endpoints",
    "views",
    "hooks",
    "metadata",
    "assistants",
    "schedules",
];
const DRAFT_VERSION: &str = "@0.1.0";
const DRAFT_TYPES: &str = "video-types";
const SPEECH: &str = "speech";
pub(super) const SPEECH_TIMES: &str = "speech-times";
pub const TESTING: &str = "wordperch:plugin/testing@2.0.0";

pub use wordperch_plugins_api::host::InvalidPlugin;

fn invalid(reason: impl Into<String>) -> InvalidPlugin {
    InvalidPlugin(reason.into())
}

#[derive(Clone)]
pub struct Package {
    pub manifest: Manifest,
    pub sha256: String,
    component: Component,
    unconnected: Arc<OnceCell<WasmLibraryProvider>>,
}

impl Package {
    pub(crate) fn provider(&self) -> bool {
        self.manifest.permissions.iter().any(|p| p == crate::manifest::PROVIDE)
    }

    pub(crate) fn pinned(&self) -> bool {
        self.provider() || self.manifest.harness.is_some()
    }

    pub(super) fn obstacle(&self, record: Option<&Record>, standing: &Standing) -> Option<PluginStatus> {
        let pinned = record.and_then(|record| record.setting(PIN)) == Some(self.sha256.as_str());
        if self.pinned() && !pinned {
            return Some(PluginStatus::AwaitingApproval);
        }
        blocker(self, record, standing)
    }

    pub(super) async fn library(&self, engine: &Engine) -> Option<&WasmLibraryProvider> {
        let first = async || {
            let unconnected = WasmLibraryProvider::unconnected(engine.clone(), &self.component);
            Box::pin(unconnected).await.ok_or(())
        };
        self.unconnected.get_or_try_init(first).await.ok()
    }

    pub(super) fn trial(&self, engine: &Engine) -> Result<Translator, Refusal> {
        Translator::of(engine.clone(), &self.component, Bounds::default())
    }
}

pub(super) struct Approved {
    package: Package,
    record: Record,
}

impl Approved {
    pub(super) fn of(package: Package, record: Option<Record>, standing: &Standing) -> Result<Self, PluginStatus> {
        if let Some(status) = package.obstacle(record.as_ref(), standing) {
            return Err(status);
        }
        let record = record.ok_or(PluginStatus::AwaitingApproval)?;
        Ok(Self { package, record })
    }

    pub(super) const fn package(&self) -> &Package {
        &self.package
    }

    pub(super) const fn manifest(&self) -> &Manifest {
        &self.package.manifest
    }

    pub(super) const fn record(&self) -> &Record {
        &self.record
    }

    pub(super) const fn component(&self) -> &Component {
        &self.package.component
    }

    pub(super) fn translator(&self, engine: &Engine) -> Result<Translator, Refusal> {
        self.package.trial(engine)
    }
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

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            use std::fmt::Write;
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

pub fn manifest(bytes: &[u8]) -> Result<Manifest, InvalidPlugin> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid("The plugin is larger than 64 MiB."));
    }
    if bytes.starts_with(MODULE) {
        return Err(invalid("This is a WebAssembly module, not a component."));
    }
    let Some(body) = bytes.strip_prefix(COMPONENT) else {
        return Err(invalid("The file is not a WebAssembly component."));
    };
    let sections = custom_sections(body).ok_or_else(|| invalid("The file is not a WebAssembly component."))?;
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

pub(crate) fn candidate(bytes: &[u8]) -> Option<Translator> {
    let engine = crate::engine::ticking().ok()?;
    let package = read(&engine, bytes, false).ok()?;
    Translator::of(engine, &package.component, Bounds::default()).ok()
}

pub(super) fn read(engine: &Engine, bytes: &[u8], testing: bool) -> Result<Package, InvalidPlugin> {
    let manifest = manifest(bytes)?;
    let sha256 = sha256(bytes);
    if DRAFTS.iter().any(|(contract, _)| manifest.provides(contract)) && !testing && !may_use_drafts(&sha256) {
        return Err(invalid(
            "The plugin uses an interface that isn't ready for other plugins yet.",
        ));
    }
    let component = Component::new(engine, bytes).map_err(|error| {
        let first = error.to_string();
        invalid(format!(
            "The component is not valid: {}",
            first.lines().next().unwrap_or("")
        ))
    })?;
    if manifest.harness.is_some() || manifest.voice.is_some() {
        Translator::of(engine.clone(), &component, Bounds::default())
            .map_err(|refusal| invalid(format!("The component is {refusal}.")))?;
    } else if manifest.permissions.iter().any(|p| p == crate::manifest::PROVIDE) {
        if !manifest.settings.is_empty()
            || manifest
                .permissions
                .iter()
                .any(|p| !matches!(p.as_str(), crate::manifest::PROVIDE | crate::manifest::MODIFY))
            || !WasmLibraryProvider::supported(engine, &component)
        {
            return Err(invalid(
                "Library providers require the library-plugin interface and only library permissions.",
            ));
        }
    } else {
        if manifest.permissions.iter().any(|p| p == crate::manifest::MODIFY) {
            return Err(invalid("Library writes need a provider."));
        }
        check_interfaces(engine, &component, &manifest, testing)?;
        check_provided(engine, &component, &manifest)?;
    }
    Ok(Package {
        manifest,
        sha256,
        component,
        unconnected: Arc::default(),
    })
}

fn check_interfaces(
    engine: &Engine,
    component: &Component,
    manifest: &Manifest,
    testing: bool,
) -> Result<(), InvalidPlugin> {
    let ty = component.component_type();
    let draft = manifest.provides(VIDEO).then(|| named(DRAFT_TYPES, true));
    for (name, _) in ty.imports(engine) {
        let allowed = name
            .strip_prefix("wordperch:plugin/")
            .and_then(|rest| rest.strip_suffix(VERSION))
            .is_some_and(|interface| IMPORTS.contains(&interface))
            || (testing && name == TESTING)
            || draft.as_deref() == Some(name);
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

fn named(interface: &str, draft: bool) -> String {
    if draft {
        format!("{DRAFT}/{interface}{DRAFT_VERSION}")
    } else {
        format!("wordperch:plugin/{interface}{VERSION}")
    }
}

pub(super) fn exports(engine: &Engine, component: &Component, interface: &str) -> bool {
    exported(engine, component, &named(interface, false))
}

fn exported(engine: &Engine, component: &Component, export: &str) -> bool {
    component
        .component_type()
        .exports(engine)
        .any(|(name, _)| name == export)
}

fn check_provided(engine: &Engine, component: &Component, manifest: &Manifest) -> Result<(), InvalidPlugin> {
    for one in &manifest.provides {
        let interfaces = match one.contract.as_str() {
            READING_ALOUD => vec![SPEECH],
            BACKUP_STORAGE => vec![BACKUP_STORAGE],
            FACTS => vec![FACTS],
            BACKGROUND_MUSIC => manifest.music.iter().flat_map(MusicSpec::interfaces).collect(),
            VIDEO => manifest.video.iter().flat_map(VideoSpec::interfaces).collect(),
            other => {
                return Err(invalid(format!(
                    "This server can't use '{other}' from this kind of plugin yet."
                )));
            }
        };
        for interface in interfaces {
            let export = named(interface, one.contract == VIDEO);
            if !exported(engine, component, &export) {
                return Err(invalid(format!(
                    "The manifest provides '{}', but the plugin does not export {export}.",
                    one.contract
                )));
            }
        }
    }
    Ok(())
}

type Section<'a> = (usize, &'a [u8], &'a [u8]);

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

fn leb128(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let mut value: u32 = 0;
    for (index, byte) in bytes.iter().take(5).enumerate() {
        value |= u32::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return bytes.get(index + 1..).map(|rest| (value, rest));
        }
    }
    None
}

pub fn with_manifest(bytes: &[u8], manifest: &str) -> Vec<u8> {
    let body = bytes.get(COMPONENT.len()..).unwrap_or_default();
    let end = custom_sections(body)
        .and_then(|sections| sections.into_iter().find(|(_, name, _)| *name == SECTION.as_bytes()))
        .map_or(bytes.len(), |(start, _, _)| COMPONENT.len() + start);
    let mut payload = encode(SECTION.len());
    payload.extend_from_slice(SECTION.as_bytes());
    payload.extend_from_slice(manifest.as_bytes());
    let mut out = bytes.get(..end).unwrap_or(bytes).to_vec();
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

    #[test]
    fn nothing_a_plugin_can_import_or_ask_for_reads_the_servers_records() {
        assert_eq!(
            IMPORTS,
            [
                "types",
                "log",
                "clock",
                "settings",
                "storage",
                "reader-storage",
                "http",
                "library",
                "service",
                "media",
                "music-types",
                "records",
                "folders",
                "audio-files",
                "storage-service",
                "fact-types",
            ],
            "a new import must not read the server's diagnostics"
        );
        for asked in [
            "diagnostics",
            "diagnostics:read",
            "telemetry:read",
            "logs:read",
            "admin",
            "events:problem",
        ] {
            assert!(!crate::manifest::known_permission(asked), "{asked}");
        }
    }
}
