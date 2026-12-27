mod common;

use wordperch_library_provider_api::{LibraryFailure, LibraryProvider as _, Span};
use wordperch_plugins_api::host::KAVITA;
use wordperch_testkit::library::data::OWNER;
use wordperch_testkit::library::{ContractIds, FakeKavita, Subject};

wordperch_testkit::library_contract!(ContractIds::Numbers, async {
    let kavita = FakeKavita::start().expect("a synthetic Kavita server");
    let lab = common::Lab::new(|_| {});
    lab.stock("shelf/wordperch-kavita.wasm").await;
    let provider = lab
        .host
        .open_provider(KAVITA, &kavita.base(), None)
        .await
        .expect("the installed plugin");
    Subject::new(provider).keeping((kavita, lab))
});

#[tokio::test]
async fn a_part_of_a_book_comes_through_the_plugin_or_not_at_all() {
    let kavita = FakeKavita::start().expect("a synthetic Kavita server");
    let lab = common::Lab::new(|_| {});
    lab.stock("shelf/wordperch-kavita.wasm").await;
    let provider = lab
        .host
        .open_provider(KAVITA, &kavita.base(), None)
        .await
        .expect("the installed plugin");
    let mut whole = Vec::new();
    provider
        .content(OWNER.secret, "101", u64::MAX, &mut whole)
        .await
        .expect("the book");
    let size = u64::try_from(whole.len()).expect("a size");
    for (span, start) in [(Span::Last(100), size - 100), (Span::From(50, 100), 50)] {
        let part = provider.part(OWNER.secret, "101", span).await.expect("a part");
        assert_eq!((part.placed.start, part.placed.whole), (start, size), "{span:?}");
        let from = usize::try_from(start).expect("a place");
        assert_eq!(part.bytes, whole[from..from + 100], "{span:?}");
    }
    let all = provider.part(OWNER.secret, "101", Span::Last(size * 2)).await;
    assert_eq!(all.expect("the whole book").bytes, whole);
    let beyond = provider.part(OWNER.secret, "101", Span::From(size, 10)).await;
    assert_eq!(beyond, Err(LibraryFailure::UNSUPPORTED));

    let before = kavita.book_bytes_sent();
    kavita.send_only_whole_books();
    let refused = provider.part(OWNER.secret, "101", Span::Last(100)).await;
    assert_eq!(refused, Err(LibraryFailure::UNSUPPORTED));
    assert_eq!(
        kavita.book_bytes_sent() - before,
        size,
        "it offered the whole book, which was left alone"
    );
    kavita.answer_downloads(403);
    let denied = provider.part(OWNER.secret, "101", Span::Last(100)).await;
    assert_eq!(denied, Err(LibraryFailure::DOWNLOAD_DENIED));
}
