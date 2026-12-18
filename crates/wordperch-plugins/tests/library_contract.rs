//! The Hello Library contract component passes the library provider contract as a WebAssembly provider (Kotlin
//! `WasmLibraryProviderTest` with `HelloUpstreams`), asking the contract's library through the world's one import.
//! Rust's server reaches Kavita directly and opens no library from a plugin until #209, so Kotlin's
//! `LibraryProviderFlowTest` maps to these kit runs.
#![allow(clippy::expect_used, reason = "tests fail by panicking")]

use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use wordperch_library_protocol::{LibraryFailure, LibraryProvider};
use wordperch_plugins::library_provider::{Refused, Upstream, WasmLibraryProvider};
use wordperch_testkit::library::data::READER;
use wordperch_testkit::library::{ContractIds, ContractUpstream, Refusal, Subject};

fn component(dir: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../plugins/samples-rs/{dir}/{dir}.wasm"));
    std::fs::read(path).expect("the sample component")
}

/// The contract's library service behind the world's import.
struct Service(Arc<ContractUpstream>);

impl Upstream for Service {
    fn ask(&self, op: &str, input: &Value) -> Result<Value, Refused> {
        self.0.call(op, input).map_err(|refusal| match refusal {
            Refusal::Unavailable => Refused::Unavailable,
            Refusal::Contract => Refused::Contract,
        })
    }

    fn open(&self, account: &Value, book: &str) -> Option<Box<dyn Read + Send>> {
        let bytes = self.0.open(account, book)?;
        Some(Box::new(Cursor::new(bytes)))
    }
}

fn provider(service: &Arc<ContractUpstream>) -> WasmLibraryProvider {
    WasmLibraryProvider::new(&component("hello-library-contract"), Arc::new(Service(service.clone())))
        .expect("a library provider")
}

wordperch_testkit::library_contract!(ContractIds::Numbers, async {
    Subject::new(provider(&Arc::new(ContractUpstream::new())))
});

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unreachable_library_is_unavailable_and_never_shows_the_credential() {
    let service = Arc::new(ContractUpstream::new());
    let wasm = provider(&service);
    service.set_offline(true);
    let failure = wasm.account(READER.secret).await.expect_err("no answer");
    assert_eq!(failure, LibraryFailure::UNAVAILABLE);
    assert!(!format!("{failure} {failure:?}").contains(READER.secret));
    service.set_offline(false);
    assert_eq!(
        wasm.account(READER.secret).await.expect("the account").name,
        READER.name
    );
}

#[test]
fn a_component_that_imports_beyond_the_world_is_refused() {
    let service = Arc::new(ContractUpstream::new());
    let refused = WasmLibraryProvider::new(&component("hello-library"), Arc::new(Service(service)))
        .expect_err("hello-library is a plugin, not a library provider");
    assert!(refused.to_string().contains("imports"), "{refused}");
}
