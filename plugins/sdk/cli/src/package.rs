//! The package (#269): one WebAssembly component of the `wordperch-plugin` world, with its `plugin.json` in one
//! top-level custom section named `wordperch-plugin`. The server reads the manifest, imports and exports without
//! running anything; [`inspect`] makes the same checks so an author sees a refusal before uploading.

use wasmparser::{Chunk, Parser, Payload, Validator};
use wordperch_plugin::manifest::{self, Manifest, Report};

/// The custom section that carries `plugin.json`.
pub const SECTION: &str = "wordperch-plugin";
/// The largest package the server takes.
pub const MAX_PACKAGE: usize = 64 * 1024 * 1024;
/// The largest manifest section.
pub const MAX_MANIFEST: usize = 64 * 1024;
/// The WIT package and version every import and export names.
pub const PACKAGE: &str = "wordperch:plugin";
pub const VERSION: &str = "2.0.0";
/// The interfaces a plugin may import.
pub const IMPORTS: [&str; 8] = [
    "types",
    "log",
    "clock",
    "settings",
    "storage",
    "reader-storage",
    "http",
    "library",
];
/// The interface only the server's test fixtures may import.
pub const FIXTURE_IMPORT: &str = "testing";
/// The interfaces every plugin exports.
pub const EXPORTS: [&str; 7] = [
    "plugin",
    "endpoints",
    "views",
    "hooks",
    "metadata",
    "assistants",
    "schedules",
];

const MODULE: [u8; 8] = *b"\0asm\x01\0\0\0";
const COMPONENT: [u8; 8] = *b"\0asm\x0d\0\x01\0";

fn interface(name: &str) -> String {
    format!("{PACKAGE}/{name}@{VERSION}")
}

/// What [`inspect`] found in a package.
#[derive(Debug, Default)]
pub struct Inspection {
    pub manifest: Option<Manifest>,
    pub report: Report,
    pub imports: Vec<String>,
    pub exports: Vec<String>,
}

/// Checks a package as the server will. `fixture` allows the test-only `testing` import.
pub fn inspect(bytes: &[u8], fixture: bool) -> Inspection {
    let mut found = Inspection::default();
    if let Err(problem) = component(bytes) {
        found.report.problems.push(problem);
        return found;
    }
    let mut sections = Vec::new();
    if let Err(error) = walk(bytes, &mut found, &mut sections) {
        found
            .report
            .problems
            .push(format!("The component can't be read: {error}"));
        return found;
    }
    if let Err(error) = Validator::new().validate_all(bytes) {
        found
            .report
            .problems
            .push(format!("The component is not valid: {error}"));
    }
    manifest_section(&sections, &mut found);
    for name in &found.imports {
        if let Some(problem) = import_problem(name, fixture) {
            found.report.problems.push(problem);
        }
    }
    for name in EXPORTS.map(interface) {
        if !found.exports.contains(&name) {
            found.report.problems.push(format!(
                "The component doesn't export {name}; the wordperch-plugin SDK supplies every export."
            ));
        }
    }
    if let Some(manifest) = &found.manifest {
        let advice = permission_advice(manifest, &found.imports);
        found.report.advice.extend(advice);
    }
    found
}

/// The size and preamble: a component, not a core module or anything else.
fn component(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_PACKAGE {
        return Err("The package is larger than 64 MiB.".into());
    }
    match bytes.get(..8) {
        Some(head) if head == COMPONENT => Ok(()),
        Some(head) if head == MODULE => {
            Err("This is a WebAssembly module, not a component. Pack it with wordperch-plugin pack.".into())
        }
        _ => Err("This is not a WebAssembly component.".into()),
    }
}

/// The top level's imports, exports and manifest sections; nested modules and components are skipped.
fn walk<'a>(bytes: &'a [u8], found: &mut Inspection, sections: &mut Vec<&'a [u8]>) -> wasmparser::Result<()> {
    let mut parser = Parser::new(0);
    let mut offset = 0;
    loop {
        let (consumed, payload) = match parser.parse(&bytes[offset..], true)? {
            Chunk::Parsed { consumed, payload } => (consumed, payload),
            Chunk::NeedMoreData(_) => unreachable!("the whole package is in memory"),
        };
        offset += consumed;
        match payload {
            Payload::ComponentImportSection(reader) => {
                for import in reader {
                    found.imports.push(import?.name.0.to_owned());
                }
            }
            Payload::ComponentExportSection(reader) => {
                for export in reader {
                    found.exports.push(export?.name.0.to_owned());
                }
            }
            Payload::CustomSection(custom) if custom.name() == SECTION => sections.push(custom.data()),
            // The parser has stepped over a nested module or component; its bytes are skipped here.
            Payload::ModuleSection { unchecked_range, .. } | Payload::ComponentSection { unchecked_range, .. } => {
                offset += unchecked_range.len();
            }
            Payload::End(_) => return Ok(()),
            _ => {}
        }
    }
}

fn manifest_section(sections: &[&[u8]], found: &mut Inspection) {
    let problems = &mut found.report.problems;
    match sections {
        [] => problems.push(format!(
            "The component has no {SECTION} section; pack it with wordperch-plugin pack."
        )),
        [section] if section.len() > MAX_MANIFEST => {
            problems.push(format!("The {SECTION} section is larger than 64 KiB."));
        }
        [section] => match std::str::from_utf8(section) {
            Ok(text) => {
                let (manifest, report) = manifest::check(text);
                problems.extend(report.problems.into_iter().map(|p| format!("plugin.json: {p}")));
                found
                    .report
                    .advice
                    .extend(report.advice.into_iter().map(|a| format!("plugin.json: {a}")));
                found.manifest = manifest;
            }
            Err(_) => problems.push(format!("The {SECTION} section is not UTF-8 text.")),
        },
        _ => problems.push(format!("The component has more than one {SECTION} section.")),
    }
}

fn import_problem(name: &str, fixture: bool) -> Option<String> {
    if IMPORTS.iter().any(|i| interface(i) == name) || (fixture && name == interface(FIXTURE_IMPORT)) {
        return None;
    }
    if name == interface(FIXTURE_IMPORT) {
        return Some(format!(
            "The component imports {name}, which only the server's own test fixtures may use."
        ));
    }
    Some(format!(
        "The component imports {name}, which WordPerch doesn't offer: a plugin imports only {PACKAGE} {VERSION} interfaces, and no WASI."
    ))
}

/// An import the manifest doesn't ask permission for is linked to a stub that stops the plugin when called.
fn permission_advice(manifest: &Manifest, imports: &[String]) -> Vec<String> {
    let needs = [
        ("storage", manifest.asks(manifest::STORAGE), "storage"),
        ("reader-storage", manifest.asks(manifest::STORAGE), "storage"),
        ("library", manifest.asks(manifest::LIBRARY_READ), "library:read"),
        (
            "http",
            manifest
                .permissions
                .iter()
                .any(|p| p.starts_with(manifest::NETWORK_PREFIX)),
            "network:<host>",
        ),
    ];
    needs
        .iter()
        .filter(|(import, asked, _)| !asked && imports.contains(&interface(import)))
        .map(|(import, _, permission)| {
            format!("the component imports {import}, but plugin.json doesn't ask for {permission}; every call to it stops the plugin")
        })
        .collect()
}

/// Makes a package from `wasm` (the core module `cargo build --target wasm32-unknown-unknown` makes, or a component)
/// and `plugin.json`'s text, then checks it as [`inspect`] does. `fixture` allows the test-only `testing` import.
pub fn pack(wasm: &[u8], manifest_json: &str, fixture: bool) -> Result<Vec<u8>, Vec<String>> {
    let package = encode(wasm, manifest_json)?;
    let checked = inspect(&package, fixture);
    if checked.report.ok() {
        Ok(package)
    } else {
        Err(checked.report.problems)
    }
}

/// [`pack`] without checking the component: only the manifest must be valid. For test fixtures the server must
/// refuse, such as one that imports an interface outside the plugin API.
pub fn encode(wasm: &[u8], manifest_json: &str) -> Result<Vec<u8>, Vec<String>> {
    let (manifest, report) = manifest::check(manifest_json);
    let Some(manifest) = manifest.filter(|_| report.ok()) else {
        return Err(report
            .problems
            .into_iter()
            .map(|p| format!("plugin.json: {p}"))
            .collect());
    };
    let mut package = match wasm.get(..8) {
        Some(head) if head == MODULE => wit_component::ComponentEncoder::default()
            .validate(true)
            .module(wasm)
            .and_then(|mut encoder| encoder.encode())
            .map_err(|error| vec![format!("Could not make a component of the module: {error:#}")])?,
        Some(head) if head == COMPONENT => wasm.to_vec(),
        _ => return Err(vec!["This is not a WebAssembly module or component.".into()]),
    };
    let mut existing = Inspection::default();
    let mut sections = Vec::new();
    walk(&package, &mut existing, &mut sections)
        .map_err(|error| vec![format!("The component can't be read: {error}")])?;
    if !sections.is_empty() {
        return Err(vec![format!("The component already has a {SECTION} section.")]);
    }
    let body = manifest.to_json();
    if body.len() > MAX_MANIFEST {
        return Err(vec!["plugin.json is larger than 64 KiB.".into()]);
    }
    append_section(&mut package, SECTION, body.as_bytes());
    Ok(package)
}

/// Appends a top-level custom section: id 0, its size, then its name and contents.
fn append_section(wasm: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut payload = leb128(name.len());
    payload.extend_from_slice(name.as_bytes());
    payload.extend_from_slice(data);
    wasm.push(0);
    wasm.extend(leb128(payload.len()));
    wasm.extend(payload);
}

fn leb128(mut value: usize) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}
