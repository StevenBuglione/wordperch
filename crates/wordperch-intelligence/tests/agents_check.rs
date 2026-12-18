//! `wordperch agents check` (M10 slice S2d; Kotlin `AgentCheckTest`): the household update's provider check, with no
//! account. Without an agent to check, no engine is asked anything; with one, only the testkit's fake engine is: no
//! program runs, no real engine is contacted, and every program and proxy is a synthetic stand-in. The answers
//! without an engine are the Kotlin server's own lines, recorded from its `agents check`.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::json;
use wordperch_agents::discovery;
use wordperch_agents::host::{Env, PlanSource, lazy_image};
use wordperch_agents::images::{ImageLayout, ProgramSource};
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::tar::TarEntry;
use wordperch_agents::updates::HarnessPlan;
use wordperch_intelligence::providers::check::{Check, ImageMaker, NO_ENGINE};
use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};

const VERSION: &str = "1.2.3";
const REVISION: &str = "0123456789ab";
const PROXY: &[u8] = b"synthetic egress proxy";
const OPENCODE_WAITING: &str = "Place OpenCode's 2.5.1 archive on your server and set WORDPERCH_OPENCODE_ARCHIVE to it";

fn env(pairs: &[(&str, &str)]) -> Env {
    let pairs: BTreeMap<String, String> = pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    Arc::new(move |name: &str| pairs.get(name).cloned())
}

/// OpenRouter's route as the server takes it, plus `more`.
fn router(more: &[(&str, &str)]) -> Vec<(String, String)> {
    let all: Vec<(String, String)> = [
        ("WORDPERCH_OPENROUTER_MODEL", "synthetic/reader:free"),
        ("WORDPERCH_OPENROUTER_ENDPOINT", "synthetic"),
        ("WORDPERCH_OPENROUTER_CEILING_USD", "0.01"),
    ]
    .iter()
    .chain(more)
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    all
}

fn owned(pairs: &[(String, String)]) -> Env {
    let map: BTreeMap<String, String> = pairs.iter().cloned().collect();
    Arc::new(move |name: &str| map.get(name).cloned())
}

/// The proxy image built from synthetic bytes rather than the helper that ships with the server.
fn proxy_image() -> ImageMaker {
    Arc::new(|runtime| {
        let runtime = runtime.clone();
        lazy_image(move || {
            let runtime = runtime.clone();
            async move { wordperch_agents::egress::build_image(&runtime, PROXY).await }
        })
    })
}

fn image_id(reference: &str) -> String {
    format!("sha256:{}", wordperch_agents::sha256(reference.as_bytes()))
}

fn tag(program: &str) -> String {
    format!("localhost/wordperch-{program}:{VERSION}-{REVISION}")
}

/// A synthetic program's plan: its bytes, a one-file layout and `smoke` as its qualification.
fn plan(program: &str, smoke: Vec<String>) -> HarnessPlan {
    let bytes = format!("synthetic {program}").into_bytes();
    let recipe = ImageRecipe {
        program: program.into(),
        version: VERSION.into(),
        sha256: wordperch_agents::sha256(&bytes),
        revision: REVISION.into(),
        base_image: None,
    };
    let path = format!("bin/{program}");
    let entry = format!("/{path}");
    HarnessPlan {
        recipe,
        source: ProgramSource::Bytes(bytes),
        layout: Arc::new(move |b: &[u8]| {
            let files = vec![TarEntry::new(&path, Some(b.to_vec()), 0o755).map_err(|e| e.0)?];
            Ok(ImageLayout::new(files, vec![entry.clone()]))
        }),
        smoke: Arc::new(move |_| {
            let smoke = smoke.clone();
            Box::pin(async move { smoke })
        }),
        unmanaged: false,
    }
}

/// Plans for `programs`, each qualifying only after its provider's proxy answers, as the real ones do.
fn plans(programs: &[(&'static str, Vec<String>)]) -> PlanSource {
    let programs = programs.to_vec();
    Arc::new(move |_, _, hosting| {
        programs
            .iter()
            .map(|(program, smoke)| {
                let mut plan = plan(program, smoke.clone());
                let (inner, proxy) = (Arc::clone(&plan.smoke), Arc::clone(&hosting.proxy));
                let provider = if *program == "opencode" { "openrouter" } else { program }.to_owned();
                plan.smoke = Arc::new(move |image| {
                    let (inner, proxy, provider) = (Arc::clone(&inner), Arc::clone(&proxy), provider.clone());
                    Box::pin(async move {
                        match proxy(provider).await {
                            Ok(_) => inner(image).await,
                            Err(e) => vec![e.message().to_owned()],
                        }
                    })
                });
                plan
            })
            .collect()
    })
}

/// Only `dir`'s two rootless places are looked at, so no other engine is ever asked.
fn check(env: Env, dir: &Path, plans: PlanSource) -> Check {
    Check {
        env,
        places: discovery::candidates(Some(dir))[..2].to_vec(),
        plans,
        egress_image: proxy_image(),
        prepare_image: proxy_image(),
    }
}

async fn run(check: &Check) -> (Result<String, String>, Vec<String>) {
    let lines = Mutex::new(Vec::new());
    let answer = check.run(&|line| lines.lock().unwrap().push(line.to_owned())).await;
    (answer, lines.into_inner().unwrap())
}

/// A fake engine of `kind` in a new folder, its proxy image scripted to keep running.
fn engine(kind: Kind) -> (tempfile::TempDir, FakeEngine) {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(kind, dir.path()).unwrap();
    let proxy = format!("localhost/wordperch-egress:{}", &wordperch_agents::sha256(PROXY)[..16]);
    engine.script(&image_id(&proxy), Transcript::new(0).held());
    (dir, engine)
}

#[tokio::test]
async fn without_an_agent_to_check_the_answers_are_kotlins_and_no_engine_is_asked() {
    let (dir, engine) = engine(Kind::Podman);
    let cases: [(&[(&str, &str)], &str); 7] = [
        (
            &[
                ("WORDPERCH_AI_PROVIDERS", "codex, openrouter,gemini,OpenAI,Codex"),
                ("WORDPERCH_OPENROUTER_MODEL", "x"),
            ],
            r#"{"ready":false,"providers":{"codex":{"ready":false,"reason":"Place OpenAI's Codex 0.177.4 archive on your server and set WORDPERCH_CODEX_ARCHIVE to it"},"openrouter":{"ready":false,"reason":"OpenRouter needs WORDPERCH_OPENROUTER_ENDPOINT, WORDPERCH_OPENROUTER_CEILING_USD"},"gemini":{"ready":false,"reason":"This build of WordPerch doesn't offer gemini"},"openai":{"ready":false,"reason":"OpenAI API keys run only once their route qualifies (#170)."}}}"#,
        ),
        (&[], r#"{"ready":false,"providers":{}}"#),
        (
            &[
                ("WORDPERCH_AI_PROVIDERS", "openrouter"),
                ("WORDPERCH_OPENROUTER_MODEL", "a/b:free"),
                ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
                ("WORDPERCH_OPENROUTER_CEILING_USD", "0"),
            ],
            r#"{"ready":false,"providers":{"openrouter":{"ready":false,"reason":"WORDPERCH_OPENROUTER_CEILING_USD is 0: it must be more than 0 and at most 1 US dollar, such as 0.01. It is the most one request may cost."}}}"#,
        ),
        (
            &[
                ("WORDPERCH_AI_PROVIDERS", "openrouter,codex"),
                ("WORDPERCH_OPENROUTER_MODEL", "openrouter/auto:free"),
                ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
                ("WORDPERCH_OPENROUTER_CEILING_USD", "0.5"),
                ("WORDPERCH_CODEX_ARCHIVE", "  "),
            ],
            r#"{"ready":false,"providers":{"openrouter":{"ready":false,"reason":"WORDPERCH_OPENROUTER_MODEL is openrouter/auto:free: it must name one OpenRouter model, such as meta/muse-ember-1.1:free."},"codex":{"ready":false,"reason":"Place OpenAI's Codex 0.177.4 archive on your server and set WORDPERCH_CODEX_ARCHIVE to it"}}}"#,
        ),
        (
            &[
                ("WORDPERCH_AI_PROVIDERS", "openrouter"),
                ("WORDPERCH_OPENROUTER_MODEL", "a/b:free"),
                ("WORDPERCH_OPENROUTER_ENDPOINT", "Meta"),
                ("WORDPERCH_OPENROUTER_CEILING_USD", "1e-2"),
            ],
            r#"{"ready":false,"providers":{"openrouter":{"ready":false,"reason":"WORDPERCH_OPENROUTER_ENDPOINT is Meta: it must name one endpoint tag, such as meta."}}}"#,
        ),
        (
            &[
                ("WORDPERCH_AI_PROVIDERS", "openrouter"),
                ("WORDPERCH_OPENROUTER_MODEL", "a/b:free"),
                ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
                ("WORDPERCH_OPENROUTER_CEILING_USD", "0.01"),
            ],
            r#"{"ready":false,"providers":{"openrouter":{"ready":false,"reason":"Place OpenCode's 2.5.1 archive on your server and set WORDPERCH_OPENCODE_ARCHIVE to it"}}}"#,
        ),
        (
            &[("WORDPERCH_AI_PROVIDERS", "tab\t\"quote\\")],
            r#"{"ready":false,"providers":{"tab\t\"quote\\":{"ready":false,"reason":"This build of WordPerch doesn't offer tab\t\"quote\\"}}}"#,
        ),
    ];
    for (pairs, kotlin) in cases {
        let (answer, log) = run(&check(env(pairs), dir.path(), plans(&[]))).await;
        assert_eq!(answer.unwrap(), kotlin);
        assert!(log.is_empty(), "{log:?}");
    }
    assert!(engine.requests().is_empty(), "no engine is asked when no agent can run");
}

#[tokio::test]
async fn without_an_engine_every_agent_provider_stays_off_with_the_reason() {
    let nothing = tempfile::tempdir().unwrap();
    let archive = ("WORDPERCH_OPENCODE_ARCHIVE", "/nonexistent/opencode-linux-x64.tar.gz");
    let placed = router(&[("WORDPERCH_AI_PROVIDERS", "openrouter"), archive]);
    let (answer, log) = run(&check(owned(&placed), nothing.path(), plans(&[]))).await;
    let expected = json!({"ready": false, "environment": NO_ENGINE,
        "providers": {"openrouter": {"ready": false, "reason": NO_ENGINE}}});
    assert_eq!(answer.unwrap(), expected.to_string());
    assert_eq!(log, ["Looking for a rootless Docker or Podman"]);
    let both = router(&[("WORDPERCH_AI_PROVIDERS", "openrouter,claude,gemini"), archive]);
    let (answer, _) = run(&check(owned(&both), nothing.path(), plans(&[]))).await;
    let expected = json!({"ready": false, "environment": NO_ENGINE, "providers": {
        "openrouter": {"ready": false, "reason": NO_ENGINE},
        "claude": {"ready": false, "reason": NO_ENGINE},
        "gemini": {"ready": false, "reason": "This build of WordPerch doesn't offer gemini"}}});
    assert_eq!(answer.unwrap(), expected.to_string());
    // Without the archive, OpenRouter waits for it whatever the host.
    let waiting = router(&[("WORDPERCH_AI_PROVIDERS", "openrouter")]);
    let (answer, _) = run(&check(owned(&waiting), nothing.path(), plans(&[]))).await;
    let expected = json!({"ready": false, "providers": {"openrouter": {"ready": false, "reason": OPENCODE_WAITING}}});
    assert_eq!(answer.unwrap(), expected.to_string());
}

#[tokio::test]
async fn a_route_the_server_would_refuse_is_reported_here_instead() {
    let nothing = tempfile::tempdir().unwrap();
    for (name, bad) in [
        ("WORDPERCH_OPENROUTER_CEILING_USD", "0"),
        ("WORDPERCH_OPENROUTER_CEILING_USD", "1.5"),
        ("WORDPERCH_OPENROUTER_CEILING_USD", "a cent"),
        ("WORDPERCH_OPENROUTER_MODEL", "openrouter/auto"),
        ("WORDPERCH_OPENROUTER_ENDPOINT", "*"),
        ("WORDPERCH_OPENROUTER_MODEL", "synthetic/priced"),
    ] {
        let mut pairs = router(&[
            ("WORDPERCH_AI_PROVIDERS", "openrouter"),
            ("WORDPERCH_OPENCODE_ARCHIVE", "/nonexistent/opencode-linux-x64.tar.gz"),
        ]);
        pairs.retain(|(k, _)| k != name);
        pairs.push((name.to_owned(), bad.to_owned()));
        let (answer, log) = run(&check(owned(&pairs), nothing.path(), plans(&[]))).await;
        let answer: serde_json::Value = serde_json::from_str(&answer.unwrap()).unwrap();
        assert_eq!(answer["providers"]["openrouter"]["ready"], false, "{bad}");
        let reason = answer["providers"]["openrouter"]["reason"].as_str().unwrap();
        assert!(reason.starts_with(name), "{bad}: {reason}");
        assert!(log.is_empty(), "a refused route never looks for an engine");
    }
}

#[tokio::test]
async fn on_a_rootless_engine_each_image_is_built_qualified_and_verified() {
    for (kind, name, version) in [(Kind::Podman, "podman", "5.4.0"), (Kind::Docker, "docker", "28.0.0")] {
        let (dir, engine) = engine(kind);
        let pairs = router(&[
            ("WORDPERCH_AI_PROVIDERS", "claude,openrouter,gemini,openai"),
            ("WORDPERCH_OPENCODE_ARCHIVE", "/synthetic/opencode.tar.gz"),
        ]);
        let source = plans(&[("claude", vec![]), ("codex", vec![]), ("opencode", vec![])]);
        let (answer, log) = run(&check(owned(&pairs), dir.path(), source)).await;
        let facts = |program: &str| {
            let sha = wordperch_agents::sha256(format!("synthetic {program}").as_bytes());
            (sha, image_id(&tag(program)))
        };
        let ((claude_sha, claude_image), (open_sha, open_image)) = (facts("claude"), facts("opencode"));
        let expected = json!({"ready": true, "providers": {
            "claude": {"ready": true}, "openrouter": {"ready": true},
            "gemini": {"ready": false, "reason": "This build of WordPerch doesn't offer gemini"},
            "openai": {"ready": false, "reason": "OpenAI API keys run only once their route qualifies (#170)."}},
            "engine": format!("{name} {version}"), "proxy": "started",
            "claudeVersion": VERSION, "claudeSha256": claude_sha, "claudeImage": claude_image,
            "opencodeVersion": VERSION, "opencodeSha256": open_sha, "opencodeImage": open_image});
        assert_eq!(answer.unwrap(), expected.to_string(), "{name}");
        assert_eq!(
            log,
            [
                "Looking for a rootless Docker or Podman",
                "Starting the egress proxy",
                "Building and qualifying the claude image",
                "Building and qualifying the opencode image",
            ]
        );
        let proxies: Vec<String> = engine
            .created()
            .iter()
            .filter(|c| c["Labels"]["dev.wordperch.agent"] == "proxy")
            .map(|c| {
                c["Labels"]["dev.wordperch.agent.provider"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            proxies,
            ["claude", "openrouter"],
            "{name}: one proxy per agent provider"
        );
        assert_eq!(engine.containers(), 0, "{name}: the proxies are removed at the end");
        let builds = engine.requests().iter().filter(|r| r.line() == "POST /build").count();
        assert_eq!(
            builds, 3,
            "{name}: the proxy and the two images, which stay on the engine"
        );
    }
}

#[tokio::test]
async fn an_image_that_fails_its_qualification_leaves_every_provider_off() {
    let (dir, engine) = engine(Kind::Podman);
    let pairs = [
        ("WORDPERCH_AI_PROVIDERS", "claude,codex"),
        ("WORDPERCH_CODEX_ARCHIVE", "/synthetic/codex.tar.gz"),
    ];
    let failing = vec![
        "Codex reported another version".to_owned(),
        "Codex left a file behind".to_owned(),
    ];
    let source = plans(&[("claude", vec![]), ("codex", failing)]);
    let (answer, _) = run(&check(env(&pairs), dir.path(), source)).await;
    let why = "The codex image did not qualify: Codex reported another version; Codex left a file behind";
    let (sha, image) = (wordperch_agents::sha256(b"synthetic claude"), image_id(&tag("claude")));
    let expected = json!({"ready": false, "environment": why, "providers": {
        "claude": {"ready": false, "reason": why}, "codex": {"ready": false, "reason": why}},
        "engine": "podman 5.4.0", "proxy": "started",
        "claudeVersion": VERSION, "claudeSha256": sha, "claudeImage": image});
    assert_eq!(answer.unwrap(), expected.to_string());
    assert_eq!(engine.containers(), 0);
}

#[tokio::test]
async fn a_program_without_a_recipe_is_named_and_the_others_still_run() {
    let (dir, _engine) = engine(Kind::Podman);
    let pairs = router(&[
        ("WORDPERCH_AI_PROVIDERS", "openrouter,claude"),
        ("WORDPERCH_OPENCODE_ARCHIVE", "/synthetic/opencode.tar.gz"),
    ]);
    let (answer, _) = run(&check(owned(&pairs), dir.path(), plans(&[("claude", vec![])]))).await;
    let expected = json!({"ready": true, "providers": {
        "openrouter": {"ready": false, "reason": "This build has no image recipe for opencode"},
        "claude": {"ready": true}},
        "engine": "podman 5.4.0", "proxy": "started", "claudeVersion": VERSION,
        "claudeSha256": wordperch_agents::sha256(b"synthetic claude"), "claudeImage": image_id(&tag("claude"))});
    assert_eq!(answer.unwrap(), expected.to_string());
}

#[tokio::test]
async fn a_proxy_that_cannot_start_leaves_every_provider_off() {
    let (dir, engine) = engine(Kind::Podman);
    let mut check = check(
        env(&[("WORDPERCH_AI_PROVIDERS", "claude")]),
        dir.path(),
        plans(&[("claude", vec![])]),
    );
    check.egress_image = Arc::new(|_| {
        Arc::new(|| {
            Box::pin(async {
                Err(wordperch_agents::Error::refused(
                    "This server was built without the egress proxy",
                ))
            })
        })
    });
    let (answer, log) = run(&check).await;
    // The supervisor's own words come first, as Kotlin's `EgressSupervisor` puts them.
    let why =
        "The egress proxy did not start: The proxy could not start: This server was built without the egress proxy";
    let expected = json!({"ready": false, "environment": why,
        "providers": {"claude": {"ready": false, "reason": why}}, "engine": "podman 5.4.0"});
    assert_eq!(answer.unwrap(), expected.to_string());
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(
        engine.requests().iter().filter(|r| r.line() == "POST /build").count(),
        0
    );
}

#[tokio::test]
async fn a_mistyped_open_web_choice_stops_the_check_once_an_engine_is_found() {
    let pairs = [
        ("WORDPERCH_AI_PROVIDERS", "claude"),
        ("WORDPERCH_AGENT_OPEN_WEB", "yes"),
    ];
    let (dir, engine) = engine(Kind::Podman);
    let (answer, _) = run(&check(env(&pairs), dir.path(), plans(&[("claude", vec![])]))).await;
    assert_eq!(
        answer.unwrap_err(),
        "WORDPERCH_AGENT_OPEN_WEB must be on or off, not yes"
    );
    assert_eq!(engine.containers(), 0);
    let nothing = tempfile::tempdir().unwrap();
    let (answer, _) = run(&check(env(&pairs), nothing.path(), plans(&[("claude", vec![])]))).await;
    assert_eq!(
        answer.unwrap(),
        json!({"ready": false, "environment": NO_ENGINE, "providers": {"claude": {"ready": false, "reason": NO_ENGINE}}})
            .to_string()
    );
}
