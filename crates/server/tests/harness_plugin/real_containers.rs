#![expect(
    clippy::print_stderr,
    clippy::indexing_slicing,
    reason = "a measurement prints its times"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::Env;
use wordperch_agents::images::{ImageFacts, PROGRAM_LABEL, SHA256_LABEL};
use wordperch_agents::runtime::{AgentRuntime, ImageBuild, Installation};
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::TarEntry;
use wordperch_intelligence::providers::plugged::{PluggedProvider, Times};
use wordperch_intelligence::providers::{AccountProvider as _, Draft};
use wordperch_signals::Trace;
use wordperch_signals::pace::Pace;

use super::antigravity::{Antigravity, antigravity};
use super::question;

const QUESTIONS: usize = 8;
const ACP: &str = r#"#!/bin/sh
while read -r line; do
  case "$line" in
    *'"initialize"'*) printf '{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":1}}\n' ;;
    *'"session/new"'*) printf '{"jsonrpc":"2.0","id":1,"result":{"sessionId":"s","modes":{"currentModeId":"default"}}}\n' ;;
    *'"session/prompt"'*)
      printf '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"By the river."}}}}\n'
      printf '{"jsonrpc":"2.0","id":2,"result":{"stopReason":"end_turn"}}\n' ;;
  esac
done
"#;

fn setting(name: &str) -> String {
    std::env::var(name).unwrap()
}

fn live_env() -> Env {
    Arc::new(|name| match name {
        "WORDPERCH_PODMAN" => Some(setting("WORDPERCH_LIVE_PODMAN")),
        "XDG_RUNTIME_DIR" => Some(setting("WORDPERCH_LIVE_RUNTIME_DIR")),
        "PATH" => std::env::var("PATH").ok(),
        _ => None,
    })
}

async fn image(runtime: &AgentRuntime, id: &str) -> ImageFacts {
    let shell = std::fs::read(setting("WORDPERCH_LIVE_BUSYBOX")).unwrap();
    let folders = ["bin", "opt", "opt/agent", "profile", "work", "tmp", "var", "var/empty"];
    let mut files: Vec<TarEntry> = folders
        .iter()
        .map(|folder| TarEntry::new(folder, None, 0o755).unwrap())
        .collect();
    for name in ["sh", "tar", "chmod", "chown"] {
        files.push(TarEntry::new(&format!("bin/{name}"), Some(shell.clone()), 0o755).unwrap());
    }
    files.push(TarEntry::new("opt/agent/program", Some(ACP.as_bytes().to_vec()), 0o755).unwrap());
    let sha256 = sha256(ACP.as_bytes());
    let labels = BTreeMap::from([
        (PROGRAM_LABEL.to_owned(), id.to_owned()),
        (SHA256_LABEL.to_owned(), sha256.clone()),
    ]);
    let build = ImageBuild {
        tag: "localhost/wordperch-question:1",
        files: &files,
        user: "1000:1000",
        entrypoint: &["/bin/sh".to_owned(), "-c".to_owned()],
        labels: &labels,
        from: "scratch",
    };
    ImageFacts {
        image: runtime.build_image(build).await.unwrap(),
        program: id.to_owned(),
        version: "1".to_owned(),
        revision: "1".to_owned(),
        sha256,
        signed: None,
    }
}

async fn asking(runtime: &AgentRuntime) -> (Antigravity, PluggedProvider) {
    let made = antigravity().await;
    let id = made.world.supplied().id.clone();
    let facts = image(runtime, &id).await;
    let mut hosting = made.world.hosting(wordperch_testkit::turns::OneTurn::shared()).await;
    hosting.runtime = Some(runtime.clone());
    let prepare = facts.image.clone();
    hosting.prepare = Arc::new(move || {
        let prepare = prepare.clone();
        Box::pin(async move { Ok(prepare) })
    });
    runtime.volume(&id, "ann", &facts.image).await.unwrap();
    hosting.verified = Arc::new(move |_| {
        let facts = facts.clone();
        Box::pin(async move { Ok(facts) })
    });
    let provider = PluggedProvider::new(hosting, made.world.supplied(), Times::default());
    (made, provider)
}

fn told(what: &str, took: impl Iterator<Item = Option<Duration>>) {
    let mut took: Vec<Duration> = took.map(Option::unwrap).collect();
    took.sort();
    eprintln!(
        "TIMED {what}: median {:?}, from {:?} to {:?}",
        took[took.len() / 2],
        took[0],
        took[took.len() - 1]
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a timing measurement on a real Podman with its own store, not a check"]
async fn how_long_a_question_takes_to_reach_the_program_on_real_containers() {
    let env = live_env();
    let engines = Engines::system(&env, "question timing").await;
    let status = engines.detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7; 32], &Installation::named("test").unwrap()).unwrap();
    let (_made, provider) = Box::pin(asking(&runtime)).await;
    let mut paces: Vec<(Pace, Duration)> = Vec::new();
    for _ in 0..QUESTIONS {
        let (trace, at) = (Trace::fresh(), Instant::now());
        let answer = trace.clone().scope(provider.run(question())).await.unwrap();
        assert!(matches!(answer.draft, Draft::Prose { .. }));
        paces.push((trace.pace(), at.elapsed()));
    }
    told("checks", paces.iter().map(|(pace, _)| pace.checks));
    told("settings and container", paces.iter().map(|(pace, _)| pace.container));
    told("program", paces.iter().map(|(pace, _)| pace.program));
    told("session", paces.iter().map(|(pace, _)| pace.session));
    told("model", paces.iter().map(|(pace, _)| pace.model));
    told("the whole question", paces.iter().map(|(_, whole)| Some(*whole)));
    engines.stop().await;
}
