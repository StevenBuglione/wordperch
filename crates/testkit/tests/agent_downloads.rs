#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::json;
use wordperch_agents::cache::Placed;
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::host::{AgentHost, PlanSource};
use wordperch_agents::images::{
    ImageLayout, ImageUpdate, LayoutFn, MemoryLedger, ProgramSource, RecipeImages, SmokeFn,
};
use wordperch_agents::progress::{Installs, Phase};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::bundled;
use wordperch_agents::recipes::document::{AMD64, ARM64, MEDIA_TYPE};
use wordperch_agents::recipes::fetch::Refreshed;
use wordperch_agents::recipes::supply::Build;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::{TarEntry, write};
use wordperch_agents::updates::HarnessPlan;
use wordperch_contract::types as t;
use wordperch_testkit::engine::FakeEngine;
use wordperch_testkit::registry::{Artifact, Registry, Serving, Signing};

const PROGRAM: &[u8] = b"synthetic program";

fn debian_package(libraries: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<TarEntry> = libraries
        .iter()
        .map(|(name, bytes)| {
            let path = format!("usr/lib/x86_64-linux-gnu/{name}");
            TarEntry::new(&path, Some(bytes.to_vec()), 0o755).unwrap()
        })
        .collect();
    let mut package = b"!<arch>\n".to_vec();
    for (name, content) in [("debian-binary", b"2.0\n".to_vec()), ("data.tar", write(&entries))] {
        let header = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            "100644",
            content.len()
        );
        package.extend(header.into_bytes());
        package.extend(content);
    }
    package
}

struct Vendor {
    registry: Registry,
    package: Vec<u8>,
}

impl Vendor {
    fn start() -> Self {
        let registry = Registry::start(Vec::new()).unwrap();
        let package = debian_package(&[
            ("ld-linux-x86-64.so.2", b"synthetic loader"),
            ("libc.so.6", b"synthetic libc"),
        ]);
        registry.set_file("/vendor/claude", PROGRAM);
        registry.set_file("/debian/libc6.deb", &package);
        Self { registry, package }
    }

    fn publish(&self, version: &str, program_sha256: &str) {
        let mut recipe = serde_json::to_value(bundled("claude").unwrap()).unwrap();
        recipe["version"] = json!(version);
        recipe["downloads"] = json!({AMD64: {
            "source": format!("http://{}/vendor/claude", self.registry.host()),
            "sha256": program_sha256,
            "libraries": [{
                "source": format!("http://{}/debian/libc6.deb", self.registry.host()),
                "sha256": sha256(&self.package),
                "files": ["ld-linux-x86-64.so.2", "libc.so.6"],
            }],
        }});
        recipe["unavailable"] = json!({ARM64: "This stand-in has no build for it"});
        self.registry.set_artifacts(vec![Artifact {
            repository: "recipes/claude".into(),
            tag: "latest".into(),
            media: MEDIA_TYPE.into(),
            bytes: recipe.to_string().into_bytes(),
            signing: Signing::Registry,
            serving: Serving::Exact,
        }]);
    }

    async fn follow(&self, recipes: &Recipes) {
        let address = format!("{}/recipes", self.registry.host());
        recipes.use_registry(&address, &[self.registry.public_key()]).unwrap();
        assert_eq!(recipes.refresh("claude", SystemTime::now()).await, Refreshed::Updated);
    }
}

fn open(state: &Path) -> Recipes {
    Recipes::open(state, Trust::allowing(Arc::new(|| true))).allowing_loopback_for_tests()
}

fn placed(recipes: &Recipes, file: Option<&Path>) -> Option<Placed> {
    recipes.choose("claude", AMD64, file).unwrap().1
}

fn build(recipes: &Recipes) -> Build {
    let (chosen, placed) = recipes.choose("claude", AMD64, None).unwrap();
    let recipe = chosen.document.harness(AMD64).unwrap();
    recipes.build(&chosen, recipe, AMD64, placed.unwrap(), None).unwrap()
}

fn layout(build: &Build) -> LayoutFn {
    let libraries = build.libraries.clone().unwrap();
    Arc::new(move |bytes: &[u8]| {
        let mut files = vec![TarEntry::new("opt/claude/claude", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?];
        files.extend(libraries.entries(AMD64)?);
        Ok(ImageLayout::new(files, vec!["/opt/claude/claude".into()]))
    })
}

async fn images(state: &Path) -> (FakeEngine, RecipeImages) {
    let engine = FakeEngine::start(state).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    let images =
        RecipeImages::new(runtime, Arc::new(MemoryLedger::default()), BTreeSet::new()).trusting(Arc::new(|_| true));
    (engine, images)
}

async fn update(images: &RecipeImages, build: &Build) -> ImageUpdate {
    let passes: SmokeFn = Arc::new(|_| Box::pin(async { Vec::new() }));
    images
        .update(&build.recipe, &build.source, &layout(build), &passes)
        .await
}

fn reasons(update: ImageUpdate) -> Vec<String> {
    let ImageUpdate::Failed { reasons, .. } = update else {
        panic!("{update:?}");
    };
    reasons
}

fn cached(state: &Path) -> BTreeSet<String> {
    std::fs::read_dir(state.join("agent-programs")).map_or_default(|entries| {
        entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    })
}

#[tokio::test]
async fn nothing_downloads_until_the_owner_approves_the_vendor() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let recipes = open(state.path());
    vendor.follow(&recipes).await;
    assert!(recipes.approval("claude").is_none());
    assert!(placed(&recipes, None).is_none());
    let refused = recipes
        .approve("claude", "https://example.com/terms", SystemTime::now())
        .unwrap_err();
    assert!(refused.0.starts_with("Anthropic's terms are at "), "{}", refused.0);
    assert!(
        recipes
            .approve("nonsense", "https://example.com", SystemTime::now())
            .is_err()
    );
    assert!(placed(&recipes, None).is_none());
    let terms = recipes
        .view(AMD64)
        .programs
        .into_iter()
        .find(|program| program.id == "claude")
        .unwrap()
        .terms;
    recipes.approve("claude", &terms, SystemTime::now()).unwrap();
    assert!(matches!(placed(&recipes, None), Some(Placed::Download(_))));
    assert!(recipes.approval("codex").is_none(), "one approval is for one program");
    let reopened = open(state.path());
    assert_eq!(reopened.approval("claude").unwrap().terms, terms);
    reopened.withdraw("claude").unwrap();
    assert!(placed(&reopened, None).is_none());
}

fn approved(state: &Path) -> Recipes {
    let recipes = open(state);
    approve(&recipes);
    recipes
}

fn approve(recipes: &Recipes) {
    let known = wordperch_agents::recipes::programs::program("claude").unwrap();
    recipes.approve("claude", &known.terms, SystemTime::now()).unwrap();
}

#[tokio::test]
async fn an_approved_download_is_checked_and_built_with_its_libraries() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let recipes = approved(state.path());
    vendor.follow(&recipes).await;
    let (_engine, images) = images(state.path()).await;
    let first = build(&recipes);
    let ImageUpdate::Updated { image, .. } = update(&images, &first).await else {
        panic!("not built");
    };
    assert_eq!(images.verified("claude").await.unwrap(), image);
    let files = (layout(&first))(PROGRAM).unwrap().files;
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        ["opt/claude/claude", "lib64/ld-linux-x86-64.so.2", "lib/libc.so.6"]
    );
    let names = BTreeSet::from([sha256(PROGRAM), sha256(&vendor.package)]);
    assert_eq!(cached(state.path()), names);
    let folder = state.path().join("agent-programs");
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join(sha256(PROGRAM))), 0o600);

    std::fs::write(folder.join(sha256(&vendor.package)), b"changed on this server").unwrap();
    assert_eq!(
        (layout(&first))(PROGRAM).unwrap_err(),
        "A downloaded file changed on this server"
    );
    assert_eq!(update(&images, &first).await, ImageUpdate::Unchanged { image });
    recipes.withdraw("claude").unwrap();
    recipes.tidy().await;
    assert_eq!(cached(state.path()), BTreeSet::new());
}

#[tokio::test]
async fn a_program_is_downloaded_with_its_companion() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    let companion = b"synthetic companion archive";
    vendor.registry.set_file("/vendor/codex", PROGRAM);
    vendor.registry.set_file("/vendor/codex-code-mode-host", companion);
    let mut recipe = serde_json::to_value(bundled("codex").unwrap()).unwrap();
    recipe["version"] = json!("9.0.0");
    recipe["downloads"] = json!({AMD64: {
        "source": format!("http://{}/vendor/codex", vendor.registry.host()),
        "sha256": sha256(PROGRAM),
        "libraries": [],
        "companions": [{
            "name": "codex-code-mode-host",
            "source": format!("http://{}/vendor/codex-code-mode-host", vendor.registry.host()),
            "sha256": sha256(companion),
        }],
    }});
    recipe["unavailable"] = json!({ARM64: "This stand-in has no build for it"});
    vendor.registry.set_artifacts(vec![Artifact {
        repository: "recipes/codex".into(),
        tag: "latest".into(),
        media: MEDIA_TYPE.into(),
        bytes: recipe.to_string().into_bytes(),
        signing: Signing::Registry,
        serving: Serving::Exact,
    }]);
    let recipes = open(state.path());
    let known = wordperch_agents::recipes::programs::program("codex").unwrap();
    recipes.approve("codex", &known.terms, SystemTime::now()).unwrap();
    let address = format!("{}/recipes", vendor.registry.host());
    recipes.use_registry(&address, &[vendor.registry.public_key()]).unwrap();
    assert_eq!(recipes.refresh("codex", SystemTime::now()).await, Refreshed::Updated);

    let (chosen, placed) = recipes.choose("codex", AMD64, None).unwrap();
    let recipe = chosen.document.harness(AMD64).unwrap();
    let built = recipes.build(&chosen, recipe, AMD64, placed.unwrap(), None).unwrap();
    let ProgramSource::Supplied(supply) = &built.source else {
        panic!("not supplied");
    };
    for pin in &supply.extras {
        supply.cache.get(pin, &|_, _| ()).await.unwrap();
    }
    let Placed::Download(pin) = &supply.program else {
        panic!("not downloaded");
    };
    supply.cache.get(pin, &|_, _| ()).await.unwrap();
    assert_eq!(
        cached(state.path()),
        BTreeSet::from([sha256(PROGRAM), sha256(companion)])
    );
    assert_eq!(
        built.companions.unwrap().archives().unwrap(),
        [("codex-code-mode-host".to_owned(), companion.to_vec())]
    );
    recipes.tidy().await;
    assert_eq!(
        cached(state.path()),
        BTreeSet::from([sha256(PROGRAM), sha256(companion)])
    );
}

#[tokio::test]
async fn a_wrong_missing_or_oversized_download_keeps_the_running_image() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let recipes = approved(state.path());
    vendor.follow(&recipes).await;
    let (_engine, images) = images(state.path()).await;
    update(&images, &build(&recipes)).await;
    let running = images.verified("claude").await.unwrap();

    vendor.publish("9.1.0", &sha256(b"what the vendor published"));
    vendor.follow(&recipes).await;
    let next = build(&recipes);
    let wrong = reasons(update(&images, &next).await);
    assert_eq!(
        wrong,
        ["The program could not be fetched: The download doesn't match the recipe's checksum, so it was thrown away"]
    );
    vendor.registry.set_file("/vendor/claude", &vec![b'x'; 70_000]);
    let small = open(state.path()).downloading_at_most_for_tests(60_000);
    assert_eq!(
        reasons(update(&images, &build(&small)).await),
        ["The program could not be fetched: The download is larger than this server allows"]
    );
    assert_eq!(images.verified("claude").await.unwrap(), running);
    assert!(
        cached(state.path()).iter().all(|name| !name.starts_with("partial-")),
        "nothing half-downloaded stays"
    );
}

#[tokio::test]
async fn the_owners_own_file_is_used_before_a_download_of_the_same_version() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let recipes = approved(state.path());
    vendor.follow(&recipes).await;
    let own = state.path().join("claude");
    std::fs::write(&own, PROGRAM).unwrap();
    assert!(matches!(placed(&recipes, Some(&own)), Some(Placed::File(_))));
    std::fs::write(&own, b"an unknown program").unwrap();
    assert!(matches!(placed(&recipes, Some(&own)), Some(Placed::Download(_))));
}

#[tokio::test]
async fn plain_http_is_never_downloaded_outside_tests() {
    use wordperch_artifacts::download::{Downloader, Fault};
    let vendor = Vendor::start();
    let source = format!("http://{}/vendor/claude", vendor.registry.host());
    let mut out = Vec::new();
    let refused = Downloader::new()
        .unwrap()
        .fetch(&source, &sha256(PROGRAM), 1 << 20, &mut out, &|_, _| {})
        .await;
    assert_eq!(refused, Err(Fault::Address));
    assert_eq!(out.len(), 0);
}

fn plans(smoke: SmokeFn) -> PlanSource {
    Arc::new(move |_, _, hosting| {
        let (chosen, placed) = hosting.recipes.choose("claude", AMD64, None).unwrap();
        let recipe = chosen.document.harness(AMD64).unwrap();
        let Some(placed) = placed else {
            return vec![HarnessPlan::waiting(recipe.image_recipe().unwrap(), "Not approved")];
        };
        let build = hosting.recipes.build(&chosen, recipe, AMD64, placed, None).unwrap();
        vec![HarnessPlan {
            layout: layout(&build),
            recipe: build.recipe,
            source: build.source,
            smoke: Arc::clone(&smoke),
            unmanaged: false,
        }]
    })
}

async fn hosted(state: &Path, vendor: &Vendor, smoke: SmokeFn) -> (FakeEngine, AgentHost) {
    let engine = FakeEngine::start(state).unwrap();
    let recipes = open(state);
    vendor.follow(&recipes).await;
    let engines = Engines::at(vec![EngineSocket::private(engine.socket())]);
    let host = AgentHost::on(engines, Arc::new(|_| None), state, plans(smoke), recipes)
        .await
        .unwrap();
    (engine, host)
}

async fn allow(host: &AgentHost, approved: bool) {
    let terms = host.recipes.program("claude").unwrap().terms.to_string();
    let approval = t::AgentDownloadApproval { approved, terms };
    host.approve_download("claude", &approval).await.unwrap();
}

async fn claude(host: &AgentHost) -> t::HarnessReadiness {
    host.view().await.harnesses.into_iter().next().unwrap()
}

async fn until(host: &AgentHost, wanted: impl Fn(&t::HarnessReadiness) -> bool) -> t::HarnessReadiness {
    for _ in 0..500 {
        let seen = claude(host).await;
        if wanted(&seen) {
            return seen;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{:?}", claude(host).await);
}

fn at(phase: t::HarnessInstallPhase) -> impl Fn(&t::HarnessReadiness) -> bool {
    move |seen| seen.installing.as_ref().is_some_and(|install| install.phase == phase)
}

#[tokio::test]
async fn the_owner_sees_an_install_download_get_checked_and_finish() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    vendor.registry.hold_file("/vendor/claude", 6);
    let gate = Arc::new(tokio::sync::Semaphore::new(0));
    let opened = Arc::clone(&gate);
    let smoke: SmokeFn = Arc::new(move |_| {
        let gate = Arc::clone(&gate);
        Box::pin(async move {
            gate.acquire().await.unwrap().forget();
            Vec::new()
        })
    });
    let (_engine, host) = hosted(state.path(), &vendor, smoke).await;
    let ids: Vec<String> = host.view().await.harnesses.into_iter().map(|h| h.id).collect();
    assert_eq!(ids, ["claude", "codex", "opencode"]);
    assert!(claude(&host).await.installing.is_none());

    allow(&host, true).await;
    assert!(claude(&host).await.installing.is_some(), "it shows at once");
    let library = i64::try_from(vendor.package.len()).unwrap();
    let whole = library + i64::try_from(PROGRAM.len()).unwrap();
    let seen = until(&host, |seen| {
        seen.installing.as_ref().is_some_and(|install| install.total.is_some())
    })
    .await;
    let install = seen.installing.unwrap();
    assert_eq!(install.phase, t::HarnessInstallPhase::Downloading);
    assert_eq!((install.received, install.total), (Some(library + 6), Some(whole)));
    assert_eq!(seen.state, t::HarnessReadinessState::NotInstalled);

    vendor.registry.release_file("/vendor/claude");
    until(&host, at(t::HarnessInstallPhase::Checking)).await;
    opened.add_permits(1);
    let done = until(&host, |seen| seen.installing.is_none()).await;
    assert_eq!(done.state, t::HarnessReadinessState::Ready);
    assert_eq!(done.installed.as_deref(), Some("9.0.0"));
    host.close().await;
}

#[tokio::test]
async fn withdrawing_the_approval_stops_the_download_and_a_failure_says_why() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    vendor.registry.hold_file("/vendor/claude", 6);
    let passes: SmokeFn = Arc::new(|_| Box::pin(async { Vec::new() }));
    let (_engine, host) = hosted(state.path(), &vendor, passes).await;
    allow(&host, true).await;
    until(&host, at(t::HarnessInstallPhase::Downloading)).await;

    tokio::time::timeout(Duration::from_secs(5), allow(&host, false))
        .await
        .expect("the download is stopped, not waited for");
    let stopped = claude(&host).await;
    assert!(stopped.installing.is_none());
    assert!(stopped.last_check.is_none(), "stopping is not a failure");
    assert_eq!(cached(state.path()), BTreeSet::new());

    vendor.registry.set_file("/vendor/claude", b"something else entirely");
    vendor.registry.release_file("/vendor/claude");
    allow(&host, true).await;
    let failed = until(&host, |seen| seen.installing.is_none()).await;
    let check = failed.last_check.unwrap();
    assert_eq!(check.outcome, t::HarnessCheckOutcome::Failed);
    assert!(check.reasons.unwrap()[0].contains("checksum"));
    host.close().await;
}

#[tokio::test]
async fn an_install_cancelled_while_it_is_checked_leaves_no_image() {
    let (state, vendor) = (tempfile::tempdir().unwrap(), Vendor::start());
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let recipes = approved(state.path());
    vendor.follow(&recipes).await;
    let (_engine, images) = images(state.path()).await;
    let build = build(&recipes);
    let installs = Arc::new(Installs::default());
    let stopping = Arc::clone(&installs);
    let smoke: SmokeFn = Arc::new(move |_| {
        assert_eq!(stopping.phases(), BTreeMap::from([("claude".into(), Phase::Checking)]));
        stopping.cancel("claude");
        Box::pin(async { Vec::new() })
    });
    let install = installs.start("claude");
    let ended = images
        .install(&build.recipe, &build.source, &layout(&build), &smoke, &install)
        .await;
    assert_eq!(ended, ImageUpdate::Cancelled);
    assert!(images.verified("claude").await.is_err());
    assert!(installs.phases().is_empty());
}

#[test]
fn a_program_asked_for_twice_installs_once_and_can_be_queued_again() {
    let installs = Arc::new(Installs::default());
    assert!(installs.queue("claude"));
    assert!(!installs.queue("claude"));
    assert_eq!(installs.phases(), BTreeMap::from([("claude".into(), Phase::Waiting)]));
    let install = installs.start("claude");
    install.reach(Phase::Building);
    installs.cancel("claude");
    assert!(installs.phases().is_empty());
    assert!(installs.queue("claude"));
    drop(install);
    assert_eq!(installs.phases(), BTreeMap::from([("claude".into(), Phase::Waiting)]));
    assert_eq!(installs.finished(), 1);
}
