#![cfg(test)]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use serde_json::{Value, json};
use wordperch_agents::recipes::book::{Chosen, NOT_REVIEWED, Origin, Recipes, Trust};
use wordperch_agents::recipes::bundled;
use wordperch_agents::recipes::document::{AMD64, ARM64, MEDIA_TYPE};
use wordperch_agents::recipes::fetch::Refreshed;
use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_testkit::registry::{Artifact, Registry, Serving, Signing};

fn registry() -> Registry {
    Registry::start(Vec::new()).unwrap()
}

fn recipe(version: &str, revision: u32) -> Value {
    let mut recipe = serde_json::to_value(bundled("claude").unwrap()).unwrap();
    recipe["version"] = json!(version);
    recipe["revision"] = json!(revision);
    recipe
}

fn artifact(recipe: &Value, signing: Signing) -> Artifact {
    Artifact {
        repository: "recipes/claude".into(),
        tag: "latest".into(),
        media: MEDIA_TYPE.into(),
        bytes: recipe.to_string().into_bytes(),
        signing,
        serving: Serving::Exact,
    }
}

fn publish(registry: &Registry, recipe: &Value) {
    registry.set_artifacts(vec![artifact(recipe, Signing::Registry)]);
}

fn everything() -> Trust {
    Trust::allowing(Arc::new(|| true))
}

fn open(state: &Path, trust: Trust) -> Recipes {
    Recipes::open(state, trust).allowing_loopback_for_tests()
}

fn following(state: &Path, registry: &Registry, trust: Trust) -> Recipes {
    let recipes = open(state, trust);
    let address = format!("{}/recipes", registry.host());
    recipes.use_registry(&address, &[registry.public_key()]).unwrap();
    recipes
}

async fn refresh(recipes: &Recipes) -> Refreshed {
    recipes.refresh("claude", SystemTime::now()).await
}

async fn kept(recipes: &Recipes) -> String {
    let before = version(recipes);
    let Refreshed::Kept(problem) = refresh(recipes).await else {
        panic!("the recipe was taken");
    };
    assert_eq!(version(recipes), before, "{problem}");
    assert_eq!(recipes.last_fetch("claude").problem.as_ref(), Some(&problem));
    problem
}

fn chosen(recipes: &Recipes) -> Chosen {
    recipes.chosen("claude", AMD64).unwrap()
}

fn version(recipes: &Recipes) -> (String, u32) {
    let document = chosen(recipes).document;
    (document.version, document.revision)
}

#[tokio::test]
async fn without_a_registry_only_the_bundled_recipes_are_used() {
    let state = tempfile::tempdir().unwrap();
    let recipes = open(state.path(), everything());
    assert_eq!(refresh(&recipes).await, Refreshed::Off);
    assert_eq!(chosen(&recipes).origin, Origin::Bundled);
    assert_eq!(
        std::fs::read_dir(state.path()).unwrap().count(),
        0,
        "nothing is written"
    );
}

#[tokio::test]
async fn a_signed_newer_recipe_is_used_and_survives_a_restart() {
    let (state, registry) = (tempfile::tempdir().unwrap(), registry());
    let recipes = following(state.path(), &registry, everything());
    publish(&registry, &recipe("9.0.0", 1));
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    assert_eq!(version(&recipes), ("9.0.0".into(), 1));
    assert_eq!(chosen(&recipes).origin, Origin::OwnerKey(registry.key_id()));
    assert!(!chosen(&recipes).origin.reviewed());
    assert_eq!(refresh(&recipes).await, Refreshed::Unchanged);
    publish(&registry, &recipe("9.0.0", 2));
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    let known: Vec<(String, u32)> = recipes
        .known("claude")
        .into_iter()
        .map(|known| (known.document.version, known.document.revision))
        .collect();
    let bundled = bundled("claude").unwrap();
    assert_eq!(
        known,
        [
            ("9.0.0".into(), 2),
            ("9.0.0".into(), 1),
            (bundled.version.clone(), bundled.revision)
        ]
    );
    let reopened = open(state.path(), everything());
    assert_eq!(version(&reopened), ("9.0.0".into(), 2));
    let mode = std::os::unix::fs::PermissionsExt::mode(
        &std::fs::metadata(state.path().join("agent-recipes.json"))
            .unwrap()
            .permissions(),
    );
    assert_eq!(mode & 0o777, 0o600);
    reopened.forget_registry().unwrap();
    assert_eq!(chosen(&reopened).origin, Origin::Bundled);
}

#[tokio::test]
async fn unsigned_forged_and_damaged_recipes_are_refused() {
    let (state, registry) = (tempfile::tempdir().unwrap(), registry());
    let recipes = following(state.path(), &registry, everything());
    for signing in [Signing::Unsigned, Signing::Foreign, Signing::Flipped, Signing::Another] {
        registry.set_artifacts(vec![artifact(&recipe("9.0.0", 1), signing)]);
        assert_eq!(
            kept(&recipes).await,
            "The recipe isn't signed by a key you trust for this registry",
            "{signing:?}"
        );
    }
    let mut tampered = artifact(&recipe("9.0.0", 1), Signing::Registry);
    tampered.serving = Serving::Tampered;
    registry.set_artifacts(vec![tampered]);
    assert_eq!(
        kept(&recipes).await,
        "The download doesn't match the digest the registry signed"
    );
    let mut other = artifact(&recipe("9.0.0", 1), Signing::Registry);
    other.media = "application/wasm".into();
    registry.set_artifacts(vec![other]);
    assert_eq!(
        kept(&recipes).await,
        "The registry holds something other than a recipe this WordPerch reads"
    );
    let mut large = recipe("9.0.0", 1);
    large["unavailable"] = json!({"padding": "x".repeat(70_000)});
    publish(&registry, &large);
    assert_eq!(kept(&recipes).await, "The recipe is larger than 64 KB");
    registry.set_artifacts(Vec::new());
    assert_eq!(kept(&recipes).await, "The registry has no recipe for this program");
}

#[tokio::test]
async fn older_changed_and_too_new_recipes_are_refused_and_the_last_good_one_stays() {
    let (state, registry) = (tempfile::tempdir().unwrap(), registry());
    let recipes = following(state.path(), &registry, everything());
    publish(&registry, &recipe("1.0.0", 1));
    assert!(kept(&recipes).await.contains("older than 2.1.337, revision 1"));
    publish(&registry, &recipe("9.0.0", 2));
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    for older in [recipe("8.9.9", 7), recipe("9.0.0", 1)] {
        publish(&registry, &older);
        assert!(kept(&recipes).await.contains("older than 9.0.0, revision 2"));
    }
    let mut changed = recipe("9.0.0", 2);
    changed["hosts"] = json!(["claude.ai"]);
    publish(&registry, &changed);
    assert!(kept(&recipes).await.contains("without a new revision"));
    let mut newer = recipe("9.1.0", 1);
    newer["minimumWordperch"] = json!("99.0.0");
    publish(&registry, &newer);
    assert!(kept(&recipes).await.contains("needs WordPerch 99.0.0 or newer"));
    newer["format"] = json!(2);
    publish(&registry, &newer);
    assert!(kept(&recipes).await.contains("uses format 2"));
    let mut codex = serde_json::to_value(bundled("codex").unwrap()).unwrap();
    codex["version"] = json!("9.9.9");
    publish(&registry, &codex);
    assert_eq!(kept(&recipes).await, "The recipe is for codex, not claude");
    assert_eq!(version(&recipes), ("9.0.0".into(), 2));
}

#[tokio::test]
async fn an_owners_key_counts_only_while_unreviewed_recipes_are_allowed() {
    let (state, registry) = (tempfile::tempdir().unwrap(), registry());
    publish(&registry, &recipe("9.0.0", 1));
    let strict = following(state.path(), &registry, Trust::default());
    assert_eq!(kept(&strict).await, NOT_REVIEWED);

    let allowed = Arc::new(AtomicBool::new(true));
    let setting = Arc::clone(&allowed);
    let recipes = open(
        state.path(),
        Trust::allowing(Arc::new(move || setting.load(Ordering::SeqCst))),
    );
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    let signed = chosen(&recipes).signed().unwrap();
    assert!(recipes.trusts(&signed));
    allowed.store(false, Ordering::SeqCst);
    assert_eq!(chosen(&recipes).origin, Origin::Bundled);
    assert!(!recipes.trusts(&signed), "an image built from it is refused too");

    let raw = decode_key(&registry.public_key()).unwrap();
    let keys = Keys::from([(key_id(&raw), raw.to_vec())]);
    let shipped = open(state.path(), Trust::default().with_wordperch_keys_for_tests(keys));
    assert_eq!(chosen(&shipped).origin, Origin::WordPerchKey(registry.key_id()));
    assert_eq!(refresh(&shipped).await, Refreshed::Unchanged);
}

#[tokio::test]
async fn a_recipe_is_forgotten_with_the_key_or_registry_that_signed_it() {
    let (state, registry, other) = (tempfile::tempdir().unwrap(), registry(), registry());
    publish(&registry, &recipe("9.0.0", 1));
    let recipes = following(state.path(), &registry, everything());
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    let address = format!("{}/recipes", registry.host());
    recipes.use_registry(&address, &[other.public_key()]).unwrap();
    assert_eq!(chosen(&recipes).origin, Origin::Bundled);
    recipes
        .use_registry(&address, &[other.public_key(), registry.public_key()])
        .unwrap();
    assert_eq!(version(&recipes).0, "9.0.0");
    recipes
        .use_registry("ghcr.io/example/recipes", &[registry.public_key()])
        .unwrap();
    assert_eq!(chosen(&recipes).origin, Origin::Bundled);
}

#[test]
fn a_registry_needs_an_address_and_cosign_keys() {
    let state = tempfile::tempdir().unwrap();
    let recipes = open(state.path(), everything());
    let key = [registry().public_key()];
    for address in ["", "recipes", "https://ghcr.io/example/recipes", "me:pw@ghcr.io/x"] {
        let refused = recipes.use_registry(address, &key).unwrap_err();
        assert!(refused.0.starts_with("Enter an OCI registry's address"), "{address}");
    }
    assert!(recipes.use_registry("ghcr.io/example/recipes", &[]).is_err());
    let garbage = recipes.use_registry("ghcr.io/example/recipes", &["nonsense".into()]);
    assert!(garbage.unwrap_err().0.contains("cosign public key"));
    assert_eq!(recipes.registry(), None);
}

#[tokio::test]
async fn a_recipe_without_this_processor_leaves_the_one_that_has_it() {
    let (state, registry) = (tempfile::tempdir().unwrap(), registry());
    let mut only_amd64 = recipe("9.0.0", 1);
    only_amd64["downloads"].as_object_mut().unwrap().remove(ARM64);
    only_amd64["unavailable"] = json!({ARM64: "Anthropic published no build for it"});
    publish(&registry, &only_amd64);
    let recipes = following(state.path(), &registry, everything());
    assert_eq!(refresh(&recipes).await, Refreshed::Updated);
    assert_eq!(chosen(&recipes).document.version, "9.0.0");
    let arm = recipes.chosen("claude", ARM64).unwrap();
    assert_eq!(arm.origin, Origin::Bundled);
    let platforms: BTreeSet<&String> = arm.document.downloads.keys().collect();
    assert_eq!(platforms.len(), 2);
}
