#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use serde_json::json;
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::egress::EgressPolicy;
use wordperch_agents::host::AgentHost;
use wordperch_agents::images::{
    ImageLayout, ImageUpdate, LayoutFn, MemoryLedger, ProgramSource, RecipeImages, SmokeFn,
};
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::runtime::{AgentRuntime, INSTALLATION, Installation, Released, VOLUME_KEY};
use wordperch_agents::sandbox::{self, Role, Run};
use wordperch_agents::service::Engines;
use wordperch_agents::status::{Harness, HarnessState, Probe};
use wordperch_agents::supervisor::EgressSupervisor;
use wordperch_agents::tar::TarEntry;
use wordperch_testkit::engine::{FakeEngine, Transcript};

struct Shared {
    _folder: tempfile::TempDir,
    engine: FakeEngine,
}

impl Shared {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let engine = FakeEngine::start(folder.path()).unwrap();
        engine.script(&image(), Transcript::new(0).held());
        Self {
            _folder: folder,
            engine,
        }
    }

    fn engines(&self) -> Engines {
        Engines::at(vec![EngineSocket::private(self.engine.socket())])
    }

    async fn server(&self, state: &Path) -> AgentHost {
        let plans: wordperch_agents::host::PlanSource =
            Arc::new(|_, env, hosting| wordperch_agents::host::waiting_plans(env, hosting));
        AgentHost::on(
            self.engines(),
            Arc::new(|_| None),
            state,
            plans,
            Recipes::only_bundled(),
        )
        .await
        .unwrap()
    }

    async fn runtime(&self, name: &str) -> AgentRuntime {
        let status = self.engines().detect().await;
        let key = wordperch_agents::sha256(name.as_bytes());
        AgentRuntime::new(status, key.as_bytes(), &Installation::named(name).unwrap()).unwrap()
    }
}

fn image() -> String {
    format!("sha256:{}", "a1".repeat(32))
}

async fn answering(runtime: &AgentRuntime, reader: &str) -> ContainerProcess {
    let mut run = Run::new(Role::Agent, &image(), &["answer"], "claude");
    run.volume = Some(runtime.volume_name("claude", reader).unwrap());
    runtime.start(&run).await.unwrap()
}

async fn proxied(runtime: &AgentRuntime) -> EgressSupervisor {
    let proxy: wordperch_agents::supervisor::ImageFn = Arc::new(|| Box::pin(async { Ok(image()) }));
    let policy = |_: &str| Some(EgressPolicy::new(vec!["example.org".into()], false).unwrap());
    let clock = Arc::new(std::time::SystemTime::now);
    let supervisor = EgressSupervisor::new(runtime.clone(), proxy, Arc::new(policy), clock);
    supervisor.url("claude").await.unwrap();
    supervisor
}

#[tokio::test]
async fn starting_and_stopping_one_server_leaves_the_others_running_answer_alone() {
    let shared = Shared::new();
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let household = shared.server(first.path()).await;
    let theirs = household.runtime.clone().unwrap();
    shared.engine.script(&image(), Transcript::new(0));
    let volume = theirs.volume("claude", "ada", &image()).await.unwrap();
    shared.engine.script(&image(), Transcript::new(0).held());
    let proxy = proxied(&theirs).await;
    let answer = answering(&theirs, "ada").await;
    let (containers, networks) = (shared.engine.container_ids(), shared.engine.networks());
    assert_eq!((containers.len(), networks.len()), (2, 2));

    for _ in 0..2 {
        let preview = shared.server(second.path()).await;
        preview.clear_earlier(&["ada".to_owned()]).await;
        let ours = preview.runtime.clone().unwrap();
        assert_eq!(shared.engine.container_ids(), containers, "a start removes nothing");
        assert_eq!(ours.count("claude", Role::Agent).await.unwrap(), 0);
        let own_proxy = proxied(&ours).await;
        let own_answer = answering(&ours, "ada").await;
        assert_eq!(shared.engine.containers(), 4);
        assert_eq!(theirs.count("claude", Role::Agent).await.unwrap(), 1);
        assert_eq!(ours.count("claude", Role::Agent).await.unwrap(), 1);
        own_proxy.close().await;
        own_answer.destroy().await;
        preview.close().await;
        assert_eq!(shared.engine.container_ids(), containers, "a stop removes only its own");
    }

    assert!(answer.is_alive());
    assert_eq!(proxy.states(&["claude".into()]).await[0].problem, None);
    assert!(
        networks
            .iter()
            .all(|network| shared.engine.networks().contains(network))
    );
    assert_eq!(shared.engine.networks().len(), 4, "each server has networks of its own");
    assert!(shared.engine.has_volume(&volume));
}

#[tokio::test]
async fn a_restarted_server_clears_only_what_it_left_itself() {
    let shared = Shared::new();
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let crashed = shared.server(first.path()).await.runtime.unwrap();
    let other = shared.server(second.path()).await.runtime.unwrap();
    let left = answering(&crashed, "ada").await;
    let running = answering(&other, "ada").await;
    shared.server(first.path()).await;
    assert_eq!(shared.engine.container_ids(), std::slice::from_ref(&running.container));
    drop(left);
}

#[tokio::test]
async fn containers_from_an_earlier_version_go_only_when_they_are_provably_its_own() {
    let shared = Shared::new();
    let state = tempfile::tempdir().unwrap();
    let elsewhere = shared.runtime("elsewhere").await;
    std::fs::write(state.path().join(VOLUME_KEY), [7u8; 32]).unwrap();
    let upgraded = shared.server(state.path()).await;
    let ours = upgraded.runtime.clone().unwrap();
    let mounting = |runtime: &AgentRuntime, reader: &str| {
        let mut run = Run::new(Role::Agent, &image(), &["answer"], "claude");
        run.volume = Some(runtime.volume_name("claude", reader).unwrap());
        sandbox::spec(&run)
    };
    let own = shared.engine.keep_container(&mounting(&ours, "ada"));
    let others = shared.engine.keep_container(&mounting(&elsewhere, "ada"));
    let proxy = shared
        .engine
        .keep_container(&sandbox::spec(&Run::new(Role::Proxy, &image(), &[], "claude")));

    let upgraded = shared.server(state.path()).await;
    assert_eq!(
        shared.engine.containers(),
        3,
        "nothing goes before the readers are known"
    );
    let earlier = ours.sweep_earlier(&["ada".to_owned(), "ben".to_owned()]).await.unwrap();
    assert_eq!(
        (earlier.removed, &earlier.left),
        (1, &vec![others.clone(), proxy.clone()])
    );
    assert!(!shared.engine.container_ids().contains(&own));
    upgraded.clear_earlier(&["ada".to_owned()]).await;
    assert_eq!(shared.engine.container_ids(), [others, proxy]);
}

#[tokio::test]
async fn deleting_an_ais_sign_ins_leaves_the_other_servers_sign_ins() {
    let shared = Shared::new();
    shared.engine.script(&image(), Transcript::new(0));
    let (ours, theirs) = (shared.runtime("ours").await, shared.runtime("theirs").await);
    let readers = ["ada".to_owned()];
    let other = theirs.volume("claude", "ada", &image()).await.unwrap();
    assert!(!ours.has_volumes_of("claude", &readers).await.unwrap());
    assert!(
        !ours.has_volumes().await.unwrap(),
        "another server's sign-in is not ours"
    );

    let own = ours.volume("claude", "gone", &image()).await.unwrap();
    let earlier = ours.volume_name("claude", "ada").unwrap();
    let unclear = theirs.volume_name("claude", "ben").unwrap();
    shared.engine.keep_volume(&earlier);
    shared.engine.keep_volume(&unclear);
    assert!(ours.has_volumes_of("claude", &readers).await.unwrap());
    let removed = ours.remove_volumes_of("claude", &readers).await.unwrap();
    assert_eq!(BTreeSet::from_iter(removed.own), BTreeSet::from([own, earlier]));
    assert_eq!(removed.unclear, std::slice::from_ref(&unclear));
    assert_eq!(
        BTreeSet::from_iter(shared.engine.volumes()),
        BTreeSet::from([other, unclear])
    );
}

fn recipe(bytes: &[u8], version: &str) -> ImageRecipe {
    ImageRecipe {
        program: "stub".into(),
        version: version.into(),
        sha256: wordperch_agents::sha256(bytes),
        revision: "0123456789ab".into(),
        base_image: None,
        signed: None,
    }
}

async fn updated(images: &RecipeImages, bytes: &[u8], version: &str) -> String {
    let layout: LayoutFn = Arc::new(|bytes: &[u8]| {
        let files = vec![TarEntry::new("bin/stub", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?];
        Ok(ImageLayout::new(files, vec!["/bin/stub".into()]))
    });
    let passes: SmokeFn = Arc::new(|_| Box::pin(async { Vec::new() }));
    let source = ProgramSource::Bytes(bytes.to_vec());
    let update = images.update(&recipe(bytes, version), &source, &layout, &passes).await;
    assert!(matches!(update, ImageUpdate::Updated { .. }), "{update:?}");
    images.verified("stub").await.unwrap()
}

fn recorded(runtime: &AgentRuntime) -> RecipeImages {
    RecipeImages::new(runtime.clone(), Arc::new(MemoryLedger::default()), BTreeSet::new())
}

#[tokio::test]
async fn updating_or_removing_an_ai_keeps_an_image_the_other_server_uses() {
    let shared = Shared::new();
    let (ours, theirs) = (shared.runtime("ours").await, shared.runtime("theirs").await);
    let (here, there) = (recorded(&ours), recorded(&theirs));
    let one = updated(&here, b"one", "1.0.0").await;
    assert_eq!(updated(&there, b"one", "1.0.0").await, one, "built images are shared");

    for (bytes, version) in [(b"two", "2.0.0"), (b"tri", "3.0.0")] {
        updated(&here, bytes, version).await;
    }
    assert_eq!(there.verified("stub").await.unwrap(), one);
    assert!(
        !shared
            .engine
            .image_names(&one)
            .iter()
            .any(|name| name.contains("/ours:"))
    );
    here.forget("stub").await.unwrap();
    assert_eq!(there.verified("stub").await.unwrap(), one);
    let left = ours.images("dev.wordperch.harness", "stub").await.unwrap();
    assert_eq!(left, std::slice::from_ref(&one), "only the image in use is left");

    there.forget("stub").await.unwrap();
    let left = ours.images("dev.wordperch.harness", "stub").await.unwrap();
    assert_eq!(left, Vec::<String>::new(), "the last server to use it removes it");
}

#[tokio::test]
async fn an_image_from_an_earlier_version_is_never_removed() {
    let shared = Shared::new();
    let ours = shared.runtime("ours").await;
    let tag = "localhost/wordperch-stub:0.9.0-0123456789ab";
    let labels = json!({"dev.wordperch.agent": "image", "dev.wordperch.harness": "stub"});
    shared.engine.image(tag, labels);
    let earlier = ours.image(tag).await.unwrap();
    updated(&recorded(&ours), b"one", "1.0.0").await;
    assert_eq!(ours.image(tag).await.unwrap(), earlier);
    assert_eq!(ours.release(&earlier).await.unwrap(), Released::MaybeUsedElsewhere);
}

#[tokio::test]
async fn an_ai_only_another_server_installed_is_not_shown_as_installed_here() {
    let shared = Shared::new();
    let theirs = shared.runtime("theirs").await;
    updated(&recorded(&theirs), b"one", "1.0.0").await;
    let shown = async |name: &str| {
        let harnesses = Arc::new(|_: &str| vec![Harness::new("stub", "Stub", "1.0.0")]);
        let probe = Probe::new(shared.engines(), harnesses).on_behalf_of(&Installation::named(name).unwrap());
        probe.report(0).await.harnesses.remove(0).state
    };
    assert_eq!(shown("ours").await, HarnessState::NotInstalled);
    assert_eq!(shown("theirs").await, HarnessState::Ready);
}

#[tokio::test]
async fn an_installation_keeps_its_id_and_it_says_nothing_about_the_key() {
    let shared = Shared::new();
    let state = tempfile::tempdir().unwrap();
    shared.server(state.path()).await;
    let id = std::fs::read_to_string(state.path().join(INSTALLATION)).unwrap();
    shared.server(state.path()).await;
    assert_eq!(std::fs::read_to_string(state.path().join(INSTALLATION)).unwrap(), id);
    assert_eq!(Installation::open(state.path()).unwrap().id(), id);

    let copied_key = tempfile::tempdir().unwrap();
    std::fs::copy(state.path().join(VOLUME_KEY), copied_key.path().join(VOLUME_KEY)).unwrap();
    assert_ne!(Installation::open(copied_key.path()).unwrap().id(), id);
    std::fs::write(copied_key.path().join(INSTALLATION), "../household").unwrap();
    assert!(Installation::open(copied_key.path()).is_err());
}
