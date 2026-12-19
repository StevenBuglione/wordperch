use wordperch_plugin_cli::package::{EXPORTS, SECTION, inspect, pack};

fn fixture(path: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../fixtures/{path}", env!("CARGO_MANIFEST_DIR")))
}

fn unpacked_probe() -> Result<(Vec<u8>, String), Box<dyn std::error::Error>> {
    let probe = fixture("probe/probe.wasm")?;
    let json = String::from_utf8(fixture("probe/plugin.json")?)?;
    let payload = 1 + SECTION.len() + json.trim().len();
    let size_bytes = if payload < 128 { 1 } else { 2 };
    let section = 1 + size_bytes + payload;
    let module = probe
        .len()
        .checked_sub(section)
        .and_then(|end| probe.get(..end))
        .ok_or("the probe is shorter than its manifest section")?;
    Ok((module.to_vec(), json))
}

#[test]
fn the_probe_passes_and_lists_its_imports_and_exports() {
    let found = inspect(&fixture("probe/probe.wasm").expect("probe/probe.wasm"), false);
    assert!(found.report.ok(), "{:?}", found.report);
    assert_eq!(found.manifest.unwrap().id, "fixture.probe");
    assert!(
        found.imports.iter().all(|i| i.starts_with("wordperch:plugin/")),
        "{:?}",
        found.imports
    );
    for export in EXPORTS {
        assert!(
            found.exports.contains(&format!("wordperch:plugin/{export}@2.0.0")),
            "{export}"
        );
    }
    assert_eq!(
        found.report.advice,
        ["plugin.json: name the author; owners see it next to the permissions"]
    );
}

#[test]
fn packing_a_component_appends_the_manifest_as_the_build_did() {
    let (component, json) = unpacked_probe().expect("the probe");
    assert_eq!(&component[..8], b"\0asm\x0d\0\x01\0");
    assert_eq!(
        pack(&component, &json, false).unwrap(),
        fixture("probe/probe.wasm").expect("probe/probe.wasm")
    );
    assert_eq!(
        pack(&fixture("probe/probe.wasm").expect("probe/probe.wasm"), &json, false).unwrap_err(),
        ["The component already has a wordperch-plugin section."]
    );
}

#[test]
fn pack_refuses_what_the_server_would() {
    let (component, _) = unpacked_probe().expect("the probe");
    let java = r#"{"id":"fixture.probe","name":"Probe","version":"1.0.0","api":1,"main":"a.B"}"#;
    assert_eq!(
        pack(&component, java, false).unwrap_err(),
        ["plugin.json: 'main' names a Java class; a WebAssembly plugin has none, so remove it"]
    );
    let old = r#"{"id":"fixture.probe","name":"Probe","version":"1.0.0","api":1}"#;
    assert_eq!(
        pack(&component, old, false).unwrap_err(),
        ["plugin.json: built for plugin API 1; this server provides 2"]
    );
    assert_eq!(
        pack(b"PK\x03\x04", old.replace(":1}", ":2}").as_str(), false).unwrap_err(),
        ["This is not a WebAssembly module or component."]
    );
}

#[test]
fn inspect_refuses_modules_and_other_files() {
    let problems = |bytes: &[u8]| inspect(bytes, false).report.problems;
    assert_eq!(
        problems(b"\0asm\x01\0\0\0"),
        ["This is a WebAssembly module, not a component. Pack it with wordperch-plugin pack."]
    );
    assert_eq!(
        problems(b"PK\x03\x04 a Java archive"),
        ["This is not a WebAssembly component."]
    );
    let (component, _) = unpacked_probe().expect("the probe");
    assert_eq!(
        problems(&component),
        ["The component has no wordperch-plugin section; pack it with wordperch-plugin pack."]
    );
    let mut twice = fixture("probe/probe.wasm").expect("probe/probe.wasm");
    let section = twice[component.len()..].to_vec();
    twice.extend(section);
    assert_eq!(
        problems(&twice),
        ["The component has more than one wordperch-plugin section."]
    );
    let mut cut = fixture("probe/probe.wasm").expect("probe/probe.wasm");
    cut.truncate(cut.len() - 3);
    assert!(
        problems(&cut)[0].starts_with("The component can't be read: "),
        "{:?}",
        problems(&cut)
    );
}

#[test]
fn the_host_fixtures_are_judged_as_the_host_judges_them() {
    let lab = fixture("host-lab/host-lab.wasm").expect("host-lab/host-lab.wasm");
    assert!(inspect(&lab, true).report.ok(), "{:?}", inspect(&lab, true).report);
    assert!(!inspect(&lab, false).report.ok(), "testing is for fixtures only");
    let foreign = inspect(
        &fixture("host-foreign/host-foreign.wasm").expect("host-foreign/host-foreign.wasm"),
        true,
    )
    .report;
    assert_eq!(
        foreign.problems,
        [
            "The component imports fixture:foreign/env, which WordPerch doesn't offer: a plugin imports only wordperch:plugin 2.0.0 interfaces, and no WASI."
        ]
    );
}
