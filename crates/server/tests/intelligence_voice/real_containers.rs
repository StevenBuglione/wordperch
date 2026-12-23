use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::{Env, ProxyFn};
use wordperch_agents::images::PROGRAM_LABEL;
use wordperch_agents::runtime::{AgentRuntime, ImageBuild, Installation};
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_agents::service::Engines;
use wordperch_agents::tar::TarEntry;
use wordperch_intelligence::providers::codex::{BINARY, CodexContainers, Home, PROVIDER};
use wordperch_intelligence::voice::session::Limits;
use wordperch_testkit::engine::FakeEngine;
use wordperch_voice_api::VoiceAgent as _;

use crate::world::{Machine, World, auth, world_on};

const CALLS: usize = 6;
const APP_SERVER: &str = r#"#!/bin/sh
while read -r line; do
  id=${line#*\"id\":}
  id=${id%%[,\}]*}
  result='{}'
  case "$line" in
    *'"initialized"'*) continue ;;
    *'"account/read"'*) result='{"account":{"type":"chatgpt"}}' ;;
    *'"thread/start"'*) result='{"thread":{"id":"thread-voice"}}' ;;
  esac
  printf '{"id":%s,"result":%s}\n' "$id" "$result"
  case "$line" in
    *'"thread/realtime/start"'*) printf '{"method":"thread/realtime/started","params":{"threadId":"thread-voice"}}\n' ;;
    *'"thread/realtime/stop"'*) exit 0 ;;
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

async fn image(runtime: &AgentRuntime) -> String {
    let shell = std::fs::read(setting("WORDPERCH_LIVE_BUSYBOX")).unwrap();
    let folders = ["bin", "opt", "opt/codex", "profile", "work", "tmp", "var", "var/empty"];
    let mut files: Vec<TarEntry> = folders
        .iter()
        .map(|folder| TarEntry::new(folder, None, 0o755).unwrap())
        .collect();
    for name in ["sh", "tar", "chmod", "chown", "sleep"] {
        files.push(TarEntry::new(&format!("bin/{name}"), Some(shell.clone()), 0o755).unwrap());
    }
    files.push(TarEntry::new(&BINARY[1..], Some(APP_SERVER.as_bytes().to_vec()), 0o755).unwrap());
    let labels = BTreeMap::from([(PROGRAM_LABEL.to_owned(), PROVIDER.to_owned())]);
    let build = ImageBuild {
        tag: "localhost/wordperch-call:1",
        files: &files,
        user: "1000:1000",
        entrypoint: &["/bin/sh".to_owned(), "-c".to_owned()],
        labels: &labels,
        from: "scratch",
    };
    runtime.build_image(build).await.unwrap()
}

async fn proxy(runtime: &AgentRuntime, image: &str) -> ProxyFn {
    let inside = runtime.internal_network(PROVIDER).await.unwrap();
    let outside = runtime.egress_network(PROVIDER).await.unwrap();
    let mut run = Run::new(Role::Proxy, image, &["/bin/sleep 600"], PROVIDER);
    run.network = Network::Outbound(outside);
    let process = Arc::new(runtime.start(&run).await.unwrap());
    runtime.connect(&inside, &process.container).await.unwrap();
    let runtime = runtime.clone();
    Arc::new(move |_| {
        let (runtime, process) = (runtime.clone(), Arc::clone(&process));
        Box::pin(async move {
            let addresses = runtime.addresses(&process.container).await?;
            let inside = runtime.internal_network(PROVIDER).await?;
            runtime.egress_network(PROVIDER).await?;
            Ok(format!("http://{}:3128", addresses[&inside]))
        })
    })
}

fn told(what: &str, mut took: Vec<Duration>) {
    took.sort();
    let middle = took[took.len() / 2];
    eprintln!(
        "TIMED {what}: median {middle:?}, from {:?} to {:?}",
        took[0],
        took[took.len() - 1]
    );
}

async fn pieces(containers: &CodexContainers) {
    let (mut homes, mut early, mut cold) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..CALLS {
        let at = Instant::now();
        containers.fresh_volume("pieces").await.unwrap();
        homes.push(at.elapsed());
        for (made, took) in [(true, &mut early), (false, &mut cold)] {
            let auth = auth();
            let home = Home {
                made,
                auth: &auth,
                schema: None,
            };
            let at = Instant::now();
            let process = containers.launch("pieces", home, &[]).await.unwrap();
            took.push(at.elapsed());
            process.close_input().await;
            process.wait().await;
        }
        containers.remove_volume("pieces").await.unwrap();
    }
    told("an empty home", homes);
    told("the sign-in and the program, in a home made before", early);
    told("the home, the sign-in and the program", cold);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a timing measurement on a real Podman with its own store, not a check"]
async fn how_long_a_call_takes_to_open_on_real_containers() {
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();
    let env = live_env();
    let engines = Engines::system(&env, "call timing").await;
    let status = engines.detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7; 32], &Installation::named("test").unwrap()).unwrap();
    let image = image(&runtime).await;
    let proxy = proxy(&runtime, &image).await;
    pieces(&CodexContainers::new(runtime.clone(), &image, &image, Arc::clone(&proxy)).unwrap()).await;

    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let machine = Machine {
        runtime,
        prepare: image.clone(),
        image,
        proxy,
        unused: Duration::from_mins(2),
    };
    let world = world_on(machine, dir, engine);
    world.link().await;
    for early in [Duration::ZERO, Duration::from_millis(300), Duration::from_secs(3)] {
        opened(&world, early).await;
    }
    engines.stop().await;
}

async fn opened(world: &World, early: Duration) {
    let mut took = Vec::new();
    for _ in 0..CALLS {
        if !early.is_zero() {
            world.provider.voice().await.stand_by("ann");
            tokio::time::sleep(early).await;
        }
        let at = Instant::now();
        let mut device = world.talk("ann", Limits::default()).await;
        let connected = device.json().await;
        took.push(at.elapsed());
        assert_eq!(connected["type"], "connected", "{connected}");
        device.say(serde_json::json!({"type": "end"})).await;
        device.ended("ended").await;
        device.session.await.unwrap();
    }
    told(
        &format!("a call, from asking to connected, readied {early:?} before"),
        took,
    );
}
