use serde_json::Value;
use wordperch_intelligence_api::settings::{Change, OpenCodeChange, SettingsCalls as _};

use super::*;
use crate::api::browse::tests::stocked::{PLAIN, Stocked, Volume};
use crate::api::served::tests::{api, migrated};
use crate::api::signed_in::tests::From as Sender;
use crate::{Ports, Tested};

const ANN: &str = "ann";

fn offering_openrouter(folder: &std::path::Path) -> Arc<Api<Tested>> {
    drop(migrated(folder));
    let api = Arc::new(api(folder, true, None));
    let change = Change {
        reader_open_code: Some(OpenCodeChange {
            on: Some(true),
            ..OpenCodeChange::default()
        }),
        ..Change::default()
    };
    api.store()
        .unwrap()
        .write(|tx| <Tested as Services>::AiSettings::write::<Ports<Tested>>(tx, &change, None, 0))
        .unwrap();
    api
}

async fn openrouter(api: &Arc<Api<Tested>>, start: HostStart) -> Entry<Tested> {
    after(api, start).await.unwrap().get("openrouter").unwrap()
}

#[tokio::test]
async fn a_sign_in_begun_before_podman_answers_is_known_afterwards() {
    let folder = tempfile::tempdir().unwrap();
    let api = offering_openrouter(folder.path());
    let first = openrouter(&api, HostStart::Waiting).await;
    let begun = first.connections.begin(ANN, Surface::Web).await.unwrap();
    let handed = first.connections.handoff(ANN, Surface::Web).unwrap();

    let again = openrouter(&api, HostStart::Waiting).await;
    assert_eq!(again.connections.progress(ANN, &begun.id), "waiting");

    let settled = openrouter(&api, HostStart::Settled(None)).await;
    assert_eq!(settled.connections.progress(ANN, &begun.id), "waiting");
    let redeemed = settled
        .connections
        .redeem(ANN, Surface::Web, &handed.reference)
        .await
        .unwrap();
    assert_eq!(first.connections.progress(ANN, &begun.id), "cancelled");
    assert_eq!(first.connections.progress(ANN, &redeemed.id), "waiting");
}

#[tokio::test]
async fn a_request_that_waited_for_podman_gets_the_settled_accounts() {
    let folder = tempfile::tempdir().unwrap();
    let api = offering_openrouter(folder.path());
    let settled = after(&api, HostStart::Settled(None)).await.unwrap();
    let late = after(&api, HostStart::Waiting).await.unwrap();
    assert!(Arc::ptr_eq(&settled, &late));
}

#[tokio::test]
async fn what_an_account_costs_is_told_in_the_language_of_the_request() {
    let shelf = Stocked::with(&[Volume {
        id: "carmilla",
        ..PLAIN
    }])
    .await;
    let linked = &shelf.linked;
    let told = async |from, path| {
        let reply = linked
            .house
            .call_from(from, ("GET", path), &linked.cookie, Value::Null)
            .await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    };
    for (path, english, spanish) in [
        (
            "me/ai/openrouter/consent",
            "With Free models only on",
            "Con Solo modelos gratuitos activado",
        ),
        (
            "me/ai/openai/consent",
            "Billed to your own OpenAI API account",
            "Se cobra en tu propia cuenta",
        ),
    ] {
        for (from, words) in [(Sender::OldApp, english), (Sender::InSpanish, spanish)] {
            let terms = told(from, path).await;
            let cost = terms["cost"].as_str().unwrap();
            assert!(cost.starts_with(words), "{cost}");
        }
    }
}
