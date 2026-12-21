#![cfg(test)]

use std::sync::Arc;
use std::time::SystemTime;

use wordperch_agents::recipes::book::{Origin, Recipes, Trust};
use wordperch_agents::recipes::document::AMD64;
use wordperch_agents::recipes::fetch::Refreshed;

fn setting(name: &str) -> String {
    std::env::var(name).expect("tests/integration/agent_recipes.py sets this")
}

struct Server {
    recipes: Recipes,
    host: String,
    key: String,
}

impl Server {
    async fn take(&self, folder: &str) -> Refreshed {
        let address = format!("{}/{folder}", self.host);
        self.recipes
            .use_registry(&address, std::slice::from_ref(&self.key))
            .unwrap();
        self.recipes.refresh("claude", SystemTime::now()).await
    }

    async fn refused(&self, folder: &str) -> String {
        let Refreshed::Kept(problem) = self.take(folder).await else {
            panic!("{folder} was taken");
        };
        problem
    }

    fn version(&self) -> (String, u32) {
        let document = self.recipes.chosen("claude", AMD64).unwrap().document;
        (document.version, document.revision)
    }
}

fn server(state: &std::path::Path) -> Server {
    Server {
        recipes: Recipes::open(state, Trust::allowing(Arc::new(|| true))).allowing_loopback_for_tests(),
        host: setting("WORDPERCH_LIVE_REGISTRY"),
        key: setting("WORDPERCH_LIVE_KEY"),
    }
}

#[tokio::test]
#[ignore = "needs a real registry and cosign; run tests/integration/agent_recipes.py"]
async fn recipes_published_with_the_standard_tools_are_checked_and_used() {
    let state = tempfile::tempdir().unwrap();
    let server = server(state.path());
    let bundled = server.version();
    for (folder, problem) in [
        ("unsigned", "isn't signed by a key you trust"),
        ("other-key", "isn't signed by a key you trust"),
        ("older", "older than"),
        ("too-new", "uses format 2"),
        ("needs-newer", "needs WordPerch 99.0.0 or newer"),
        ("weaker", "asks for more memory or processes than this WordPerch allows"),
        ("missing", "The registry has no recipe for this program"),
    ] {
        let said = server.refused(folder).await;
        assert!(said.contains(problem), "{folder}: {said}");
        assert_eq!(server.version(), bundled, "{folder}");
    }
    assert_eq!(server.take("good").await, Refreshed::Updated);
    assert_eq!(server.version(), ("99.0.0".to_owned(), 1));
    let origin = server.recipes.chosen("claude", AMD64).unwrap().origin;
    assert!(matches!(origin, Origin::OwnerKey(_)), "{origin:?}");
    assert_eq!(server.take("good").await, Refreshed::Unchanged);
}

#[tokio::test]
#[ignore = "needs a real registry and cosign; run tests/integration/agent_recipes.py"]
async fn a_moved_tag_updates_the_recipe_and_never_takes_it_back() {
    let state = tempfile::tempdir().unwrap();
    let server = server(state.path());
    assert_eq!(server.take("moving").await, Refreshed::Updated);
    let first = server.version();
    let moved = std::process::Command::new(setting("WORDPERCH_LIVE_MOVE"))
        .arg("99.1.0")
        .status();
    assert!(moved.unwrap().success());
    assert_eq!(server.take("moving").await, Refreshed::Updated);
    assert_eq!(server.version(), ("99.1.0".to_owned(), 1));
    let moved = std::process::Command::new(setting("WORDPERCH_LIVE_MOVE"))
        .arg("99.0.0")
        .status();
    assert!(moved.unwrap().success());
    assert!(server.refused("moving").await.contains("older than 99.1.0"));
    assert!(server.version() > first);
}
