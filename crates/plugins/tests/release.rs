#![expect(clippy::indexing_slicing, clippy::unwrap_used, reason = "tests fail by panicking")]

use serde_json::{Value, json};
use wordperch_plugins::manifest::Manifest;
use wordperch_plugins::package::{manifest, sha256};
use wordperch_plugins::release::evidence::{Statement, Trust};
use wordperch_plugins::release::{Artifact, Descriptor, Inputs, Platform, hex};

const NOW: i64 = 1_766_000_000;
const STAMP: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const OTHER: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const PACKAGE: &[u8] = b"the package";
const VERSIONS: &str = "Use a positive release revision and a three-part minimum host version.";
const ASSETS: &str = "Each artifact needs a SHA-256 digest and a path in this namespace.";
const PLATFORMS: &str = "Name the supported platforms once each in order.";
const WASM_ONLY: &str = "A WebAssembly plugin needs only the wasm platform and cannot install a program.";
const NATIVE: &str = "A native program needs native platforms and exactly one source of build instructions.";
const TOOLS: &str = "Evidence does not match the trusted platform, tools or policy.";
const SUBJECT: &str = "Evidence does not identify this exact release.";
const STALE: &str = "Evidence is stale or not yet valid.";
const FAILED: &str = "A qualification check failed, was skipped or was repeated.";

fn asset(name: &str) -> Value {
    json!({"repository": format!("plugins/{name}"), "digest": format!("sha256:{STAMP}")})
}

fn greeter() -> Manifest {
    serde_json::from_value(
        json!({"id": "fixture.greeter", "name": "Greeter", "version": "1.0.0", "api": 2,
        "permissions": ["storage", "library:read"],
        "provides": [{"contract": "reading-aloud", "version": 1}, {"contract": "facts", "version": 1}]}),
    )
    .unwrap()
}

fn codex() -> Manifest {
    manifest(include_bytes!("../../../plugins/shelf/wordperch-codex.wasm")).unwrap()
}

fn wasm_inputs() -> Value {
    json!({"namespace": "plugins", "revision": 1, "minimumHost": "0.1.0", "platforms": ["wasm"],
        "package": asset("package")})
}

fn native_inputs() -> Value {
    let mut inputs = wasm_inputs();
    inputs["platforms"] = json!(["linux-amd64", "linux-arm64"]);
    inputs["recipe"] = asset("recipe");
    inputs["suite"] = asset("suite");
    inputs
}

fn prepared(inputs: Value, manifest: &Manifest) -> Result<Descriptor, &'static str> {
    let inputs: Inputs = serde_json::from_value(inputs).unwrap();
    Descriptor::prepare(inputs, manifest, PACKAGE)
}

type Case = (fn(&mut Value), &'static str);

fn each_refused(good: fn() -> Value, manifest: &Manifest, cases: &[Case]) {
    prepared(good(), manifest).unwrap();
    for (n, (edit, problem)) in cases.iter().enumerate() {
        let mut inputs = good();
        edit(&mut inputs);
        assert_eq!(prepared(inputs, manifest), Err(*problem), "case {n}");
    }
}

#[test]
fn a_release_describes_exactly_the_package_it_was_made_from() {
    let release = prepared(wasm_inputs(), &greeter()).unwrap();
    assert_eq!(
        (release.id.as_str(), release.version.as_str()),
        ("fixture.greeter", "1.0.0")
    );
    assert_eq!(release.api, "2.0");
    assert_eq!(release.sha256, sha256(PACKAGE));
    assert_eq!(release.size, 11);
    assert_eq!(release.permissions, ["library:read", "storage"]);
    assert_eq!(release.contracts, ["facts@1", "reading-aloud@1"]);
    assert_eq!((release.program.as_deref(), release.voice), (None, false));
    assert_eq!(release.check(&greeter(), PACKAGE), Ok(()));
    let different = Err("Release metadata does not match the verified component.");
    assert_eq!(release.check(&greeter(), b"the packagf"), different);
    let mut asks_more = greeter();
    asks_more.permissions.push("text:read".into());
    assert_eq!(release.check(&asks_more, PACKAGE), different);
}

#[test]
fn a_release_names_its_revision_server_files_and_platforms_properly() {
    each_refused(
        wasm_inputs,
        &greeter(),
        &[
            (|i| i["revision"] = json!(0), VERSIONS),
            (|i| i["minimumHost"] = json!("0.1"), VERSIONS),
            (|i| i["minimumHost"] = json!("0.1.0.0"), VERSIONS),
            (|i| i["minimumHost"] = json!("0.01.0"), VERSIONS),
            (|i| i["minimumHost"] = json!("0.1.x"), VERSIONS),
            (|i| i["minimumHost"] = json!("0..1"), VERSIONS),
            (|i| i["minimumHost"] = json!("0.1.99999999999"), VERSIONS),
            (|i| i["namespace"] = json!("Plugins"), ASSETS),
            (|i| i["namespace"] = json!("other"), ASSETS),
            (|i| i["package"]["digest"] = json!(STAMP), ASSETS),
            (|i| i["package"]["repository"] = json!("plugins"), ASSETS),
            (
                |i| i["suite"] = json!({"repository": "other/suite", "digest": format!("sha256:{STAMP}")}),
                ASSETS,
            ),
            (|i| i["platforms"] = json!([]), PLATFORMS),
            (|i| i["platforms"] = json!(["wasm", "wasm"]), PLATFORMS),
            (|i| i["platforms"] = json!(["linux-amd64", "wasm"]), PLATFORMS),
            (|i| i["platforms"] = json!(["linux-amd64"]), WASM_ONLY),
            (|i| i["platforms"] = json!(["wasm", "linux-amd64"]), WASM_ONLY),
            (|i| i["recipe"] = asset("recipe"), WASM_ONLY),
        ],
    );
    each_refused(
        native_inputs,
        &codex(),
        &[
            (|i| i["platforms"] = json!(["wasm"]), NATIVE),
            (|i| i["platforms"] = json!(["wasm", "linux-amd64"]), NATIVE),
            (|i| i["recipe"] = Value::Null, NATIVE),
        ],
    );
}

#[test]
fn a_file_is_permitted_only_below_its_namespace_with_a_full_digest() {
    let digest = format!("sha256:{STAMP}");
    let permitted = |repository: &str, digest: &str| {
        let file = Artifact {
            repository: repository.into(),
            digest: digest.into(),
        };
        file.permitted("example/plugins")
    };
    assert!(permitted("example/plugins/greeter", &digest));
    assert!(permitted("example/plugins/a/b.c_d-e", &digest));
    let long = format!("example/plugins/{}", "a".repeat(129));
    let deep = format!(
        "example/plugins/{}",
        ["a".repeat(100), "b".repeat(100), "c".repeat(100)].join("/")
    );
    for repository in [
        "example/plugins",
        "example/plugins/",
        "example/pluginsque/greeter",
        "example/plugins/../greeter",
        "example/plugins/-greeter",
        "example/plugins/greeter.",
        "example/plugins/Greeter",
        "example/plugins/gre eter",
        "other/plugins/greeter",
        &long,
        &deep,
    ] {
        assert!(!permitted(repository, &digest), "{repository}");
    }
    for wrong in [
        "",
        "stable",
        STAMP,
        "sha256:",
        "sha512:1111",
        &digest[..70],
        &digest.replace('1', "A"),
    ] {
        assert!(!permitted("example/plugins/greeter", wrong), "{wrong}");
    }
    assert!(hex(STAMP) && !hex(&STAMP[1..]) && !hex(&STAMP.replace('1', "g")));
}

#[test]
fn a_program_with_a_voice_must_pass_every_check_of_both() {
    let required = |inputs, manifest: &Manifest| prepared(inputs, manifest).unwrap().required().into_iter();
    assert_eq!(
        required(wasm_inputs(), &greeter()).collect::<Vec<_>>(),
        ["contract", "facts@1", "manifest", "reading-aloud@1"]
    );
    assert_eq!(
        required(native_inputs(), &codex()).collect::<Vec<_>>(),
        [
            "agent-harness@1",
            "contract",
            "duplex",
            "interrupt",
            "isolation",
            "local-build",
            "manifest",
            "model-list",
            "publisher-suite",
            "reconnect",
            "sign-in-cancel",
            "stop",
            "stream",
            "tool-refusal",
        ]
    );
}

struct Proof {
    release: Vec<u8>,
    statement: Value,
}

impl Proof {
    fn of(inputs: Value, manifest: &Manifest, helpers: Option<&str>) -> Self {
        let release = prepared(inputs, manifest).unwrap();
        let platform = release.inputs.platforms[0];
        let checks = release.required().into_iter();
        let outcomes: Vec<Value> = checks
            .map(|check| json!({"check": check, "status": "passed"}))
            .collect();
        let body = serde_json::to_vec(&release).unwrap();
        let statement = json!({
            "_type": "https://in-toto.io/Statement/v1",
            "predicateType": "https://wordperch.org/qualification/v1",
            "subject": [{"name": release.id, "digest": {"sha256": sha256(&body)}}],
            "predicate": {"platform": platform, "host": STAMP, "runner": STAMP, "policy": STAMP, "sdk": STAMP,
                "helpers": helpers, "issuedAt": NOW - 10, "expiresAt": NOW + 10, "outcomes": outcomes},
        });
        Self {
            release: body,
            statement,
        }
    }

    fn verify(&self, edit: fn(&mut Value), trust: &Trust<'_>) -> Result<Descriptor, &'static str> {
        let mut statement = self.statement.clone();
        edit(&mut statement);
        let statement: Statement = serde_json::from_value(statement).unwrap();
        statement.verify(&self.release, trust)
    }

    fn each_refused(&self, trust: &Trust<'_>, cases: &[Case]) {
        self.verify(|_| {}, trust).unwrap();
        for (n, (edit, problem)) in cases.iter().enumerate() {
            assert_eq!(self.verify(*edit, trust), Err(*problem), "case {n}");
        }
    }
}

const fn trust(platform: Platform, helpers: Option<&'static str>) -> Trust<'static> {
    Trust {
        now: NOW,
        maximum_age: 20,
        host: STAMP,
        runner: STAMP,
        policy: STAMP,
        sdk: STAMP,
        helpers,
        platform,
    }
}

#[test]
fn a_proof_counts_only_for_this_release_these_tools_and_this_moment() {
    let proof = Proof::of(wasm_inputs(), &greeter(), None);
    proof.each_refused(
        &trust(Platform::Wasm, None),
        &[
            (|s| s["_type"] = json!("https://in-toto.io/Statement/v0.1"), SUBJECT),
            (
                |s| s["predicateType"] = json!("https://slsa.dev/provenance/v1"),
                SUBJECT,
            ),
            (|s| s["subject"][0]["name"] = json!("fixture.other"), SUBJECT),
            (|s| s["subject"][0]["digest"]["sha256"] = json!(OTHER), SUBJECT),
            (|s| s["predicate"]["platform"] = json!("linux-amd64"), TOOLS),
            (|s| s["predicate"]["host"] = json!(OTHER), TOOLS),
            (|s| s["predicate"]["runner"] = json!(OTHER), TOOLS),
            (|s| s["predicate"]["policy"] = json!(OTHER), TOOLS),
            (|s| s["predicate"]["sdk"] = json!(OTHER), TOOLS),
            (|s| s["predicate"]["helpers"] = json!(STAMP), TOOLS),
            (|s| s["predicate"]["issuedAt"] = json!(-1), STALE),
            (|s| s["predicate"]["issuedAt"] = json!(NOW + 1), STALE),
            (|s| s["predicate"]["expiresAt"] = json!(NOW), STALE),
            (|s| s["predicate"]["expiresAt"] = json!(NOW + 11), STALE),
            (|s| s["predicate"]["expiresAt"] = json!(i64::MAX), STALE),
        ],
    );
}

#[test]
fn every_required_check_must_have_passed_once() {
    let proof = Proof::of(wasm_inputs(), &greeter(), None);
    let missing = "A mandatory qualification check is missing.";
    proof.each_refused(
        &trust(Platform::Wasm, None),
        &[
            (|s| s["predicate"]["outcomes"] = json!([]), missing),
            (|s| s["predicate"]["outcomes"][1]["check"] = json!("facts@2"), missing),
            (|s| s["predicate"]["outcomes"][0]["status"] = json!("failed"), FAILED),
            (|s| s["predicate"]["outcomes"][0]["status"] = json!("skipped"), FAILED),
            (
                |s| s["predicate"]["outcomes"][0]["status"] = json!("unsupported"),
                FAILED,
            ),
            (|s| s["predicate"]["outcomes"][0]["status"] = json!("timed-out"), FAILED),
            (
                |s| {
                    let first = s["predicate"]["outcomes"][0].clone();
                    s["predicate"]["outcomes"].as_array_mut().unwrap().push(first);
                },
                FAILED,
            ),
        ],
    );
    let more = proof.verify(
        |s| {
            let extra = json!({"check": "an-extra-check", "status": "passed"});
            s["predicate"]["outcomes"].as_array_mut().unwrap().push(extra);
        },
        &trust(Platform::Wasm, None),
    );
    assert_eq!(more.unwrap().id, "fixture.greeter");
}

#[test]
fn a_program_is_trusted_only_with_the_helpers_and_platform_it_was_checked_on() {
    let proof = Proof::of(native_inputs(), &codex(), Some(STAMP));
    proof.each_refused(
        &trust(Platform::LinuxAmd64, Some(STAMP)),
        &[
            (|s| s["predicate"]["helpers"] = Value::Null, TOOLS),
            (|s| s["predicate"]["helpers"] = json!(OTHER), TOOLS),
            (|s| s["predicate"]["platform"] = json!("linux-arm64"), TOOLS),
        ],
    );
    let on = |trust: &Trust<'_>| proof.verify(|_| {}, trust);
    assert_eq!(on(&trust(Platform::Wasm, Some(STAMP))), Err(TOOLS));
    assert_eq!(on(&trust(Platform::LinuxArm64, Some(STAMP))), Err(TOOLS));
    assert_eq!(on(&trust(Platform::LinuxAmd64, None)), Err(TOOLS));
}

#[test]
fn trust_in_something_that_is_no_fingerprint_is_no_trust() {
    let mut proof = Proof::of(wasm_inputs(), &greeter(), None);
    proof.statement["predicate"]["sdk"] = json!("latest");
    let mut loose = trust(Platform::Wasm, None);
    loose.sdk = "latest";
    assert_eq!(proof.verify(|_| {}, &loose), Err(TOOLS));
    let mut program = Proof::of(native_inputs(), &codex(), Some("latest"));
    assert_eq!(
        program.verify(|_| {}, &trust(Platform::LinuxAmd64, Some("latest"))),
        Err(TOOLS)
    );
    program.release.push(b'}');
    let unreadable = program.verify(|_| {}, &trust(Platform::LinuxAmd64, Some(STAMP)));
    assert_eq!(unreadable, Err("Unreadable release descriptor."));
}
