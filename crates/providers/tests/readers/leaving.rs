use wordperch_providers::{Disconnection, Problem, Surface, unresolved};
use wordperch_providers_api::readers::Access;

use super::{Act, scripted, store};

#[tokio::test]
async fn a_sign_out_nobody_confirmed_is_kept_until_the_sign_in_is_gone_or_made_again() {
    let (_dir, store) = store();
    let started = |leaves| {
        let (provider, readers) = scripted(Act::Fail(Problem::Failed), None);
        *provider.leaves.lock().unwrap() = leaves;
        readers.remembering(&store)
    };
    let held = || {
        let left = store.read(|db| unresolved::of(db, "ann")).unwrap();
        left.iter().map(|one| one.held).collect::<Vec<_>>()
    };
    let unsure = started(Disconnection::Unconfirmed);
    let ended = unsure.disconnect("ann").await.unwrap();
    assert_eq!((ended.removed, ended.access), (false, Some(Access::Unresolved)));
    assert_eq!(held(), [true]);
    let ended = started(Disconnection::Removed).disconnect("ann").await.unwrap();
    assert_eq!((ended.removed, ended.access), (true, Some(Access::Open)));
    assert_eq!(held(), [false; 0], "the sign-in it was about is gone");
    unsure.disconnect("ann").await.unwrap();
    let pending = unsure.begin("ann", Surface::Web).await.unwrap();
    unsure
        .complete("ann", Surface::Web, &pending.id, "good-key")
        .await
        .unwrap();
    assert_eq!(held(), [false; 0], "the reader connected it again");
}
