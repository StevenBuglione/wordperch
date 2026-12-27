use std::fmt::Debug;
use std::path::Path;

use wordperch_core::db::Db;

use super::{
    ATTIC_LIBRARY, BOOK, INACTIVE, NOW, OTHER, READER, SHELF_LIBRARY, SOURCE, TITLE, empty, held, nothing, refused,
    some, strings,
};
use crate::inbox::{Inbox, Post};
use crate::loans::{Loan, Loans, Reason, SECONDS};
use crate::members::Members;
use crate::offline::Offline;
use crate::showcase::Covers;

fn image(n: u8) -> Vec<u8> {
    vec![0x89, 0x50, 0x4e, 0x47, n]
}

pub fn a_loan_is_renewed_once_and_ends_its_offline_grant<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Loans<D> + Offline<D>,
{
    refused(
        "lend to oneself",
        <L as Loans<D>>::lend(db, BOOK, READER, READER, NOW, 0),
        "invalid_loan",
    )?;
    let loan = held("lend", <L as Loans<D>>::lend(db, BOOK, READER, OTHER, NOW, 0))?;
    assert_eq!(
        (loan.book.as_str(), loan.lender.as_str(), loan.borrower.as_str()),
        (BOOK, READER, OTHER)
    );
    assert_eq!((loan.due_at, loan.renewed), (NOW + SECONDS, false));
    refused(
        "lend the same book again",
        <L as Loans<D>>::lend(db, BOOK, READER, OTHER, NOW + 1, 0),
        "loan_exists",
    )?;
    assert_eq!(
        held("open", <L as Loans<D>>::open(db, OTHER, BOOK, NOW + 1))?,
        Some(loan.clone())
    );
    assert_eq!(
        held("by id", <L as Loans<D>>::by_id(db, &loan.id, NOW + 1))?,
        Some(loan.clone())
    );
    assert_eq!(
        held("borrowed", <L as Loans<D>>::borrowed(db, OTHER, NOW + 1))?,
        std::slice::from_ref(&loan)
    );
    assert_eq!(
        held("lent", <L as Loans<D>>::lent(db, READER, BOOK, NOW + 1))?,
        std::slice::from_ref(&loan)
    );
    nothing(
        "nothing borrowed by the lender",
        <L as Loans<D>>::borrowed(db, READER, NOW + 1),
    )?;
    let renewed = held("renew", <L as Loans<D>>::renew(db, &loan))?;
    assert_eq!((renewed.due_at, renewed.renewed), (NOW + 2 * SECONDS, true));
    refused("renew twice", <L as Loans<D>>::renew(db, &renewed), "loan_renewed")?;
    assert!(
        held(
            "still open before the new due date",
            <L as Loans<D>>::open(db, OTHER, BOOK, NOW + SECONDS + 1)
        )?
        .is_some()
    );
    a_returned_loan_ends_its_offline_grant::<D, L>(db, &renewed)?;
    Ok(())
}

fn a_returned_loan_ends_its_offline_grant<D, L>(db: &D::Conn, renewed: &Loan) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Loans<D> + Offline<D>,
{
    held(
        "offline copy",
        <L as Offline<D>>::confirm(db, OTHER, BOOK, TITLE, NOW + 2),
    )?;
    held("return", <L as Loans<D>>::end(db, renewed, Reason::Returned, NOW + 3))?;
    held(
        "return again",
        <L as Loans<D>>::end(db, renewed, Reason::Returned, NOW + 4),
    )?;
    nothing(
        "borrowed after the return",
        <L as Loans<D>>::borrowed(db, OTHER, NOW + 3),
    )?;
    assert!(
        held(
            "by id after the return",
            <L as Loans<D>>::by_id(db, &renewed.id, NOW + 3)
        )?
        .is_none()
    );
    assert!(
        held(
            "offline after the return",
            <L as Offline<D>>::title(db, OTHER, BOOK, NOW + 3)
        )?
        .is_none()
    );
    let again = held("lend again", <L as Loans<D>>::lend(db, BOOK, READER, OTHER, NOW + 5, 0))?;
    nothing("expired", <L as Loans<D>>::borrowed(db, OTHER, again.due_at))?;
    held("expire", <L as Loans<D>>::expire(db, again.due_at))?;
    assert_eq!(held("reader name", <L as Loans<D>>::reader_name(db, READER))?, "Ada");
    assert_eq!(
        held("unknown reader name", <L as Loans<D>>::reader_name(db, "nobody"))?,
        "A reader"
    );
    let household = held("household", <L as Loans<D>>::household(db, SOURCE, &[OTHER]))?;
    assert_eq!(
        household
            .iter()
            .map(|c| (c.id.as_str(), c.name.as_str()))
            .collect::<Vec<_>>(),
        [(READER, "Ada")]
    );
    assert!(
        !held("whole household", <L as Loans<D>>::household(db, SOURCE, &[]))?
            .iter()
            .any(|c| c.id == INACTIVE)
    );
    Ok(())
}

pub fn member_libraries_are_ordered_disabled_and_removed<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Members<D>,
{
    let listed = held("libraries", <L as Members<D>>::libraries(db, true))?.libraries;
    assert_eq!(
        listed
            .iter()
            .map(|l| (l.id.as_str(), l.first, l.state))
            .collect::<Vec<_>>(),
        [
            (SOURCE, true, "connected"),
            (SHELF_LIBRARY, false, "unavailable"),
            (ATTIC_LIBRARY, false, "unavailable"),
        ]
    );
    let first = some("first library", listed.first())?;
    assert_eq!(
        (first.kind.as_str(), first.location.as_str()),
        ("Kavita", "https://library.invalid")
    );
    assert_eq!(
        held("unserved", <L as Members<D>>::libraries(db, false))?
            .libraries
            .first()
            .map(|l| l.state),
        Some("unavailable")
    );
    refused(
        "order only some libraries",
        <L as Members<D>>::order(db, &strings(&[ATTIC_LIBRARY]), NOW),
        "library_order_changed",
    )?;
    held(
        "order",
        <L as Members<D>>::order(db, &strings(&[ATTIC_LIBRARY, SHELF_LIBRARY]), NOW),
    )?;
    let names = held("names", <L as Members<D>>::names(db))?;
    assert_eq!(
        names.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        [SOURCE, ATTIC_LIBRARY, SHELF_LIBRARY]
    );
    a_member_change_needs_a_known_member_and_a_change::<D, L>(db)?;
    held(
        "disable",
        <L as Members<D>>::change(db, SHELF_LIBRARY, Some(false), Some(false), NOW + 1),
    )?;
    let disabled = held("libraries after the change", <L as Members<D>>::libraries(db, true))?.libraries;
    let shelf = some("shelf library", disabled.iter().find(|l| l.id == SHELF_LIBRARY))?;
    assert_eq!((shelf.state, shelf.reader_accounts), ("disabled", false));
    refused(
        "remove the first library",
        <L as Members<D>>::remove(db, SOURCE, NOW + 2),
        "first_library_fixed",
    )?;
    held("remove", <L as Members<D>>::remove(db, ATTIC_LIBRARY, NOW + 2))?;
    refused(
        "remove again",
        <L as Members<D>>::remove(db, ATTIC_LIBRARY, NOW + 3),
        "library_not_found",
    )?;
    assert_eq!(
        held("names after the removal", <L as Members<D>>::names(db))?
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        [SOURCE, SHELF_LIBRARY]
    );
    Ok(())
}

fn a_member_change_needs_a_known_member_and_a_change<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    L: Members<D>,
{
    refused(
        "change the first library",
        <L as Members<D>>::change(db, SOURCE, Some(false), None, NOW),
        "first_library_fixed",
    )?;
    refused(
        "change nothing",
        <L as Members<D>>::change(db, SHELF_LIBRARY, None, None, NOW),
        "invalid_library",
    )?;
    refused(
        "turn reader accounts on",
        <L as Members<D>>::change(db, SHELF_LIBRARY, None, Some(true), NOW),
        "invalid_library",
    )?;
    refused(
        "change an unknown library",
        <L as Members<D>>::change(db, "member-gone", Some(false), None, NOW),
        "library_not_found",
    )?;
    refused(
        "unlink a malformed key",
        <L as Members<D>>::unlink_account(db, READER, "Not A Key", NOW),
        "library_not_found",
    )?;
    refused(
        "unlink an account that was never linked",
        <L as Members<D>>::unlink_account(db, READER, "shelf", NOW),
        "library_not_found",
    )?;
    Ok(())
}

pub fn an_inbox_item_is_posted_once_per_source_and_seen<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Inbox<D>,
{
    let item = Post {
        principal: READER,
        kind: "reply",
        title: "The owner replied",
        body: "Thanks for the note about the lantern.",
        told: None,
        source: "feedback:1",
        book: Some(BOOK),
        spoiler_chapter: Some(2),
    };
    held("post", <L as Inbox<D>>::post(db, &item, NOW))?;
    let changed = Post {
        title: "The owner replied again",
        book: None,
        spoiler_chapter: None,
        ..item
    };
    held(
        "post from the same source",
        <L as Inbox<D>>::post(db, &changed, NOW + 1),
    )?;
    held(
        "post to another reader",
        <L as Inbox<D>>::post(
            db,
            &Post {
                principal: OTHER,
                ..item
            },
            NOW + 2,
        ),
    )?;
    let long = "x".repeat(5_000);
    held(
        "post a long item",
        <L as Inbox<D>>::post(
            db,
            &Post {
                title: &long,
                body: &long,
                source: "feedback:2",
                ..item
            },
            NOW + 3,
        ),
    )?;
    held("seen", <L as Inbox<D>>::seen(db, READER, None, NOW + 4))?;
    held("seen again", <L as Inbox<D>>::seen(db, READER, Some("phone"), NOW + 5))?;
    Ok(())
}

pub fn a_cover_wall_keeps_one_slot_per_book<C: Covers>(assets: &Path) -> Result<(), String> {
    let wall = C::new(assets, SOURCE);
    empty("an empty wall", &wall.slots());
    assert_eq!(held("empty slot", wall.cover(0))?, None);
    held("remember", wall.remember(BOOK, "image/png", &image(1)))?;
    held("remember again", wall.remember(BOOK, "image/png", &image(9)))?;
    held("remember a page", wall.remember("book-page", "text/html", b"<p>"))?;
    held("remember nothing", wall.remember("book-empty", "image/png", &[]))?;
    assert_eq!(wall.slots(), [0]);
    assert_eq!(held("cover", wall.cover(0))?, Some(("image/png".to_owned(), image(1))));
    held("remember another", wall.remember("book-two", "image/webp", &image(2)))?;
    assert_eq!(wall.slots(), [0, 1]);
    assert_eq!(
        held("second cover", wall.cover(1))?,
        Some(("image/webp".to_owned(), image(2)))
    );
    assert_eq!(held("unused slot", wall.cover(5))?, None);
    let again = C::new(assets, SOURCE);
    assert_eq!(again.slots(), [0, 1]);
    let elsewhere = C::new(assets, SHELF_LIBRARY);
    empty("another library's wall", &elsewhere.slots());
    for n in 3..=40 {
        held(
            "fill the wall",
            wall.remember(&format!("book-{n}"), "image/png", &image(n)),
        )?;
    }
    assert_eq!(wall.slots(), (0..24).collect::<Vec<_>>());
    Ok(())
}
