use serde_json::{Value, json};
use wordperch_plugin::manifest::Manifest;
use wordperch_plugin_cli::package::sha256;
use wordperch_plugin_cli::release::evidence::{PREDICATE, STATEMENT, Statement, Trust};
use wordperch_plugin_cli::release::{Artifact, Descriptor, Inputs, Platform};

const PACKAGE: &[u8] = b"synthetic component";
const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn inputs() -> Inputs {
    Inputs {
        namespace: "school/tools".into(),
        revision: 1,
        minimum_host: "0.1.0".into(),
        package: Artifact {
            repository: "school/tools/packages/lesson".into(),
            digest: format!("sha256:{DIGEST}"),
        },
        platforms: vec![Platform::Wasm],
        recipe: None,
        suite: None,
    }
}

fn manifest(kind: &str) -> Result<Manifest, Box<dyn std::error::Error>> {
    let source = format!("{}/templates/{kind}/plugin.json", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(source)?.replace("__name__", "lesson");
    Ok(serde_json::from_str(&json)?)
}

#[test]
fn ordinary_plugins_cannot_request_native_programs_or_external_paths() {
    for kind in [
        "assistant",
        "provider",
        "library",
        "backup-storage",
        "reading-aloud",
        "background-music",
    ] {
        let plugin = manifest(kind).unwrap();
        let release = Descriptor::prepare(inputs(), &plugin, PACKAGE).unwrap();
        assert!(release.program.is_none());
        assert!(release.check(&plugin, PACKAGE).is_ok());
        assert!(release.check(&plugin, b"changed").is_err());
        let mut changed = release.clone();
        changed.permissions.push("text:read".into());
        assert!(changed.check(&plugin, PACKAGE).is_err());
        let mut input = inputs();
        input.recipe = Some(input.package.clone());
        assert!(Descriptor::prepare(input, &plugin, PACKAGE).is_err());
    }
    for path in [
        "school/tools",
        "school/tools2/p",
        "school/tools/../escape",
        "https://e/secret",
        "school/tools/p:test",
    ] {
        assert!(
            !Artifact {
                repository: path.into(),
                ..inputs().package
            }
            .permitted("school/tools")
        );
    }
}

#[test]
fn a_native_program_needs_one_source_of_build_instructions() {
    let plugin = manifest("agent-harness").unwrap();
    let mut input = inputs();
    assert!(Descriptor::prepare(input.clone(), &plugin, PACKAGE).is_err());
    input.platforms = vec![Platform::LinuxAmd64];
    let supplied = plugin.harness.as_ref().unwrap().supply.is_some();
    assert_eq!(Descriptor::prepare(input.clone(), &plugin, PACKAGE).is_ok(), supplied);
    input.recipe = Some(Artifact {
        repository: "school/tools/recipe".into(),
        ..input.package.clone()
    });
    assert_ne!(Descriptor::prepare(input, &plugin, PACKAGE).is_ok(), supplied);
}

fn verified(statement: Value, descriptor: &[u8]) -> bool {
    let trust = Trust {
        now: 100,
        maximum_age: 100,
        runner: DIGEST,
        host: DIGEST,
        policy: DIGEST,
        sdk: DIGEST,
        helpers: None,
        platform: Platform::Wasm,
    };
    serde_json::from_value::<Statement>(statement).is_ok_and(|parsed| parsed.verify(descriptor, &trust).is_ok())
}

#[test]
fn evidence_expires_and_has_to_cover_every_required_case_for_this_build() {
    let release = Descriptor::prepare(inputs(), &manifest("library").unwrap(), PACKAGE).unwrap();
    let bytes = serde_json::to_vec(&release).unwrap();
    let cases: Vec<_> = release
        .required()
        .iter()
        .map(|check| json!({"check":check, "status":"passed"}))
        .collect();
    let report = json!({
        "_type": STATEMENT, "predicateType": PREDICATE,
        "subject": [{"name":"lesson", "digest":{"sha256":sha256(&bytes)}}],
        "predicate":{"platform":"wasm","runner":DIGEST,"policy":DIGEST,"sdk":DIGEST,"host":DIGEST,
            "issuedAt":90,"expiresAt":150,"outcomes":cases}
    });
    assert!(verified(report.clone(), &bytes));
    let mut changed = release.clone();
    changed.inputs.revision += 1;
    assert!(!verified(report.clone(), &serde_json::to_vec(&changed).unwrap()));
    for (path, value) in [
        ("/predicate/expiresAt", json!(100)),
        ("/predicate/issuedAt", json!(101)),
        ("/predicate/policy", json!("0".repeat(64))),
        ("/predicate/host", json!("0".repeat(64))),
        ("/predicate/platform", json!("linux-amd64")),
        ("/predicate/outcomes", json!([])),
        ("/predicate/outcomes/0/status", json!("skipped")),
        ("/predicate/outcomes/0/status", json!("failed")),
        ("/predicate/outcomes/0/status", json!("timed-out")),
        ("/predicate/outcomes/0/status", json!("unsupported")),
    ] {
        let mut other = report.clone();
        *other.pointer_mut(path).unwrap() = value;
        assert!(!verified(other, &bytes), "{path}");
    }
}
