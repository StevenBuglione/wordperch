#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use tokio::io::AsyncReadExt as _;
use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::Env;
use wordperch_agents::images::{ImageLayout, LayoutFn, MemoryLedger, ProgramSource, RecipeImages};
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::runtime::{AgentRuntime, CLAIMED, Earlier, ImageBuild, Installation, Released};
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::{BusyFn, HarnessPlan, Helper, ImageUpdates};

const PROBE: &str = "id -u; grep -E '^Cap(Prm|Eff|Bnd)|^NoNewPrivs|^Seccomp:' /proc/self/status; \
    ls /sys/class/net; cat /sys/fs/cgroup/memory.max /sys/fs/cgroup/pids.max; \
    touch /denied 2>/dev/null || echo root is read-only; \
    test -n \"$(find / -xdev -name '*.sock' 2>/dev/null)\" || echo no sockets; \
    echo sign-in > /profile/token; cat /work/staged";

fn setting(name: &str) -> String {
    std::env::var(name).expect("tests/integration/agent_engine.py sets this")
}

fn live_env() -> Env {
    Arc::new(|name| match name {
        "WORDPERCH_PODMAN" => Some(setting("WORDPERCH_LIVE_PODMAN")),
        "XDG_RUNTIME_DIR" => Some(setting("WORDPERCH_LIVE_RUNTIME_DIR")),
        "PATH" => std::env::var("PATH").ok(),
        _ => None,
    })
}

fn shell() -> Vec<u8> {
    std::fs::read(setting("WORDPERCH_LIVE_BUSYBOX")).expect("a static busybox")
}

fn commands(shell: &[u8]) -> Vec<TarEntry> {
    let mut files = vec![TarEntry::new("bin", None, 0o755).expect("an entry")];
    for name in [
        "sh", "id", "grep", "ls", "cat", "touch", "find", "chmod", "chown", "sleep",
    ] {
        files.push(TarEntry::new(&format!("bin/{name}"), Some(shell.to_vec()), 0o755).expect("an entry"));
    }
    files.push(TarEntry::new("profile", None, 0o755).expect("an entry"));
    files.push(TarEntry::new("work", None, 0o755).expect("an entry"));
    files
}

async fn image(runtime: &AgentRuntime, tag: &str, labels: &BTreeMap<String, String>) -> String {
    let build = ImageBuild {
        tag,
        files: &commands(&shell()),
        user: "1000:1000",
        entrypoint: &["/bin/sh".to_owned(), "-c".to_owned()],
        labels,
        from: "scratch",
    };
    runtime.build_image(build).await.expect("the image builds")
}

async fn run(runtime: &AgentRuntime, image: &str, command: &str) -> String {
    let mut run = Run::new(Role::Agent, image, &[command], "claude");
    run.environment.insert("PATH".to_owned(), "/bin".to_owned());
    run.volume = Some(
        runtime
            .volume("claude", "alice", image)
            .await
            .expect("the volume is ready"),
    );
    let process = runtime.start(&run).await.expect("the agent starts");
    let staged = [TarEntry::new("staged", Some(b"staged file\n".to_vec()), 0o444).expect("an entry")];
    runtime
        .stage(&process.container, tar::write(&staged))
        .await
        .expect("the file is staged");
    process.write(b"go\n").await.expect("the agent reads its input");
    process.close_input().await;
    let mut said = String::new();
    process
        .stdout()
        .expect("standard output")
        .read_to_string(&mut said)
        .await
        .expect("the agent's words");
    assert_eq!(process.wait().await, 0, "{said}");
    said
}

async fn filtered_network(runtime: &AgentRuntime, image: &str) -> ContainerProcess {
    let inside = runtime.internal_network("claude").await.expect("an internal network");
    let outside = runtime.egress_network("claude").await.expect("an outbound network");
    let mut proxy = Run::new(Role::Proxy, image, &["sleep 60"], "claude");
    proxy.environment.insert("PATH".to_owned(), "/bin".to_owned());
    proxy.network = Network::Outbound(outside.clone());
    let proxy = runtime.start(&proxy).await.expect("the proxy starts");
    runtime
        .connect(&inside, &proxy.container)
        .await
        .expect("the proxy joins the internal network");
    let addresses = runtime
        .addresses(&proxy.container)
        .await
        .expect("the proxy's addresses");
    let address = addresses.get(&inside).expect("an internal address");
    assert!(!address.is_empty() && addresses.contains_key(&outside), "{addresses:?}");

    let mut agent = Run::new(
        Role::Agent,
        image,
        &["cat /proc/net/route; echo $HTTPS_PROXY"],
        "claude",
    );
    agent.environment.insert("PATH".to_owned(), "/bin".to_owned());
    let url = format!("http://{address}:3128");
    agent.network = Network::internal(&inside, &url, vec![]).expect("a filtered network");
    let agent = runtime.start(&agent).await.expect("the agent starts");
    let mut said = String::new();
    let mut out = agent.stdout().expect("standard output");
    out.read_to_string(&mut said).await.expect("the agent's words");
    assert_eq!(agent.wait().await, 0);
    assert!(said.lines().any(|line| line == url), "{said}");
    let routes: Vec<Vec<&str>> = said
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|columns| columns.len() > 7)
        .collect();
    assert!(!routes.is_empty(), "the agent reaches its own network: {said}");
    assert!(
        routes.iter().all(|columns| columns.get(1) != Some(&"00000000")),
        "an agent has no way out except the proxy: {said}"
    );
    proxy
}

#[tokio::test]
#[ignore = "needs a real Podman; run tests/integration/agent_engine.py"]
async fn a_private_podman_runs_a_sandboxed_program_and_keeps_its_sign_in() {
    let env = live_env();
    let identity = format!("live check {}", std::process::id());
    let engines = Engines::system(&env, &identity).await;
    let status = engines.detect().await;
    let wanted = setting("WORDPERCH_LIVE_VERSION");
    if let Ok(expected) = std::env::var("WORDPERCH_LIVE_REFUSAL") {
        engines.stop().await;
        let EngineStatus::Unavailable(reason) = status else {
            panic!("Podman {wanted} was accepted");
        };
        assert_eq!(reason, expected);
        return;
    }
    let EngineStatus::Ready { facts, .. } = &status else {
        panic!("{status:?}");
    };
    assert_eq!((facts.version.as_str(), facts.rootless), (wanted.as_str(), true));
    let runtime = AgentRuntime::new(status, &[7; 32], &Installation::named("test").expect("an id")).expect("a runtime");
    let image = image(&runtime, "localhost/wordperch-live:1", &BTreeMap::new()).await;

    let said = run(&runtime, &image, &format!("read go; {PROBE}")).await;
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.first(), Some(&"1000"));
    for expected in [
        "lo",
        "1073741824",
        "256",
        "root is read-only",
        "no sockets",
        "staged file",
    ] {
        assert!(lines.contains(&expected), "{expected}: {said}");
    }
    for (field, value) in [
        ("CapPrm", "0"),
        ("CapEff", "0"),
        ("CapBnd", "0"),
        ("NoNewPrivs", "1"),
        ("Seccomp", "2"),
    ] {
        let line = lines.iter().find(|l| l.starts_with(&format!("{field}:"))).expect(field);
        let found = line
            .split_whitespace()
            .last()
            .unwrap_or_default()
            .trim_start_matches('0');
        assert_eq!(found, value.trim_start_matches('0'), "{line}");
    }
    assert_eq!(
        lines.iter().filter(|l| matches!(**l, "eth0" | "tap0")).count(),
        0,
        "{said}"
    );

    let proxy = filtered_network(&runtime, &image).await;

    let held = Run::new(Role::Agent, &image, &["sleep 60"], "claude");
    let left = runtime.create(&held).await.expect("a container left behind");
    engines.stop().await;
    let socket = Path::new(&setting("WORDPERCH_LIVE_RUNTIME_DIR")).join(format!(
        "wordperch-podman-{}/podman.sock",
        &sha256(identity.as_bytes())[..12]
    ));
    assert!(!socket.exists(), "the private socket is gone");

    let engines = Engines::system(&env, &identity).await;
    let runtime = AgentRuntime::new(
        engines.detect().await,
        &[7; 32],
        &Installation::named("test").expect("an id"),
    )
    .expect("a runtime");
    assert!(runtime.has_volume("claude", "alice").await.expect("an answer"));
    assert_eq!(run(&runtime, &image, "read go; cat /profile/token").await, "sign-in\n");
    assert_eq!(
        runtime.sweep().await.expect("a sweep"),
        2,
        "{left} and {}",
        proxy.container
    );
    runtime.remove_volume("claude", "alice").await.expect("signed out");
    assert!(!runtime.has_volumes().await.expect("an answer"));
    engines.stop().await;
}

async fn earlier_version_left(image: &str, more: &[&str]) -> String {
    let mut create = tokio::process::Command::new(setting("WORDPERCH_LIVE_PODMAN"));
    create.env("XDG_RUNTIME_DIR", setting("WORDPERCH_LIVE_RUNTIME_DIR"));
    create.args(["create", "--network=none", "--label=dev.wordperch.agent=agent"]);
    create.arg("--label=dev.wordperch.agent.provider=claude");
    let created = create.args(more).args([image, "sleep 60"]).output().await;
    let created = created.expect("podman runs");
    assert!(created.status.success(), "{created:?}");
    String::from_utf8_lossy(&created.stdout)
        .trim()
        .chars()
        .take(12)
        .collect()
}

#[tokio::test]
#[ignore = "needs a real Podman; run tests/integration/agent_engine.py"]
async fn two_servers_on_one_podman_leave_each_other_alone() {
    if std::env::var("WORDPERCH_LIVE_REFUSAL").is_ok() {
        return;
    }
    let env = live_env();
    let (first, second) = (
        Engines::system(&env, &format!("first {}", std::process::id())).await,
        Engines::system(&env, &format!("second {}", std::process::id())).await,
    );
    let named = |name: &str| Installation::named(name).expect("an id");
    let ours = AgentRuntime::new(first.detect().await, &[1; 32], &named("first")).expect("a runtime");
    let theirs = AgentRuntime::new(second.detect().await, &[2; 32], &named("second")).expect("a runtime");
    let readers = ["ada".to_owned()];
    let labels = BTreeMap::from([(CLAIMED.to_owned(), "1".to_owned())]);
    let image = image(&ours, "localhost/wordperch-shared:1", &labels).await;
    ours.claim(&image).await.expect("our claim");
    theirs.claim(&image).await.expect("their claim");

    let volume = ours.volume("claude", "ada", &image).await.expect("a volume");
    let mut answer = Run::new(Role::Agent, &image, &["read go; echo finished"], "claude");
    answer.environment.insert("PATH".to_owned(), "/bin".to_owned());
    answer.volume = Some(volume.clone());
    let answer = ours.start(&answer).await.expect("an answer starts");
    let proxy = filtered_network(&ours, &image).await;
    let provable = earlier_version_left(&image, &[&format!("--volume={volume}:/profile")]).await;
    let unclear = earlier_version_left(&image, &[]).await;

    let inside = theirs.internal_network("claude").await.expect("a network");
    assert_ne!(inside, ours.internal_network("claude").await.expect("a network"));
    assert_eq!(theirs.sweep().await.expect("a sweep"), 0);
    let left = theirs.sweep_earlier(&readers).await.expect("a sweep");
    assert_eq!(left.removed, 0);
    assert!(
        left.left.contains(&provable) && left.left.contains(&unclear),
        "{left:?}"
    );
    assert_eq!(theirs.count("claude", Role::Agent).await.expect("a count"), 0);
    let removed = theirs.remove_volumes_of("claude", &readers).await.expect("a removal");
    assert_eq!(removed.own, Vec::<String>::new());
    assert_eq!(
        theirs.release(&image).await.expect("a release"),
        Released::UsedElsewhere
    );
    second.stop().await;

    answer.write(b"go\n").await.expect("the answer goes on");
    answer.close_input().await;
    let mut said = String::new();
    let mut out = answer.stdout().expect("standard output");
    out.read_to_string(&mut said).await.expect("the answer");
    assert_eq!((answer.wait().await, said.as_str()), (0, "finished\n"));
    assert!(proxy.is_alive());
    assert_eq!(
        ours.sweep_earlier(&readers).await.expect("a sweep"),
        Earlier {
            removed: 1,
            left: vec![unclear]
        }
    );
    assert_eq!(ours.release(&image).await.expect("a release"), Released::Busy);
    assert_eq!(ours.sweep().await.expect("a sweep"), 1, "the proxy");
    first.stop().await;
}

const HELPER: &str = "dev.wordperch.test.helper";
const HELPER_FILE: &str = "/bin/helper";

fn saying(words: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho {words}\n").into_bytes()
}

async fn helper_says(runtime: &AgentRuntime, image: &str) -> String {
    let mut run = Run::new(Role::Agent, image, &[HELPER_FILE], "claude");
    run.environment.insert("PATH".to_owned(), "/bin".to_owned());
    let process = runtime.start(&run).await.expect("the helper starts");
    let mut said = String::new();
    let mut out = process.stdout().expect("standard output");
    out.read_to_string(&mut said).await.expect("the helper's words");
    process.wait().await;
    said.trim().to_owned()
}

fn made_up_program(runtime: &AgentRuntime, helper: &'static str) -> HarnessPlan {
    let (program, digest) = (shell(), sha256(&saying(helper)));
    let labelled = digest.clone();
    let layout: LayoutFn = Arc::new(move |program: &[u8]| {
        let mut files = commands(program);
        files.push(TarEntry::new(&HELPER_FILE[1..], Some(saying(helper)), 0o755).map_err(|e| e.0)?);
        let mut layout = ImageLayout::new(files, vec!["/bin/sh".to_owned(), "-c".to_owned()]);
        layout.labels.insert(HELPER.to_owned(), labelled.clone());
        Ok(layout)
    });
    let runtime = runtime.clone();
    HarnessPlan {
        recipe: ImageRecipe {
            program: "claude".to_owned(),
            version: "1.0.0".to_owned(),
            sha256: sha256(&program),
            revision: "same".to_owned(),
            base_image: None,
            signed: None,
        },
        source: ProgramSource::Bytes(program),
        layout,
        smoke: Arc::new(move |image| {
            let runtime = runtime.clone();
            Box::pin(async move {
                let said = helper_says(&runtime, &image).await;
                (said != helper).then_some(said).into_iter().collect()
            })
        }),
        helper: Arc::new(move || {
            Some(Helper {
                label: HELPER,
                sha256: digest.clone(),
            })
        }),
        unmanaged: false,
    }
}

fn server_with(images: &Arc<RecipeImages>, plan: HarnessPlan) -> ImageUpdates {
    let busy: BusyFn = Arc::new(|_| Box::pin(async { false }));
    let plans = Arc::new(move || vec![plan.clone()]);
    ImageUpdates::new(Arc::clone(images), plans, busy, Arc::new(SystemTime::now)).only_when_allowed()
}

#[tokio::test]
#[ignore = "needs a real Podman; run tests/integration/agent_engine.py"]
async fn an_installed_program_gets_a_new_helper_and_can_go_back() {
    if std::env::var("WORDPERCH_LIVE_REFUSAL").is_ok() {
        return;
    }
    let env = live_env();
    let engines = Engines::system(&env, &format!("helper {}", std::process::id())).await;
    let installation = Installation::named("helper").expect("an id");
    let runtime = AgentRuntime::new(engines.detect().await, &[3; 32], &installation).expect("a runtime");
    let ledger = Arc::new(MemoryLedger::default());
    let images = Arc::new(RecipeImages::new(runtime.clone(), ledger, BTreeSet::new()));
    let (older, newer) = (made_up_program(&runtime, "older"), made_up_program(&runtime, "newer"));

    let installed = server_with(&images, older.clone()).check_now("claude").await;
    assert!(installed.is_ok(), "{installed:?}");
    let first = images.current("claude").await.expect("the program is installed");
    assert_eq!(helper_says(&runtime, &first).await, "older");
    assert_eq!(
        run(&runtime, &first, "read go; echo sign-in > /profile/token").await,
        ""
    );

    server_with(&images, older).mend().await;
    assert_eq!(images.current("claude").await.as_ref(), Some(&first), "nothing is new");

    server_with(&images, newer.clone()).mend().await;
    let second = images.current("claude").await.expect("the program stays installed");
    assert_ne!(second, first);
    assert_eq!(helper_says(&runtime, &second).await, "newer");
    assert_eq!(
        run(&runtime, &second, "read go; cat /profile/token").await,
        "sign-in\n",
        "the reader's sign-in is still there"
    );

    images.rollback("claude").await.expect("the older image is kept");
    server_with(&images, newer).mend().await;
    assert_eq!(
        images.current("claude").await.as_ref(),
        Some(&first),
        "the owner went back"
    );
    assert_eq!(helper_says(&runtime, &first).await, "older");
    runtime.remove_volume("claude", "alice").await.expect("signed out");
    engines.stop().await;
}
