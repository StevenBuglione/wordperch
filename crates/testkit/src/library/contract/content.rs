use std::collections::BTreeSet;

use sha2::{Digest, Sha256};
use wordperch_library_provider_api::{Capability, CatalogChange, LibraryFailure, LibraryProvider, ProgressLocator};

use super::super::data::{self, ContractIds, OWNER, READER, RESTRICTED, UNKNOWN_SECRET};
use super::{Received, failure, page};
use crate::expected::Expected;

pub async fn content_streams_the_exact_bytes_with_their_hash(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let (_, book) = data::book_of(102).expected("book 102")?;
    let mut received = Received::default();
    let receipt = p
        .content(READER.secret, &ids.of(102), 32 * 1024 * 1024, &mut received)
        .await
        .expected("the book")?;
    assert!(received.bytes == book.content, "the bytes differ");
    assert_eq!(receipt.sha256, book.sha256());
    let hashed = data::hex(&Sha256::digest(&received.bytes));
    assert_eq!(receipt.sha256, hashed);
    assert_eq!(receipt.bytes, u64::try_from(book.content.len())?);
    assert!(received.writes > 1, "a book larger than one buffer arrives in parts");
    Ok(())
}

pub async fn content_honours_the_limit_and_the_accounts_download_right(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let mut sink = Received::default();
    failure(
        LibraryFailure::TOO_LARGE,
        p.content(READER.secret, &ids.of(101), 1024, &mut sink),
    )
    .await?;
    failure(
        LibraryFailure::DOWNLOAD_DENIED,
        p.content(RESTRICTED.secret, &ids.of(101), u64::MAX, &mut sink),
    )
    .await?;
    failure(
        LibraryFailure::BOOK_NOT_FOUND,
        p.content(READER.secret, &ids.of(999), u64::MAX, &mut sink),
    )
    .await?;
    Ok(())
}

pub async fn progress_is_the_accounts_own(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    let saved = p
        .progress(READER.secret, &ids.of(101))
        .await
        .expected("a progress")?
        .expected("a saved place")?;
    assert_eq!(saved.book, ids.of(101));
    assert_eq!(saved.section, Some(data::PROGRESS[0].section));
    assert_eq!(saved.anchor.as_deref(), data::PROGRESS[0].anchor);
    assert_eq!(p.progress(READER.secret, &ids.of(102)).await, Ok(None));
    assert_eq!(
        p.progress(OWNER.secret, &ids.of(101)).await,
        Ok(None),
        "another account's place is not this one's"
    );
    Ok(())
}

pub async fn progress_is_written_back_only_when_declared(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let position = ProgressLocator {
        book: ids.of(102),
        section: Some(4),
        anchor: Some("p9".into()),
        fraction: Some(0.5),
        updated_at: Some("2026-06-01T00:00:00Z".into()),
        ..ProgressLocator::default()
    };
    if p.capabilities().contains(&Capability::ProgressWrite) {
        p.write_progress(READER.secret, &ids.of(102), &position)
            .await
            .expected("written")?;
        let read = p
            .progress(READER.secret, &ids.of(102))
            .await
            .expected("a progress")?
            .expected("the written place")?;
        assert_eq!(read.section, Some(4));
        assert_eq!(read.anchor.as_deref(), Some("p9"));
    } else {
        failure(
            LibraryFailure::UNSUPPORTED,
            p.write_progress(READER.secret, &ids.of(102), &position),
        )
        .await?;
    }
    Ok(())
}

pub async fn the_change_feed_starts_with_everything_visible(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    if p.capabilities().contains(&Capability::ChangeFeed) {
        let first = p.changes(READER.secret, None).await.expected("the first changes")?;
        assert_ne!(first.cursor, "");
        let changed: BTreeSet<String> = first
            .changes
            .into_iter()
            .filter_map(|c| match c {
                CatalogChange::Changed(series) => Some(series.id),
                CatalogChange::Removed(_) => None,
            })
            .collect();
        let expected: BTreeSet<String> = data::visible(&READER).iter().map(|s| ids.of(s.id)).collect();
        assert_eq!(changed, expected);
    } else {
        failure(LibraryFailure::UNSUPPORTED, p.changes(READER.secret, None)).await?;
    }
    Ok(())
}

pub async fn reading_lists_round_trip_when_declared(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    if !p.capabilities().contains(&Capability::ReadingLists) {
        failure(LibraryFailure::UNSUPPORTED, p.reading_lists(OWNER.secret)).await?;
        failure(
            LibraryFailure::UNSUPPORTED,
            p.create_reading_list(OWNER.secret, "Winter"),
        )
        .await?;
        return Ok(());
    }
    let lists = p.reading_lists(OWNER.secret).await.expected("the lists")?;
    let summer = lists.iter().find(|l| l.title == "Summer").expected("Summer")?;
    let items = p
        .reading_list_items(OWNER.secret, &summer.id)
        .await
        .expected("its items")?;
    assert_eq!(items.into_iter().map(|i| i.book).collect::<Vec<_>>(), [ids.of(101)]);
    let winter = p
        .create_reading_list(OWNER.secret, "Winter")
        .await
        .expected("a new list")?;
    let book = ids.of(102);
    p.add_to_reading_list(OWNER.secret, &winter.id, &ids.of(10), Some(&book))
        .await
        .expected("added")?;
    let items = p
        .reading_list_items(OWNER.secret, &winter.id)
        .await
        .expected("its items")?;
    assert_eq!(
        items
            .iter()
            .map(|i| (i.series.clone(), i.book.clone()))
            .collect::<Vec<_>>(),
        [(ids.of(10), ids.of(102))]
    );
    let added = items.first().expected("the added item")?;
    p.remove_from_reading_list(OWNER.secret, &winter.id, &added.id)
        .await
        .expected("removed")?;
    assert_eq!(
        p.reading_list_items(OWNER.secret, &winter.id)
            .await
            .expected("its items")?,
        []
    );
    Ok(())
}

pub async fn an_unknown_credential_is_rejected_everywhere(
    p: &dyn LibraryProvider,
    _ids: ContractIds,
) -> anyhow::Result<()> {
    failure(LibraryFailure::KEY_REJECTED, p.libraries(UNKNOWN_SECRET)).await?;
    failure(LibraryFailure::KEY_REJECTED, p.catalog(UNKNOWN_SECRET, page(1, 10)?)).await?;
    failure(LibraryFailure::KEY_REJECTED, p.search(UNKNOWN_SECRET, "Lantern")).await?;
    Ok(())
}

pub async fn failures_use_only_the_contracts_codes(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    let mut sink = Received::default();
    let codes = [
        p.account(UNKNOWN_SECRET).await.err(),
        p.series_detail(READER.secret, &ids.of(12)).await.err(),
        p.content(READER.secret, &ids.of(101), 10, &mut sink).await.err(),
        p.content(RESTRICTED.secret, &ids.of(101), u64::MAX, &mut sink)
            .await
            .err(),
        p.cover(READER.secret, &ids.of(12), None).await.err(),
    ];
    assert!(
        codes
            .iter()
            .all(|c| c.is_some_and(|c| LibraryFailure::CODES.contains(&c))),
        "unexpected codes {codes:?}"
    );
    Ok(())
}
