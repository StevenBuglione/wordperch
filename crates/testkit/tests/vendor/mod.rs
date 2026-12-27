#![allow(dead_code, reason = "each test file uses part of it")]

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::json;
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::host::{AgentHost, PlanSource};
use wordperch_agents::images::{ImageLayout, LayoutFn, SmokeFn};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::bundled;
use wordperch_agents::recipes::document::{AMD64, ARM64, MEDIA_TYPE};
use wordperch_agents::recipes::fetch::Refreshed;
use wordperch_agents::recipes::supply::Build;
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::{TarEntry, write};
use wordperch_agents::updates::HarnessPlan;
use wordperch_testkit::engine::FakeEngine;
use wordperch_testkit::registry::{Artifact, Registry, Serving, Signing};

pub(crate) const PROGRAM: &[u8] = b"synthetic program";
pub(crate) const COMPANION: &[u8] = b"synthetic companion";

pub(crate) fn debian_package(libraries: &[(&str, &[u8])]) -> Vec<u8> {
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

pub(crate) struct Vendor {
    pub(crate) registry: Registry,
    pub(crate) package: Vec<u8>,
}

impl Vendor {
    pub(crate) fn start() -> Self {
        let registry = Registry::start(Vec::new()).unwrap();
        let package = debian_package(&[
            ("ld-linux-x86-64.so.2", b"synthetic loader"),
            ("libc.so.6", b"synthetic libc"),
        ]);
        registry.set_file("/vendor/claude", PROGRAM);
        registry.set_file("/debian/libc6.deb", &package);
        Self { registry, package }
    }

    pub(crate) fn publish(&self, version: &str, program_sha256: &str) {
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
        self.offer("claude", recipe);
    }

    pub(crate) fn publish_chatgpt(&self, version: &str) {
        self.registry.set_file("/vendor/codex", PROGRAM);
        self.registry.set_file("/vendor/codex-companion", COMPANION);
        let mut recipe = serde_json::to_value(bundled("codex").unwrap()).unwrap();
        let name = recipe["downloads"][AMD64]["companions"][0]["name"].clone();
        recipe["version"] = json!(version);
        recipe["downloads"] = json!({AMD64: {
            "source": format!("http://{}/vendor/codex", self.registry.host()),
            "sha256": sha256(PROGRAM),
            "libraries": [],
            "companions": [{
                "name": name,
                "source": format!("http://{}/vendor/codex-companion", self.registry.host()),
                "sha256": sha256(COMPANION),
            }],
        }});
        self.offer("codex", recipe);
    }

    fn offer(&self, program: &str, mut recipe: serde_json::Value) {
        recipe["unavailable"] = json!({ARM64: "This stand-in has no build for it"});
        self.registry.set_artifacts(vec![Artifact {
            repository: format!("recipes/{program}"),
            tag: "latest".into(),
            media: MEDIA_TYPE.into(),
            bytes: recipe.to_string().into_bytes(),
            signing: Signing::Registry,
            serving: Serving::Exact,
        }]);
    }

    pub(crate) async fn follow(&self, program: &str, recipes: &Recipes) {
        let address = format!("{}/recipes", self.registry.host());
        recipes.use_registry(&address, &[self.registry.public_key()]).unwrap();
        assert_eq!(recipes.refresh(program, SystemTime::now()).await, Refreshed::Updated);
    }
}

pub(crate) fn open(state: &Path) -> Recipes {
    Recipes::open(state, Trust::allowing(Arc::new(|| true))).allowing_loopback_for_tests()
}

pub(crate) fn layout(program: &str, build: &Build) -> LayoutFn {
    let libraries = build.libraries.clone();
    let companions = build.companions.clone();
    let folder = format!("opt/{program}");
    let path = format!("{folder}/{program}");
    Arc::new(move |bytes: &[u8]| {
        let mut files = vec![TarEntry::new(&path, Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?];
        if let Some(libraries) = &libraries {
            files.extend(libraries.entries(AMD64)?);
        }
        if let Some(companions) = &companions {
            for (name, companion) in companions.archives()? {
                files.push(TarEntry::new(&format!("{folder}/{name}"), Some(companion), 0o755).map_err(|e| e.0)?);
            }
        }
        Ok(ImageLayout::new(files, vec![format!("/{path}")]))
    })
}

pub(crate) fn plans(program: &'static str, smoke: SmokeFn) -> PlanSource {
    Arc::new(move |_, _, hosting| {
        let (chosen, placed) = hosting.recipes.choose(program, AMD64, None).unwrap();
        let recipe = chosen.document.harness(AMD64).unwrap();
        let Some(placed) = placed else {
            return vec![HarnessPlan::waiting(recipe.image_recipe().unwrap(), "Not approved")];
        };
        let build = hosting.recipes.build(&chosen, recipe, AMD64, placed, None).unwrap();
        vec![HarnessPlan {
            layout: layout(program, &build),
            recipe: build.recipe,
            source: build.source,
            smoke: Arc::clone(&smoke),
            helper: wordperch_agents::updates::no_helper(),
            unmanaged: false,
        }]
    })
}

pub(crate) fn open_reviewed(state: &Path, vendor: &Vendor) -> Recipes {
    let trust = Trust::default().with_wordperch_keys_for_tests(vendor.registry.keys());
    Recipes::open(state, trust).allowing_loopback_for_tests()
}

pub(crate) async fn hosted(state: &Path, vendor: &Vendor, smoke: SmokeFn) -> (FakeEngine, AgentHost) {
    hosted_with(state, vendor, smoke, open(state)).await
}

pub(crate) async fn hosted_with(
    state: &Path,
    vendor: &Vendor,
    smoke: SmokeFn,
    recipes: Recipes,
) -> (FakeEngine, AgentHost) {
    hosted_for("claude", state, vendor, smoke, recipes).await
}

pub(crate) async fn hosted_for(
    program: &'static str,
    state: &Path,
    vendor: &Vendor,
    smoke: SmokeFn,
    recipes: Recipes,
) -> (FakeEngine, AgentHost) {
    let engine = FakeEngine::start(state).unwrap();
    vendor.follow(program, &recipes).await;
    let engines = Engines::at(vec![EngineSocket::private(engine.socket())]);
    let host = AgentHost::on(engines, Arc::new(|_| None), state, plans(program, smoke), recipes)
        .await
        .unwrap();
    (engine, host)
}
