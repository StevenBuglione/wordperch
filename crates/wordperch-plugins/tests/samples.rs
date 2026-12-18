//! The plugin kit's samples rewritten as WebAssembly components on the SDK (#269, slice 5), in the host, as Kotlin's
//! `PluginKitSamplesTest` saw the JVM samples: Hello Assistant installs, waits for approval and then writes grounded
//! study questions and summaries, and its three views keep each reader's choices under their own `reader/<id>/` rows;
//! Hello Library and Hello Provider install and start. The two test-only contract components, Hello Library's library
//! provider and Hello Provider's AI provider, run in wasmtime against stand-ins of their worlds' imports.
#![allow(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::Lab;
use wordperch_api::types::PluginStatus;
use wordperch_plugins::bindings::exports::wordperch::plugin::assistants::Passage;
use wordperch_plugins::bindings::exports::wordperch::plugin::views::{ViewAction, ViewRequest};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Caller as WitCaller};
use wordperch_plugins::{CALL_TIMEOUT, Caller, RENDER_TIMEOUT, Running};

/// Readers' ids for these tests (the `5eef5000-` seed prefix).
const ADA: &str = "5eef5000-0000-4000-8000-0000000000ad";
const BEN: &str = "5eef5000-0000-4000-8000-0000000000be";
const ASSISTANT: &str = "hello-assistant";
const TEXT: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";

/// A committed sample package, checked against the digest `plugins/fixtures/build` recorded.
fn sample(dir: &str, id: &str) -> Arc<[u8]> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures");
    let file = format!("../samples-rs/{dir}/{id}.wasm");
    let bytes = std::fs::read(fixtures.join(&file)).expect("the sample");
    let sums = std::fs::read_to_string(fixtures.join("SHA256SUMS")).expect("SHA256SUMS");
    let line = sums
        .lines()
        .find(|line| line.ends_with(&format!("  {file}")))
        .expect("its digest");
    assert_eq!(
        &line[..64],
        wordperch_plugins::package::sha256(&bytes),
        "{file} differs from SHA256SUMS"
    );
    bytes.into()
}

async fn install(lab: &Lab, id: &str, permissions: &[&str]) -> Arc<Running> {
    let info = lab.host.install(sample(id, id)).await.unwrap();
    assert_eq!(info.status, PluginStatus::AwaitingApproval, "{id} waits for the owner");
    let permissions: Vec<String> = permissions.iter().map(|p| (*p).to_owned()).collect();
    let info = lab.host.approve(id, &permissions).await.unwrap();
    assert_eq!((info.status, info.problem), (PluginStatus::Active, None), "{id}");
    lab.host.plugin(id).expect("running")
}

fn ada() -> Caller {
    Caller::Reader(ADA.into())
}

fn request(book: Option<&str>, href: Option<&str>) -> ViewRequest {
    ViewRequest {
        caller: WitCaller {
            role: Access::Reader,
            reader_id: None,
        },
        book: None,
        book_id: book.map(str::to_owned),
        href: href.map(str::to_owned),
    }
}

async fn act(running: &Running, caller: &Caller, view: &str, action: &str, on: Option<bool>) -> String {
    let action = ViewAction {
        action: action.into(),
        request: request(Some("b1"), Some("chapter-2.xhtml")),
        on,
        value: None,
    };
    running
        .act(caller, view, action, CALL_TIMEOUT)
        .await
        .unwrap()
        .expect("a tree")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_assistant_quotes_the_passage_and_keeps_each_readers_choices() {
    let lab = Lab::new(|_| {});
    let running = install(&lab, ASSISTANT, &["text:read", "storage"]).await;
    let contributions = running.contributions();
    assert_eq!(contributions.views.len(), 3);
    assert_eq!(contributions.reading_assistants.len(), 1);

    assert!(running.ready(&ada(), ASSISTANT, CALL_TIMEOUT).await.unwrap());
    let passage = Passage {
        href: "chapter-1.xhtml".into(),
        text: TEXT.into(),
    };
    let question = running
        .study_question(&ada(), ASSISTANT, &passage, CALL_TIMEOUT)
        .await
        .unwrap();
    assert_eq!(question.quote, "Mara left the old iron key with Jory beside the river");
    let summary = running
        .chapter_summary(&ada(), ASSISTANT, &passage, "en", CALL_TIMEOUT)
        .await
        .unwrap();
    assert!(TEXT.contains(&summary.quote));

    let page = act(&running, &ada(), "study-style", "summaries", Some(true)).await;
    assert!(page.contains(r#""action":"summaries","on":true"#), "{page}");
    act(&running, &ada(), "book-study", "study", Some(true)).await;
    act(&running, &Caller::Owner, "book-study", "study", Some(true)).await;
    let sheet = act(&running, &ada(), "chapter-review", "review", None).await;
    assert!(sheet.contains("This chapter is marked for review."), "{sheet}");

    // The rows Kotlin's sample wrote: a reader's own keys, and the owner's under `reader/owner/`.
    assert_eq!(
        lab.row(ASSISTANT, &format!("reader/{ADA}/summaries")).as_deref(),
        Some("true")
    );
    assert_eq!(
        lab.row(ASSISTANT, &format!("reader/{ADA}/study/b1")).as_deref(),
        Some("true")
    );
    assert_eq!(lab.row(ASSISTANT, "reader/owner/study/b1").as_deref(), Some("true"));
    let chapter = "chapter-2.xhtml"
        .encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)));
    let review = format!("reader/{ADA}/review/b1/{:x}", chapter.cast_unsigned());
    assert_eq!(
        lab.row(ASSISTANT, &review).as_deref(),
        Some("true"),
        "Java's hashCode in hex, as Kotlin's key"
    );
    let ben = running
        .render(
            &Caller::Reader(BEN.into()),
            "study-style",
            request(None, None),
            RENDER_TIMEOUT,
        )
        .await
        .unwrap()
        .expect("a page");
    assert!(
        ben.contains(r#""action":"summaries","on":false"#),
        "another reader's switch is untouched"
    );
    let none = running
        .render(&ada(), "book-study", request(None, None), RENDER_TIMEOUT)
        .await
        .unwrap();
    assert_eq!(none, None, "no book, no card");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_library_and_hello_provider_install_and_start() {
    let lab = Lab::new(|_| {});
    install(&lab, "hello-library", &["network:library.example"]).await;
    install(&lab, "hello-provider", &["text:read"]).await;
    let logged = lab.logged();
    for line in [
        "plugin hello-library: Hello Library is installed; libraries connect through setup once #90 lands.",
        "plugin hello-provider: Hello Provider is installed; plugin AI providers register once #191 lands.",
    ] {
        assert!(logged.iter().any(|l| l == line), "{line} in {logged:?}");
    }
}

/// The contract components are no plugins: the host refuses them, as their pack-flags say.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_contract_components_are_refused_as_plugins() {
    let lab = Lab::new(|_| {});
    for id in ["hello-library-contract", "hello-provider-contract"] {
        assert!(lab.host.install(sample(id, id)).await.is_err(), "{id}");
    }
}

mod library {
    wasmtime::component::bindgen!({ world: "library-plugin", path: "../../plugins/wit" });
}

mod provider {
    wasmtime::component::bindgen!({ world: "provider-plugin", path: "../../plugins/wit" });
}

/// The library service: Ada's account and one series with one book, which streams in two reads.
#[derive(Default)]
struct Upstream {
    read: usize,
    sunk: Vec<u8>,
}

const BOOK: &[u8] = b"PK\x03\x04 synthetic book bytes";

impl library::wordperch::plugin::library_types::Host for Upstream {}

impl library::wordperch::plugin::library_upstream::Host for Upstream {
    fn upstream(&mut self, op: String, input: String) -> Result<String, String> {
        let input: serde_json::Value = serde_json::from_str(&input).unwrap();
        let ada = serde_json::json!({"id": "1", "name": "ada", "createdAt": "2024-01-01T00:00:00Z",
            "administrator": false, "canDownload": true, "ageLimit": null});
        let answer = match op.as_str() {
            "account" if input["credential"] == ADA => ada,
            "account" => serde_json::Value::Null,
            "series" => {
                serde_json::json!([{"id": "10", "section": "1", "name": "The Lantern Keeper", "createdAt": "2024",
                "revision": "r1", "ageRating": 0, "author": {"id": "7", "name": "Ada Example"}, "genres": [],
                "summary": "", "books": [{"id": "100", "title": "One", "number": 1.0, "pages": 3, "words": 9,
                "isbn": null, "released": "1987-01-01", "language": "en"}]}])
            }
            "file" => serde_json::json!({"size": BOOK.len(), "handle": 1}),
            _ => return Err("unavailable".into()),
        };
        Ok(answer.to_string())
    }

    fn read(&mut self, _handle: i32, _max: u32) -> Result<Vec<u8>, String> {
        let end = (self.read + 8).min(BOOK.len());
        let chunk = BOOK[self.read..end].to_vec();
        self.read = end;
        Ok(chunk)
    }

    fn sink(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.sunk.extend(bytes);
        Ok(())
    }
}

#[test]
fn hello_librarys_contract_component_answers_for_the_linked_account() {
    use wasmtime::component::{Component, HasSelf, Linker};
    let engine = wasmtime::Engine::default();
    let component = Component::new(&engine, &*sample("hello-library-contract", "hello-library-contract")).unwrap();
    let mut linker = Linker::<Upstream>::new(&engine);
    library::LibraryPlugin::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state).unwrap();
    let mut store = wasmtime::Store::new(&engine, Upstream::default());
    let plugin = library::LibraryPlugin::instantiate(&mut store, &component, &linker).unwrap();
    let provider = plugin.wordperch_plugin_library_provider();
    let account = provider.call_account(&mut store, ADA).unwrap().unwrap();
    assert_eq!((account.name.as_str(), account.can_download), ("ada", true));
    let refused = provider.call_account(&mut store, "nobody").unwrap().unwrap_err();
    assert_eq!(refused, "upstream_key_rejected");
    let receipt = provider.call_content(&mut store, ADA, "100", 1_000).unwrap().unwrap();
    assert_eq!(receipt.bytes, i64::try_from(BOOK.len()).unwrap());
    assert_eq!(receipt.sha256, wordperch_plugins::package::sha256(BOOK));
    assert_eq!(store.data().sunk, BOOK);
}

/// The model: Kotlin's first-sentence stand-in.
struct Model;

impl provider::wordperch::plugin::provider_types::Host for Model {}

impl provider::wordperch::plugin::provider_model::Host for Model {
    fn name(&mut self) -> String {
        "first-sentence-1".into()
    }

    fn ready(&mut self) -> bool {
        true
    }

    fn complete(&mut self, _instructions: String, passage: String) -> Result<String, String> {
        let sentence = passage
            .split_once(". ")
            .map_or(passage.as_str(), |(first, _)| first)
            .to_owned();
        Ok(serde_json::json!({"meaning": format!("In plain words: {sentence}."), "evidence": sentence}).to_string())
    }
}

#[test]
fn hello_providers_contract_component_explains_from_the_passage() {
    use provider::wordperch::plugin::provider_types::{Draft, TaskRequest};
    use wasmtime::component::{Component, HasSelf, Linker};
    let engine = wasmtime::Engine::default();
    let component = Component::new(&engine, &*sample("hello-provider-contract", "hello-provider-contract")).unwrap();
    let mut linker = Linker::<Model>::new(&engine);
    provider::ProviderPlugin::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state).unwrap();
    let mut store = wasmtime::Store::new(&engine, Model);
    let plugin = provider::ProviderPlugin::instantiate(&mut store, &component, &linker).unwrap();
    let calls = plugin.wordperch_plugin_provider();
    assert_eq!(calls.call_declaration(&mut store).unwrap().id, "hello-provider");
    let request = TaskRequest {
        reader: ADA.into(),
        task: "explain".into(),
        passages: vec![TEXT.into()],
        language: "en".into(),
        model: None,
        question: None,
        study: false,
    };
    let result = calls.call_run(&mut store, &request).unwrap().unwrap();
    let Draft::Explanation((_, evidence)) = result.draft else {
        panic!("not an explanation")
    };
    assert_eq!(evidence, "Mara left the old iron key with Jory beside the river");
    let unsupported = TaskRequest {
        task: "summarise".into(),
        ..request
    };
    assert_eq!(
        calls.call_run(&mut store, &unsupported).unwrap().unwrap_err().problem,
        "unsupported"
    );
}
