//! A plugin made with the `wordperch-plugin` SDK (plugins/sdk/rust) and packed by its command (#269, slice 1): the
//! `minimal` fixture writes only `start`, so every other export is the SDK's empty one. It loads in wasmtime 51
//! through the bindings, and each export answers as the SDK documents.
#![allow(clippy::expect_used)]

use std::path::PathBuf;

use sha2::{Digest, Sha256};
use wasmtime::component::{HasSelf, Linker};
use wasmtime::{Engine, Store};
use wordperch_plugins::bindings::WordperchPlugin;
use wordperch_plugins::bindings::exports::wordperch::plugin::assistants::Passage;
use wordperch_plugins::bindings::exports::wordperch::plugin::endpoints::Request;
use wordperch_plugins::bindings::exports::wordperch::plugin::hooks::{EventBook, HookFailure, ReaderEvent};
use wordperch_plugins::bindings::exports::wordperch::plugin::views::{ViewAction, ViewRequest};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, BookQuery, Caller, Method};
use wordperch_plugins::bindings::wordperch::plugin::{log, types};
use wordperch_plugins::engine;

#[derive(Default)]
struct Host {
    logged: Vec<String>,
}

impl types::Host for Host {}

impl log::Host for Host {
    fn info(&mut self, message: String) -> impl Future<Output = wasmtime::Result<()>> {
        self.logged.push(format!("info {message}"));
        std::future::ready(Ok(()))
    }

    fn warn(&mut self, message: String) -> impl Future<Output = wasmtime::Result<()>> {
        self.logged.push(format!("warn {message}"));
        std::future::ready(Ok(()))
    }
}

/// The committed package, after checking it against the digest `plugins/fixtures/build` recorded.
fn minimal_bytes() -> Vec<u8> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures");
    let bytes = std::fs::read(fixtures.join("minimal/minimal.wasm")).expect("the minimal fixture");
    let sums = std::fs::read_to_string(fixtures.join("SHA256SUMS")).expect("SHA256SUMS");
    let recorded = sums
        .lines()
        .find(|line| line.ends_with("  minimal/minimal.wasm"))
        .expect("the fixture's digest");
    let digest = wordperch_crypto::tokens::to_hex(&Sha256::digest(&bytes));
    assert_eq!(
        &recorded[..64],
        digest,
        "minimal.wasm differs from SHA256SUMS; rebuild with plugins/fixtures/build"
    );
    bytes
}

async fn start(engine: &Engine) -> (Store<Host>, WordperchPlugin) {
    let component = engine::compile(engine, &minimal_bytes()).expect("the fixture compiles");
    let mut linker = Linker::<Host>::new(engine);
    types::add_to_linker::<_, HasSelf<Host>>(&mut linker, |state| state).expect("types");
    log::add_to_linker::<_, HasSelf<Host>>(&mut linker, |state| state).expect("log");
    let mut store = Store::new(engine, Host::default());
    store.set_fuel(1_000_000_000).expect("fuel");
    store.set_epoch_deadline(1_000);
    let plugin = WordperchPlugin::instantiate_async(&mut store, &component, &linker)
        .await
        .expect("the fixture instantiates");
    (store, plugin)
}

fn owner() -> Caller {
    Caller {
        role: Access::Owner,
        reader_id: None,
    }
}

fn query() -> BookQuery {
    BookQuery {
        title: "Emma".into(),
        authors: Vec::new(),
        isbn: None,
        language: None,
    }
}

#[tokio::test]
async fn every_export_the_plugin_doesnt_write_answers_emptily() {
    let engine = engine::engine().expect("engine");
    let (mut store, plugin) = start(&engine).await;
    let started = plugin
        .wordperch_plugin_plugin()
        .call_start(&mut store)
        .await
        .expect("no trap");
    let contributions = started.expect("started");
    assert!(contributions.endpoints.is_empty() && contributions.views.is_empty() && contributions.schedules.is_empty());
    assert_eq!(store.data().logged, ["info minimal started"]);

    let request = Request {
        method: Method::Get,
        path: "x".into(),
        caller: owner(),
        path_parameters: Vec::new(),
        query: Vec::new(),
        body: None,
    };
    let handled = plugin
        .wordperch_plugin_endpoints()
        .call_handle(&mut store, &request)
        .await;
    assert_eq!(
        handled.expect("no trap").expect_err("no handler"),
        "no handler for GET x"
    );

    let views = plugin.wordperch_plugin_views();
    let view_request = ViewRequest {
        caller: owner(),
        book: None,
        book_id: None,
        href: None,
    };
    let rendered = views
        .call_render(&mut store, "v", &view_request)
        .await
        .expect("no trap");
    assert_eq!(rendered, Ok(None));
    let action = ViewAction {
        action: "a".into(),
        request: view_request,
        on: Some(true),
        value: None,
    };
    assert_eq!(
        views.call_act(&mut store, "v", &action).await.expect("no trap"),
        Ok(None)
    );

    hooks_metadata_and_assistants(&mut store, &plugin).await;

    let ticked = plugin
        .wordperch_plugin_schedules()
        .call_tick(&mut store, "t")
        .await
        .expect("no trap");
    assert_eq!(ticked, Ok(()));
    plugin
        .wordperch_plugin_plugin()
        .call_stop(&mut store)
        .await
        .expect("no trap");
}

/// The hook, metadata and assistant exports, which the fixture doesn't write either.
async fn hooks_metadata_and_assistants(store: &mut Store<Host>, plugin: &WordperchPlugin) {
    let event = ReaderEvent {
        id: "e1".into(),
        kind: "book.finished".into(),
        at: 1,
        book: EventBook {
            id: "b1".into(),
            title: "Emma".into(),
            authors: Vec::new(),
        },
        chapter: None,
        highlight: None,
        quiz: None,
        text_withheld: false,
    };
    let delivered = plugin
        .wordperch_plugin_hooks()
        .call_deliver(&mut *store, "h", &event)
        .await;
    let HookFailure {
        message,
        retry,
        retry_after_seconds,
    } = delivered.expect("no trap").expect_err("no hook");
    assert_eq!(
        (message.as_str(), retry, retry_after_seconds),
        ("The plugin has no hook h.", false, None)
    );

    let found = plugin
        .wordperch_plugin_metadata()
        .call_lookup(&mut *store, "m", &query())
        .await;
    assert!(found.expect("no trap").expect("no failure").is_empty());

    let assistants = plugin.wordperch_plugin_assistants();
    assert!(!assistants.call_ready(&mut *store, "a").await.expect("no trap"));
    let passage = Passage {
        href: "c1.xhtml".into(),
        text: "It was a truth.".into(),
    };
    let question = assistants
        .call_study_question(&mut *store, "a", &passage)
        .await
        .expect("no trap");
    assert_eq!(question.expect_err("no assistant"), "no assistant a");
    let summary = assistants
        .call_chapter_summary(&mut *store, "a", &passage, "en")
        .await
        .expect("no trap");
    assert_eq!(summary.expect_err("no assistant"), "no assistant a");
}

#[test]
fn an_sdk_plugin_imports_only_what_it_calls() {
    let engine = engine::engine().expect("engine");
    let component = engine::compile(&engine, &minimal_bytes()).expect("the fixture compiles");
    let imports: Vec<String> = component
        .component_type()
        .imports(&engine)
        .map(|(name, _)| name.to_owned())
        .collect();
    assert_eq!(imports, ["wordperch:plugin/log@2.0.0", "wordperch:plugin/types@2.0.0"]);
}
