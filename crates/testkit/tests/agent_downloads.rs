#![cfg(test)]

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::json;
use wordperch_agents::cache::Placed;
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::images::{ImageLayout, ImageUpdate, LayoutFn, MemoryLedger, RecipeImages, SmokeFn};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::bundled;
use wordperch_agents::recipes::document::{AMD64, ARM64, MEDIA_TYPE};
use wordperch_agents::recipes::fetch::Refreshed;
use wordperch_agents::recipes::supply::Build;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::{TarEntry, write};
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
        ["The program could not be fetched: The download doesn't match the recipe's SHA-256, so it was thrown away"]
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
        .fetch(&source, &sha256(PROGRAM), 1 << 20, &mut out)
        .await;
    assert_eq!(refused, Err(Fault::Address));
    assert_eq!(out.len(), 0);
}
