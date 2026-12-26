use std::fmt::Write as _;

use ring::digest::{SHA256, digest};
use wasmparser::{Chunk, Parser, Payload, Validator};
use wordperch_plugin::manifest::{self, Manifest, Report};

pub const SECTION: &str = "wordperch-plugin";
pub const MAX_PACKAGE: usize = 64 * 1024 * 1024;
pub const MAX_MANIFEST: usize = 64 * 1024;
pub const PACKAGE: &str = "wordperch:plugin";
pub const VERSION: &str = "2.0.0";
pub const IMPORTS: [&str; 16] = [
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
pub const FIXTURE_IMPORT: &str = "testing";
pub const EXPORTS: [&str; 7] = [
    "plugin",
    "endpoints",
    "views",
    "hooks",
    "metadata",
    "assistants",
    "schedules",
];

pub const DRAFT_VERSION: &str = "0.1.0";
pub const DRAFT_TYPES: &str = "video-types";

const HARNESS: &str = "harness";
const MODULE: [u8; 8] = *b"\0asm\x01\0\0\0";
const COMPONENT: [u8; 8] = *b"\0asm\x0d\0\x01\0";

pub use sha256_hex as sha256;

pub fn sha256_hex(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

fn interface(name: &str) -> String {
    format!("{PACKAGE}/{name}@{VERSION}")
}

fn draft(name: &str) -> String {
    format!("{}/{name}@{DRAFT_VERSION}", manifest::DRAFT)
}

#[derive(Debug, Default)]
pub struct Inspection {
    pub manifest: Option<Manifest>,
    pub report: Report,
    pub imports: Vec<String>,
    pub exports: Vec<String>,
}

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
    if let Some(manifest) = &found.manifest
        && manifest.permissions.iter().any(|s| s == "library:provide")
    {
        if !manifest.settings.is_empty()
            || manifest
                .permissions
                .iter()
                .any(|p| !matches!(p.as_str(), "library:provide" | "library:write"))
        {
            found
                .report
                .problems
                .push("Library components accept only library permissions and no settings.".to_owned());
        }
        for name in &found.imports {
            if name != &interface("library-types") && name != &interface("library-upstream") {
                found
                    .report
                    .problems
                    .push(format!("A library component cannot import {name}."));
            }
        }
        if !found.exports.contains(&interface("library-provider")) {
            found
                .report
                .problems
                .push("Missing library-provider export.".to_owned());
        }
        return found;
    }
    if found
        .manifest
        .as_ref()
        .is_some_and(|manifest| manifest.harness.is_some() || manifest.voice.is_some())
    {
        let problems = harness_problems(&found);
        found.report.problems.extend(problems);
        return found;
    }
    let refused = import_problems(&found, fixture);
    found.report.problems.extend(refused);
    let missing = EXPORTS
        .map(interface)
        .into_iter()
        .filter(|name| !found.exports.contains(name))
        .map(|name| format!("The component doesn't export {name}; the wordperch-plugin SDK supplies every export."));
    let missing: Vec<String> = missing.collect();
    found.report.problems.extend(missing);
    let mut unmet = music_problems(&found);
    unmet.extend(video_problems(&found));
    unmet.extend(storage_problem(&found));
    unmet.extend(facts_problem(&found));
    found.report.problems.extend(unmet);
    if let Some(manifest) = &found.manifest {
        let advice = permission_advice(manifest, &found.imports);
        found.report.advice.extend(advice);
    }
    found
}

fn import_problems(found: &Inspection, fixture: bool) -> Vec<String> {
    let drafts = found.manifest.as_ref().is_some_and(|manifest| manifest.video.is_some());
    let types = draft(DRAFT_TYPES);
    found
        .imports
        .iter()
        .filter(|name| !(drafts && **name == types))
        .filter_map(|name| import_problem(name, fixture))
        .collect()
}

fn music_problems(found: &Inspection) -> Vec<String> {
    let music = found.manifest.iter().filter_map(|manifest| manifest.music.as_ref());
    music
        .flat_map(manifest::MusicSpec::interfaces)
        .map(interface)
        .filter(|name| !found.exports.contains(name))
        .map(|name| {
            format!(
                "plugin.json declares music the component can't play: it doesn't export {name}. Name every part in export!, such as export!(MyMusic, music, stream)."
            )
        })
        .collect()
}

fn video_problems(found: &Inspection) -> Vec<String> {
    let video = found.manifest.iter().filter_map(|manifest| manifest.video.as_ref());
    video
        .flat_map(manifest::VideoSpec::interfaces)
        .map(draft)
        .filter(|name| !found.exports.contains(name))
        .map(|name| {
            format!(
                "plugin.json declares video the component can't play: it doesn't export {name}. Name every part in export!, such as export!(MyFilms, video, file)."
            )
        })
        .collect()
}

fn storage_problem(found: &Inspection) -> Option<String> {
    let export = interface(manifest::BACKUP_STORAGE);
    let declares = found.manifest.as_ref()?.backup_storage.is_some();
    (declares && !found.exports.contains(&export)).then(|| {
        format!(
            "plugin.json declares backup storage the component doesn't have: it doesn't export {export}. Name it in export!, such as export!(MyStorage, backup_storage)."
        )
    })
}

fn facts_problem(found: &Inspection) -> Option<String> {
    let export = interface(manifest::FACTS);
    let declares = found.manifest.as_ref()?.facts.is_some();
    (declares && !found.exports.contains(&export)).then(|| {
        format!(
            "plugin.json says the component can look things up, but it doesn't export {export}. Name it in export!, such as export!(MySource, facts)."
        )
    })
}

fn harness_problems(found: &Inspection) -> Vec<String> {
    let mut problems: Vec<String> = found
        .imports
        .iter()
        .map(|name| format!("A harness or voice component imports nothing, but this one imports {name}."))
        .collect();
    let export = interface(HARNESS);
    if !found.exports.contains(&export) {
        problems.push(format!(
            "The component doesn't export {export}; the wordperch-harness SDK supplies it."
        ));
    }
    problems
}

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

fn walk<'a>(bytes: &'a [u8], found: &mut Inspection, sections: &mut Vec<&'a [u8]>) -> wasmparser::Result<()> {
    let mut parser = Parser::new(0);
    let mut offset = 0;
    loop {
        let (consumed, payload) = match parser.parse(bytes.get(offset..).unwrap_or_default(), true)? {
            Chunk::Parsed { consumed, payload } => (consumed, payload),
            Chunk::NeedMoreData(_) => unreachable!("the whole package is in memory"),
        };
        offset += consumed;
        if let Payload::ComponentImportSection(reader) = payload {
            for import in reader {
                found.imports.push(import?.name.0.to_owned());
            }
        } else if let Payload::ComponentExportSection(reader) = payload {
            for export in reader {
                found.exports.push(export?.name.0.to_owned());
            }
        } else if let Payload::CustomSection(custom) = &payload
            && custom.name() == SECTION
        {
            sections.push(custom.data());
        } else if let Payload::ModuleSection { unchecked_range, .. }
        | Payload::ComponentSection { unchecked_range, .. } = &payload
        {
            offset += unchecked_range.len();
        } else if let Payload::End(_) = payload {
            return Ok(());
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
                .any(|p| manifest::declared::network_host(p).is_some()),
            "network:<host>",
        ),
        ("service", manifest.asks(manifest::SERVICE), manifest::SERVICE),
        ("media", manifest.asks(manifest::SERVICE), manifest::SERVICE),
        ("records", manifest.asks(manifest::STORAGE), "storage"),
        ("folders", manifest.asks(manifest::FOLDERS), manifest::FOLDERS),
        ("audio-files", manifest.asks(manifest::FOLDERS), manifest::FOLDERS),
        ("storage-service", manifest.asks(manifest::SERVICE), manifest::SERVICE),
    ];
    needs
        .iter()
        .filter(|(import, asked, _)| !asked && imports.contains(&interface(import)))
        .map(|(import, _, permission)| {
            format!("the component imports {import}, but plugin.json doesn't ask for {permission}; every call to it stops the plugin")
        })
        .collect()
}

pub fn pack(wasm: &[u8], manifest_json: &str, fixture: bool) -> Result<Vec<u8>, Vec<String>> {
    let package = encode(wasm, manifest_json)?;
    let checked = inspect(&package, fixture);
    if checked.report.ok() {
        Ok(package)
    } else {
        Err(checked.report.problems)
    }
}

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
        let byte = u8::try_from(value & 0x7f).unwrap_or_default();
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}
