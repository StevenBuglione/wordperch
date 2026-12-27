use std::sync::Arc;

use wordperch_accounts::Accounts as Known;
use wordperch_accounts_api::vault::{Noted, Vault as _};
use wordperch_providers::{AccountStatus, Surface};
use wordperch_providers_api::readers::Access;

use super::antigravity::CODE;
use super::antigravity_voice::booth;
use super::common::{ANN, BOB};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sign_in_held_by_a_program_leaves_a_record_only_its_reader_sees() {
    let booth = booth().await;
    let connections = Arc::clone(&booth.accounts.get(&booth.id).unwrap().connections);
    let seen = |reader: &str| {
        let events = booth.store.read(|db| Known::history(db, reader)).unwrap();
        assert!(events.iter().all(|event| event.provider == booth.id), "{events:?}");
        events.into_iter().map(|event| event.what).collect::<Vec<_>>()
    };
    booth.agree();
    assert_eq!(connections.disconnect(ANN).await.unwrap().access, Some(Access::Open));
    assert_eq!(seen(ANN), [Noted::SignedOut]);
    booth.agree();
    let pending = connections.begin(ANN, Surface::Phone).await.unwrap();
    let wrong = connections
        .complete(ANN, Surface::Phone, &pending.id, "4/0another-code")
        .await;
    assert!(wrong.is_err());
    assert_eq!(seen(ANN), [Noted::SignedOut], "a refused code signs nobody in");
    let pending = connections.begin(ANN, Surface::Phone).await.unwrap();
    let state = connections.complete(ANN, Surface::Phone, &pending.id, CODE).await;
    assert_eq!(state.unwrap(), AccountStatus::Connected);
    assert_eq!(seen(ANN), [Noted::SignedIn, Noted::SignedOut]);
    assert_eq!(seen(BOB), []);
}
