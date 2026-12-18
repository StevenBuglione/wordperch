//! The agent runtime against the Kotlin server's vectors (#268): the sandbox's create bodies and gate,
//! readers' volume names, the built-in recipes, the owner's view and the image ledger file.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use wordperch_agents::discovery::{self, EngineFacts, EngineKind};
use wordperch_agents::images::{FileLedger, ImageFacts, ImageLedger as _, ImageReport, LedgerEntry, ProgramImages};
use wordperch_agents::recipes::{self, EgressPlans};
use wordperch_agents::runs::{AgentRuns, CredentialsOutcome};
use wordperch_agents::runtime::volume_name;
use wordperch_agents::sandbox::{self, Network, Role, Run};
use wordperch_agents::status::{self, Harness, HarnessState, HarnessStatus, RuntimeReport, ViewParts};
use wordperch_agents::supervisor::{EgressRefusal, EgressState, EgressStatus};
use wordperch_agents::updates::{Outcome, UpdateRecord};

fn fixture(path: &str) -> Value {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    serde_json::from_str(&std::fs::read_to_string(format!("{file}{path}")).unwrap()).unwrap()
}

const VOLUME: &str = "wp-agent-claude-00112233445566778899aabbccddeeff";

fn image() -> String {
    format!("sha256:{}", "a1".repeat(32))
}

fn run(role: Role, image: &str, command: &[&str], provider: &str, change: impl FnOnce(&mut Run)) -> Run {
    let mut run = Run::new(role, image, command, provider);
    change(&mut run);
    run
}

/// `SandboxVectorsTest.RUNS`, in order.
fn runs() -> Vec<Run> {
    let i = image();
    let mut list = vec![
        run(Role::Agent, &i, &["claude", "-p"], "claude", |_| {}),
        run(Role::Agent, &i, &["opencode", "run"], "opencode", |r| {
            r.entrypoint = Some(vec!["/usr/bin/tini".into(), "--".into()]);
            r.environment = BTreeMap::from([
                ("Z_LAST".into(), "z".into()),
                ("A_FIRST".into(), "a b=c".into()),
                ("HOME".into(), "/profile".into()),
            ]);
            r.volume = Some(VOLUME.into());
            r.network = Network::internal(
                "wp-agent-opencode-int",
                "http://10.89.0.2:3128",
                vec!["10.89.0.3".into()],
            )
            .unwrap();
            r.memory_mib = 2048;
            r.processes = 512;
        }),
        run(Role::Agent, &i, &[], "codex", |r| {
            r.volume = Some(VOLUME.into());
            r.volume_read_only = true;
            r.user = "1234:5678".into();
        }),
        run(Role::Prepare, &i, &["ignored"], "claude", |r| {
            r.entrypoint = Some(vec!["ignored".into()]);
            r.volume = Some(VOLUME.into());
        }),
        run(Role::Proxy, &i, &["/egress", "--listen", ":3128"], "opencode", |r| {
            r.network = Network::Outbound("wp-agent-opencode-out".into());
            r.memory_mib = 64;
            r.processes = 32;
        }),
        run(Role::Agent, "localhost/agent:1", &["x"], "claude", |_| {}),
        run(Role::Agent, &i, &["x"], "claude", |r| {
            r.network = Network::Outbound("bridge".into());
        }),
        run(Role::Agent, &i, &["x"], "claude", |r| {
            r.network = Network::Outbound("wp-agent-x-out".into());
        }),
        run(Role::Agent, &i, &["x"], "claude", |r| r.user = "0:0".into()),
        run(Role::Agent, &i, &["x"], "claude", |r| {
            r.environment = BTreeMap::from([("DOCKER_HOST".into(), "unix:///x".into())]);
        }),
        run(Role::Agent, &i, &["x"], "claude", |r| {
            r.volume = Some("/run/podman/podman.sock".into());
        }),
    ];
    list.push(run(Role::Proxy, &i, &["x"], "opencode", |r| {
        r.volume = Some(VOLUME.into());
        r.network = Network::Outbound("wp-agent-x-out".into());
    }));
    list.push(run(Role::Agent, &i, &["x"], "claude", |r| r.memory_mib = 0));
    list.push(run(Role::Agent, &i, &["x"], "claude", |r| r.processes = 5000));
    list
}

fn gate(spec: &Value, role: &str) -> Value {
    let role = match role {
        "agent" => Role::Agent,
        "prepare" => Role::Prepare,
        _ => Role::Proxy,
    };
    match sandbox::check(spec, role) {
        Ok(()) => Value::Null,
        Err(refused) => json!(refused.0),
    }
}

#[test]
fn create_bodies_and_the_gate_match_kotlins_vectors() {
    let vectors = fixture("intelligence/sandbox.json");
    let specs = vectors["specs"].as_array().unwrap();
    let mut index = 0;
    for run in runs() {
        for kind in [EngineKind::Podman, EngineKind::Docker] {
            let expected = &specs[index];
            index += 1;
            let spec = sandbox::spec(&run, kind);
            // Byte for byte, key order included: the engine receives exactly this text.
            assert_eq!(spec.to_string(), expected["spec"].to_string(), "{}", expected["name"]);
            assert_eq!(
                gate(&spec, expected["role"].as_str().unwrap()),
                expected["gate"],
                "{}",
                expected["name"]
            );
        }
    }
    assert_eq!(index, specs.len());
    for weakened in vectors["weakened"].as_array().unwrap() {
        let role = weakened["role"].as_str().unwrap();
        assert_eq!(gate(&weakened["spec"], role), weakened["gate"], "{}", weakened["name"]);
    }
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn volume_names_match_kotlins_vectors() {
    let vectors = fixture("crypto/agents.json");
    for case in vectors["volumeNames"].as_array().unwrap() {
        let key = unhex(case["key"].as_str().unwrap());
        let named = volume_name(
            &key,
            case["provider"].as_str().unwrap(),
            case["reader"].as_str().unwrap(),
        );
        match (named, case.get("name")) {
            (Ok(name), Some(expected)) => assert_eq!(name, expected.as_str().unwrap()),
            (Err(refused), None) => assert_eq!(refused.0, case["refused"].as_str().unwrap()),
            (other, _) => panic!("{case}: {other:?}"),
        }
    }
}

#[test]
fn recipes_match_kotlins_vectors() {
    let vectors = fixture("intelligence/runtime.json");
    let harnesses: Vec<Value> = recipes::harnesses()
        .iter()
        .map(|h| json!({"program": h.program, "label": h.label, "version": h.version}))
        .collect();
    assert_eq!(Value::Array(harnesses), vectors["harnesses"]);
    let built = recipes::built_in();
    let expected = vectors["recipes"].as_array().unwrap();
    assert_eq!(built.len(), expected.len());
    for (declaration, want) in built.iter().zip(expected) {
        let recipe = declaration.recipe.as_ref().unwrap();
        let image = recipe.image_recipe().unwrap();
        assert_eq!(declaration.id, want["id"].as_str().unwrap());
        assert_eq!(declaration.label, want["label"].as_str().unwrap());
        assert_eq!(recipe.json(), want["recipe"].as_str().unwrap());
        assert_eq!(image.program, want["program"].as_str().unwrap());
        assert_eq!(image.version, want["version"].as_str().unwrap());
        assert_eq!(image.sha256, want["sha256"].as_str().unwrap());
        assert_eq!(image.revision, want["revision"].as_str().unwrap());
        assert_eq!(image.tag(), want["tag"].as_str().unwrap());
        for (key, open) in [("egress", false), ("openWeb", true)] {
            let policy = EgressPlans::built_in(open).policy(&declaration.id).unwrap();
            assert_eq!(json!({"hosts": policy.hosts, "openWeb": policy.open_web}), want[key]);
        }
    }
}

const AT: u64 = 1_790_000_000;

fn at(offset: i64) -> SystemTime {
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(AT);
    if offset >= 0 {
        base + Duration::from_secs(offset.unsigned_abs())
    } else {
        base - Duration::from_secs(offset.unsigned_abs())
    }
}

fn status(harness: &Harness, installed: Option<&str>, state: HarnessState) -> HarnessStatus {
    HarnessStatus {
        harness: harness.clone(),
        installed: installed.map(str::to_owned),
        state,
    }
}

fn facts(kind: EngineKind, version: &str, rootless: bool, vm: bool) -> EngineFacts {
    EngineFacts {
        kind,
        version: version.into(),
        api_version: "1.41".into(),
        rootless,
        virtual_machine: vm,
        architecture: "amd64".into(),
    }
}

fn egress_states() -> Vec<(String, EgressState)> {
    let refusal = EgressRefusal {
        time: Some("2026-12-17T10:00:00Z".into()),
        method: Some("CONNECT".into()),
        host: Some("example.com".into()),
        port: Some("443".into()),
        reason: Some("not allowed".into()),
    };
    let empty = EgressRefusal {
        time: None,
        method: None,
        host: None,
        port: None,
        reason: None,
    };
    let claude = EgressState {
        provider: "claude".into(),
        status: EgressStatus::Running,
        hosts: vec!["anthropic.com".into(), "*.anthropic.com".into()],
        open_web: false,
        since: Some(at(0)),
        restarts: 2,
        problem: Some("The proxy stopped".into()),
        admitted: 41,
        refused: 3,
        refusals: vec![refusal, empty],
    };
    let mut codex = EgressState::stopped("codex", None);
    codex.open_web = true;
    vec![("Claude".into(), claude), ("ChatGPT plan with Codex".into(), codex)]
}

fn agent_runs() -> AgentRuns {
    let runs = AgentRuns::new(Arc::new(|| at(0)));
    runs.refused("claude", "status", wordperch_agents::host::NO_ENGINE);
    runs.credentials("claude", CredentialsOutcome::Discarded, None);
    runs.credentials("claude", CredentialsOutcome::Rejected, None);
    runs.ended("claude", "explain", at(-95), "completed", None);
    runs.ended("claude", "sign_in", at(-5), "failed", Some(&"x".repeat(250)));
    runs
}

#[test]
fn the_owners_view_matches_kotlins_vectors() {
    let claude = Harness::new("claude", "Claude", "2.1.337");
    let codex = Harness::new("codex", "ChatGPT plan with Codex", "0.177.4");
    let report = |engine, warning: Option<&str>, unavailable: Option<&str>, harnesses| RuntimeReport {
        engine,
        warning: warning.map(str::to_owned),
        unavailable: unavailable.map(str::to_owned),
        harnesses,
    };
    let needs = vec![status(&claude, None, HarnessState::NeedsEngine)];
    let image_facts = ImageFacts {
        image: image(),
        program: "claude".into(),
        version: "2.1.337".into(),
        revision: "0123456789ab".into(),
        sha256: "e1".repeat(32),
    };
    let previous = format!("sha256:{}", "b2".repeat(32));
    let runs = agent_runs();
    let empty = AgentRuns::default();
    let daily = |runs| ViewParts {
        schedule: "daily",
        runs: Some(runs),
        ..ViewParts::default()
    };
    let podman = ViewParts {
        schedule: "manual",
        last: BTreeMap::from([
            (
                "claude".into(),
                UpdateRecord {
                    at: at(0),
                    outcome: Outcome::Failed,
                    image: Some(image()),
                    reasons: vec!["The smoke test stopped: \"quoted\" é".into()],
                },
            ),
            (
                "codex".into(),
                UpdateRecord {
                    at: at(60),
                    outcome: Outcome::WaitingForIdle,
                    image: None,
                    reasons: vec![],
                },
            ),
        ]),
        built: BTreeMap::from([(
            "claude".into(),
            ProgramImages {
                current: Some(ImageReport {
                    facts: Some(image_facts),
                    image: image(),
                    verified: true,
                }),
                previous: Some(ImageReport {
                    facts: None,
                    image: previous,
                    verified: false,
                }),
            },
        )]),
        egress: egress_states(),
        runs: Some(&runs),
    };
    let rootful = ViewParts {
        egress: egress_states(),
        ..daily(&empty)
    };
    let cases = [
        (report(None, None, Some(discovery::NONE), needs.clone()), daily(&empty)),
        (report(None, None, Some(discovery::NOT_RUNNING), needs), daily(&runs)),
        (
            report(
                Some(facts(EngineKind::Podman, "5.4.0", true, false)),
                None,
                None,
                vec![
                    status(&claude, Some("2.1.337"), HarnessState::Ready),
                    status(&codex, None, HarnessState::NotInstalled),
                ],
            ),
            podman,
        ),
        (
            report(
                Some(facts(EngineKind::Docker, "28.0.0", false, true)),
                Some(discovery::ROOTFUL_WARNING),
                None,
                vec![status(&claude, Some("2.1.300"), HarnessState::UpdateAvailable)],
            ),
            rootful,
        ),
    ];
    let vectors = fixture("intelligence/runtime.json");
    let views = vectors["views"].as_array().unwrap();
    assert_eq!(views.len(), cases.len());
    for ((report, parts), want) in cases.iter().zip(views) {
        let body = serde_json::to_string(&status::view(report, parts)).unwrap();
        assert_eq!(body, want["body"].as_str().unwrap(), "{}", want["name"]);
    }
}

#[test]
fn the_image_ledger_file_matches_kotlins() {
    let vectors = fixture("intelligence/runtime.json");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("agent-images.json");
    let ledger = FileLedger::new(&file);
    let a = image();
    let b = format!("sha256:{}", "b2".repeat(32));
    let facts = ImageFacts {
        image: a.clone(),
        program: "claude".into(),
        version: "2.1.337".into(),
        revision: "0123456789ab".into(),
        sha256: "e1".repeat(32),
    };
    let entry = |current: &str, previous: Option<&str>, facts: Vec<ImageFacts>| LedgerEntry {
        current: current.into(),
        previous: previous.map(str::to_owned),
        facts: facts.into_iter().map(|f| (f.image.clone(), f)).collect(),
    };
    ledger.put("claude", entry(&a, None, vec![])).unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        vectors["ledger"]["first"].as_str().unwrap()
    );
    ledger.put("claude", entry(&a, Some(&b), vec![facts.clone()])).unwrap();
    ledger.put("codex", entry(&b, None, vec![])).unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        vectors["ledger"]["second"].as_str().unwrap()
    );
    assert_eq!(ledger.get("claude").unwrap().facts[&a], facts);
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions()) & 0o777,
        0o600
    );
}
