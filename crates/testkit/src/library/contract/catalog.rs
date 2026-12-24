use std::collections::BTreeSet;

use wordperch_library_provider_api::{Capability, LibraryFailure, LibraryProvider, SeriesFilter};

use super::super::data::{self, ContractIds, OWNER, READER, RESTRICTED, UNKNOWN_SECRET};
use super::{Received, failure, instant, page};
use crate::expected::Expected;

pub async fn the_owners_credential_names_the_installation(
    p: &dyn LibraryProvider,
    _ids: ContractIds,
) -> anyhow::Result<()> {
    let installation = p
        .installation(OWNER.secret)
        .await
        .expected("the owner's installation")?;
    assert_eq!(installation.install_id.as_deref(), Some(data::INSTALL_ID));
    assert!(installation.administrator);
    assert_eq!(
        installation.version.strip_prefix('v').unwrap_or(&installation.version),
        data::VERSION
    );
    let readers = p
        .installation(READER.secret)
        .await
        .expected("the reader's installation")?;
    assert!(!readers.administrator);
    assert_eq!(
        readers.install_id, None,
        "an account that may not see the installation gets no ID"
    );
    Ok(())
}

pub async fn an_account_is_identified_by_its_credential(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    for expected in data::ACCOUNTS {
        let account = p.account(expected.secret).await.expected("the account")?;
        assert_eq!(account.id, ids.of(expected.id));
        assert_eq!(account.name, expected.name);
        assert_eq!(instant(&account.created_at), instant(expected.created));
        assert_eq!(account.can_download, expected.can_download);
        assert_eq!(account.age_limit.map(|a| a.rating), expected.age_limit);
    }
    failure(LibraryFailure::KEY_REJECTED, p.account(UNKNOWN_SECRET)).await?;
    Ok(())
}

pub async fn passwords_are_exchanged_only_when_declared(
    p: &dyn LibraryProvider,
    _ids: ContractIds,
) -> anyhow::Result<()> {
    let (username, password) = OWNER.password.expected("the owner has a password")?;
    if p.capabilities().contains(&Capability::PasswordExchange) {
        assert_eq!(p.exchange(username, password).await.as_deref(), Ok(OWNER.secret));
        failure(
            LibraryFailure::CREDENTIALS_REJECTED,
            p.exchange(username, "not-the-password"),
        )
        .await?;
    } else {
        failure(LibraryFailure::UNSUPPORTED, p.exchange(username, password)).await?;
    }
    Ok(())
}

pub async fn each_account_sees_only_its_own_sections(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    for account in data::ACCOUNTS {
        let sections: BTreeSet<String> = p
            .libraries(account.secret)
            .await
            .expected("sections")?
            .into_iter()
            .map(|s| s.id)
            .collect();
        let expected: BTreeSet<String> = account.sections.iter().map(|s| ids.of(*s)).collect();
        assert_eq!(sections, expected, "{}", account.name);
    }
    Ok(())
}

pub async fn the_catalog_pages_through_every_series_once_in_a_stable_order(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    for account in data::ACCOUNTS {
        let mut seen = Vec::new();
        let mut number = 1;
        loop {
            let answer = p.catalog(account.secret, page(number, 2)?).await.expected("a page")?;
            assert!(answer.rows.len() <= 2);
            seen.extend(answer.rows.into_iter().map(|r| r.id));
            if !answer.has_more {
                break;
            }
            number += 1;
            assert!(number < 10, "the catalog never ended");
        }
        let mut expected: Vec<String> = data::visible(&account).iter().map(|s| ids.of(s.id)).collect();
        let mut sorted = seen.clone();
        expected.sort();
        sorted.sort();
        assert_eq!(sorted, expected, "{}", account.name);
        let mut distinct = sorted.clone();
        distinct.dedup();
        assert_eq!(distinct, sorted, "a series appeared on two pages");
        let mut again = Vec::new();
        for n in 1..=number {
            again.extend(
                p.catalog(account.secret, page(n, 2)?)
                    .await
                    .expected("a page")?
                    .rows
                    .into_iter()
                    .map(|r| r.id),
            );
        }
        assert_eq!(again, seen, "the order changed");
    }
    Ok(())
}

pub async fn catalog_rows_carry_their_section_name_and_a_revision(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let rows = p
        .catalog(OWNER.secret, page(1, 50)?)
        .await
        .expected("the catalog")?
        .rows;
    for series in data::series() {
        let row = rows
            .iter()
            .find(|r| r.id == ids.of(series.id))
            .expected("every series")?;
        assert_eq!(row.section, ids.of(series.section));
        assert_eq!(row.name, series.name);
        assert_ne!(row.revision, "");
    }
    let again = p
        .catalog(OWNER.secret, page(1, 50)?)
        .await
        .expected("the catalog")?
        .rows;
    let revisions = |rows: &[wordperch_library_provider_api::SeriesListing]| -> Vec<(String, String)> {
        let mut r: Vec<_> = rows.iter().map(|r| (r.id.clone(), r.revision.clone())).collect();
        r.sort();
        r
    };
    assert_eq!(revisions(&rows), revisions(&again));
    Ok(())
}

pub async fn books_come_in_reading_order_with_their_metadata(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let lantern = data::series()
        .into_iter()
        .find(|s| s.id == 10)
        .expected("The Lantern")?;
    let books = p.books(READER.secret, &ids.of(10)).await.expected("its books")?;
    let listed: Vec<String> = books.iter().map(|b| b.id.clone()).collect();
    assert_eq!(listed, lantern.books.iter().map(|b| ids.of(b.id)).collect::<Vec<_>>());
    assert_eq!(
        books.iter().map(|b| b.number).collect::<Vec<_>>(),
        [Some(1.0), Some(2.0)]
    );
    assert_eq!(
        books.iter().map(|b| b.isbn.clone()).collect::<Vec<_>>(),
        lantern.books.iter().map(|b| b.isbn.clone()).collect::<Vec<_>>()
    );
    assert!(books.iter().all(|b| {
        b.formats.iter().any(|f| f == ".epub") && b.writers.iter().any(|w| w.name.as_deref() == Some("Mara Quill"))
    }));
    let order: Vec<String> = p
        .reading_order(READER.secret, &ids.of(10))
        .await
        .expected("its order")?
        .into_iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(order, listed);
    Ok(())
}

pub async fn nothing_outside_the_accounts_view_is_reachable(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    failure(LibraryFailure::NOT_FOUND, p.series_detail(READER.secret, &ids.of(12))).await?;
    failure(LibraryFailure::NOT_FOUND, p.books(READER.secret, &ids.of(12))).await?;
    failure(
        LibraryFailure::NOT_FOUND,
        p.series_detail(RESTRICTED.secret, &ids.of(11)),
    )
    .await?;
    assert_eq!(p.search(READER.secret, "Ledger").await.expected("a search")?, []);
    let mut sink = Received::default();
    failure(
        LibraryFailure::BOOK_NOT_FOUND,
        p.content(READER.secret, &ids.of(121), u64::MAX, &mut sink),
    )
    .await?;
    failure(LibraryFailure::NOT_FOUND, p.series_detail(OWNER.secret, &ids.of(999))).await?;
    Ok(())
}

pub async fn series_list_newest_first_and_narrow_to_an_author_or_a_collection(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let all = p
        .series(OWNER.secret, page(1, 10)?, None)
        .await
        .expected("every series")?;
    assert_eq!(
        all.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        [ids.of(12), ids.of(11), ids.of(10)]
    );
    assert!(!all.has_more);
    let first = p
        .series(OWNER.secret, page(1, 2)?, None)
        .await
        .expected("the first page")?;
    assert_eq!(
        first.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        [ids.of(12), ids.of(11)]
    );
    assert!(first.has_more);
    let authors = p.authors(OWNER.secret).await.expected("the authors")?;
    let mara = authors
        .iter()
        .find(|a| a.name.as_deref() == Some("Mara Quill"))
        .expected("Mara Quill")?;
    let by_mara = SeriesFilter::Author(mara.id.clone());
    let hers: BTreeSet<String> = p
        .series(OWNER.secret, page(1, 10)?, Some(&by_mara))
        .await
        .expected("her series")?
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(hers, BTreeSet::from([ids.of(10), ids.of(12)]));
    let collections = p.collections(OWNER.secret).await.expected("the collections")?;
    let favourites = collections
        .iter()
        .find(|c| c.title.as_deref() == Some("Favourites"))
        .expected("Favourites")?;
    let in_it = SeriesFilter::Collection(favourites.id.clone());
    let listed = p
        .series(OWNER.secret, page(1, 10)?, Some(&in_it))
        .await
        .expected("the collection's series")?;
    assert_eq!(listed.rows.into_iter().map(|r| r.id).collect::<Vec<_>>(), [ids.of(10)]);
    Ok(())
}

pub async fn what_the_library_knows_about_its_writers_is_passed_on(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) -> anyhow::Result<()> {
    let [mara, jory] = data::AUTHORS;
    let people = match p.people(READER.secret).await {
        Err(LibraryFailure::UNSUPPORTED) => {
            return failure(LibraryFailure::UNSUPPORTED, p.portrait(READER.secret, &ids.of(mara.id))).await;
        }
        answer => answer.expected("the people")?,
    };
    let known = people
        .iter()
        .find(|one| one.id == ids.of(mara.id))
        .expected("Mara Quill")?;
    assert_eq!(known.biography.as_deref(), mara.biography);
    assert!(known.has_portrait);
    let silent = people
        .iter()
        .find(|one| one.id == ids.of(jory.id))
        .expected("Jory Fenn, about whom the library knows nothing more")?;
    assert!(silent.biography.is_none() && !silent.has_portrait);
    let portrait = p
        .portrait(READER.secret, &ids.of(mara.id))
        .await
        .expected("the portrait")?;
    assert_eq!(portrait.content_type, "image/png");
    assert_eq!(Some(portrait.bytes), mara.picture());
    failure(LibraryFailure::NOT_FOUND, p.portrait(READER.secret, &ids.of(jory.id))).await?;
    failure(LibraryFailure::KEY_REJECTED, p.people(UNKNOWN_SECRET)).await
}

pub async fn search_finds_a_series_by_title(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    let found = p.search(READER.secret, "Lantern").await.expected("a search")?;
    assert_eq!(found.into_iter().map(|r| r.id).collect::<Vec<_>>(), [ids.of(10)]);
    assert_eq!(
        p.series_detail(READER.secret, &ids.of(10))
            .await
            .expected("its detail")?
            .name,
        "The Lantern"
    );
    let metadata = p
        .series_metadata(READER.secret, &ids.of(10))
        .await
        .expected("its metadata")?;
    assert_eq!(metadata.writers, ["Mara Quill"]);
    assert!(metadata.genres.iter().any(|g| g == "Fantasy"));
    Ok(())
}

pub async fn covers_are_bounded_images(p: &dyn LibraryProvider, ids: ContractIds) -> anyhow::Result<()> {
    for series in [ids.of(10), ids.of(11)] {
        let cover = p.cover(READER.secret, &series, None).await.expected("a cover")?;
        assert!(["image/jpeg", "image/png", "image/webp", "image/gif"].contains(&cover.content_type.as_str()));
        assert!(!cover.bytes.is_empty() && cover.bytes.len() <= 2 * 1024 * 1024);
    }
    let book = ids.of(102);
    assert_ne!(
        p.cover(READER.secret, &ids.of(10), Some(&book))
            .await
            .expected("a book's cover")?
            .bytes,
        b""
    );
    Ok(())
}
