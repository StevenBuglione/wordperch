use super::*;

fn watched() -> (Arc<AtomicI64>, ReaderProviders) {
    let clock = Arc::new(AtomicI64::new(5_000));
    let time = Arc::clone(&clock);
    let (_, readers) = scripted(Act::Fail(Problem::Failed), None);
    (clock, readers.clock(Arc::new(move || time.load(Ordering::SeqCst))))
}

#[tokio::test]
async fn the_screen_with_the_code_hears_how_the_sign_in_on_the_phone_ended() {
    let (_, readers) = watched();
    let shown = readers.handoff("ann", Surface::Tv).unwrap().reference;
    assert_eq!(readers.handed("ann", &shown), "waiting");
    let phone = readers.redeem("ann", Surface::Phone, &shown).await.unwrap();
    assert_eq!(readers.handed("ann", &shown), "waiting");
    readers.cancel_sign_in("bob", &phone.id);
    assert_eq!(readers.handed("ann", &shown), "waiting", "nobody else can end it");
    readers.cancel_sign_in("ann", &phone.id);
    assert_eq!(readers.handed("ann", &shown), "cancelled");

    let again = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!(readers.handed("ann", &shown), "waiting", "the phone tries again");
    let wrong = readers.complete("ann", Surface::Phone, &again.id, "wrong").await;
    assert_eq!(code(wrong), "openrouter_sign_in_code_format");
    assert_eq!(readers.handed("ann", &shown), "waiting");
    readers
        .complete("ann", Surface::Phone, &again.id, "good-key")
        .await
        .unwrap();
    assert_eq!(readers.handed("ann", &shown), "connected");
    readers.begin("ann", Surface::Web).await.unwrap();
    assert_eq!(
        readers.handed("ann", &shown),
        "connected",
        "a later sign-in is another one"
    );
}

#[tokio::test]
async fn a_code_tells_nobody_else_anything_and_runs_out() {
    let (clock, readers) = watched();
    let shown = readers.handoff("ann", Surface::Tv).unwrap().reference;
    assert_eq!(readers.handed("bob", &shown), "expired");
    assert_eq!(readers.handed("ann", "nothing"), "expired");
    let other = readers.redeem("bob", Surface::Phone, &shown).await;
    assert_eq!(code(other), "openrouter_handoff_other_reader");
    assert_eq!(
        readers.handed("ann", &shown),
        "cancelled",
        "the code can't be used again"
    );

    let unused = readers.handoff("ann", Surface::Tv).unwrap().reference;
    let used = readers.handoff("ann", Surface::Tv).unwrap().reference;
    readers.redeem("ann", Surface::Phone, &used).await.unwrap();
    clock.store(5_300, Ordering::SeqCst);
    assert_eq!(readers.handed("ann", &unused), "expired");
    assert_eq!(readers.handed("ann", &used), "waiting", "the phone still has time");
    clock.store(5_600, Ordering::SeqCst);
    assert_eq!(readers.handed("ann", &used), "expired");
}
