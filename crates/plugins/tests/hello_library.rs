#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

mod common;

use wordperch_contract::types::PluginStatus;
use wordperch_library_provider_api::{LibraryFailure, LibraryProvider as _};
use wordperch_testkit::library::data::READER;
use wordperch_testkit::library::{ContractIds, ProtocolServer, Subject};

const SAMPLE: &str = "hello-library";

async fn installed() -> common::Lab {
    let lab = common::Lab::new(|_| {});
    let file = format!(
        "{}/../../plugins/samples/{SAMPLE}/{SAMPLE}.wasm",
        env!("CARGO_MANIFEST_DIR")
    );
    let package = std::fs::read(file).expect("the sample");
    let waiting = lab.host.install(package.into()).await.expect("installed");
    assert_eq!(waiting.status, PluginStatus::AwaitingApproval);
    let asked = ["library:provide".to_owned()];
    lab.host.approve(SAMPLE, &asked).await.expect("approved");
    lab
}

async fn connected(ids: ContractIds) -> Subject {
    let server = ProtocolServer::start(ids)
        .await
        .expect("a library that speaks the protocol");
    let lab = installed().await;
    let provider = lab
        .host
        .open_provider(SAMPLE, &server.base(), None)
        .await
        .expect("the installed plugin");
    Subject::new(provider).keeping((server, lab))
}

wordperch_testkit::library_contract!(ContractIds::Numbers, connected(ContractIds::Numbers));

mod with_ids_in_words {
    use super::{ContractIds, connected};

    wordperch_testkit::library_contract!(ContractIds::Text, connected(ContractIds::Text));
}

#[tokio::test]
async fn a_library_that_does_not_answer_is_unavailable() {
    let lab = installed().await;
    let provider = lab
        .host
        .open_provider(SAMPLE, "http://127.0.0.1:9/", None)
        .await
        .expect("the installed plugin");
    assert_eq!(provider.account(READER.secret).await, Err(LibraryFailure::UNAVAILABLE));
}
