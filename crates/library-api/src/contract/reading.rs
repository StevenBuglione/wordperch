use std::fmt::Debug;

use wordperch_core::db::Db;

use super::{BOOK, EDITION, HREF, INACTIVE, NOW, OTHER, READER, TITLE, empty, held, nothing, refused, some};
use crate::ReaderEdition;
use crate::bookmarks::{self, Bookmarks};
use crate::highlights::{DAYS_UNTIL_OLDER, ExportRequest, Filter, Highlights};
use crate::home::date::Date;
use crate::notes::{self, Notes};

const DRAFT: &str = "00000000-0000-4000-8000-000000000001";

const fn at(principal: &str) -> ReaderEdition<'_> {
    ReaderEdition {
        principal,
        book: BOOK,
        edition: EDITION,
    }
}

fn spot(offset: i32, excerpt: &str) -> bookmarks::Input {
    bookmarks::Input {
        href: HREF.to_owned(),
        offset,
        excerpt: excerpt.to_owned(),
    }
}

fn passage(start: i32, quote: &str, body: &str, id: Option<&str>) -> notes::Input {
    notes::Input {
        href: HREF.to_owned(),
        start,
        end: start + 7,
        quote: quote.to_owned(),
        body: body.to_owned(),
        chapter: Some(1),
        id: id.map(str::to_owned),
        author: None,
    }
}

fn by(author: &str, input: notes::Input) -> notes::Input {
    notes::Input {
        author: Some(author.to_owned()),
        ..input
    }
}

pub fn a_bookmark_is_kept_once_per_spot_until_its_reader_deletes_it<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Bookmarks<D>,
{
    refused(
        "a blank excerpt",
        <L as Bookmarks<D>>::validate(&spot(0, "   ")),
        "invalid_bookmark",
    )?;
    refused(
        "a negative offset",
        <L as Bookmarks<D>>::validate(&spot(-1, "The lantern")),
        "invalid_bookmark",
    )?;
    held("validate", <L as Bookmarks<D>>::validate(&spot(4, "The lantern")))?;
    assert!(<L as Bookmarks<D>>::scan_page("pdf-page-0001"));
    assert!(!<L as Bookmarks<D>>::scan_page(HREF));
    let later = spot(12, "  burned\n\tlow  ");
    let first = held(
        "insert",
        <L as Bookmarks<D>>::insert(db, at(READER), &later, Some(1), NOW),
    )?;
    assert_eq!(first.excerpt, "burned low");
    assert_eq!((first.book_id.as_str(), first.offset, first.chapter), (BOOK, 12, None));
    let again = held(
        "insert at the same spot",
        <L as Bookmarks<D>>::insert(db, at(READER), &later, Some(1), NOW + 1),
    )?;
    assert_eq!(again, first);
    let earlier = held(
        "insert earlier",
        <L as Bookmarks<D>>::insert(db, at(READER), &spot(4, "The lantern"), None, NOW + 2),
    )?;
    let listed = held("for book", <L as Bookmarks<D>>::for_book(db, READER, BOOK))?;
    assert_eq!(listed, [earlier.clone(), first.clone()]);
    nothing("for another reader", <L as Bookmarks<D>>::for_book(db, OTHER, BOOK))?;
    refused(
        "delete as another reader",
        <L as Bookmarks<D>>::delete(db, OTHER, &first.id),
        "bookmark_not_found",
    )?;
    held("delete", <L as Bookmarks<D>>::delete(db, READER, &first.id))?;
    refused(
        "delete again",
        <L as Bookmarks<D>>::delete(db, READER, &first.id),
        "bookmark_not_found",
    )?;
    assert_eq!(
        held(
            "for book after the delete",
            <L as Bookmarks<D>>::for_book(db, READER, BOOK)
        )?,
        [earlier]
    );
    Ok(())
}

fn a_note_is_checked_and_placed_in_its_edition<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Notes<D>,
{
    refused(
        "an empty span",
        <L as Notes<D>>::validate(&notes::Input {
            end: 0,
            ..passage(0, "The lantern", "", None)
        }),
        "invalid_note",
    )?;
    refused(
        "a malformed id",
        <L as Notes<D>>::validate(&passage(0, "The lantern", "", Some("not-a-note"))),
        "invalid_note",
    )?;
    for author in ["", "   ", "Desk\nhelper", &"a".repeat(61)] {
        refused(
            "an author without a name",
            <L as Notes<D>>::validate(&by(author, passage(0, "The lantern", "", None))),
            "invalid_note",
        )?;
    }
    held(
        "validate",
        <L as Notes<D>>::validate(&passage(0, "The lantern", "", Some(DRAFT))),
    )?;
    assert_eq!(
        held("edition for", <L as Notes<D>>::edition_for(db, READER, BOOK))?.as_deref(),
        Some(EDITION)
    );
    assert_eq!(held("chapter", <L as Notes<D>>::chapter(db, EDITION, HREF))?, Some(1));
    assert_eq!(
        held("missing chapter", <L as Notes<D>>::chapter(db, EDITION, "c9.xhtml"))?,
        None
    );
    Ok(())
}

pub fn a_note_is_saved_from_its_draft_and_listed_for_its_reader<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Notes<D>,
{
    a_note_is_checked_and_placed_in_its_edition::<D, L>(db)?;
    let input = passage(4, "lantern", "  Why does it stay lit?  ", Some(DRAFT));
    refused(
        "a draft without an id",
        <L as Notes<D>>::save_draft(db, at(READER), &passage(4, "lantern", "", None), None, NOW),
        "invalid_note",
    )?;
    let draft = held(
        "draft",
        <L as Notes<D>>::save_draft(db, at(READER), &input, Some("phone"), NOW),
    )?;
    assert_eq!(
        (draft.id.as_str(), draft.from_device.as_deref()),
        (DRAFT, Some("phone"))
    );
    assert_eq!(draft.body, "Why does it stay lit?");
    refused(
        "take the draft's id as another reader",
        <L as Notes<D>>::save_draft(db, at(OTHER), &input, None, NOW),
        "invalid_note",
    )?;
    let drafts = held("drafts", <L as Notes<D>>::drafts(db, READER))?;
    assert_eq!(drafts.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), [DRAFT]);
    let note = held(
        "insert",
        <L as Notes<D>>::insert(db, READER, BOOK, EDITION, &input, NOW + 1),
    )?;
    assert_eq!((note.id.as_str(), note.revision), (DRAFT, 1));
    assert_eq!((note.body.as_str(), &note.author), ("Why does it stay lit?", &None));
    nothing("drafts after the insert", <L as Notes<D>>::drafts(db, READER))?;
    let replayed = held(
        "insert the same id",
        <L as Notes<D>>::insert(db, READER, BOOK, EDITION, &input, NOW + 2),
    )?;
    assert_eq!(replayed, note);
    refused(
        "insert the same id as another reader",
        <L as Notes<D>>::insert(db, OTHER, BOOK, EDITION, &input, NOW + 2),
        "invalid_note",
    )?;
    let quiet = held(
        "insert quietly",
        <L as Notes<D>>::insert_quietly(db, READER, BOOK, EDITION, &passage(0, "The", "", None), NOW + 3),
    )?;
    let listed = held("for book", <L as Notes<D>>::for_book(db, READER, BOOK))?;
    assert_eq!(listed, [quiet.clone(), note.clone()]);
    let (one, edition) = some("one", held("one", <L as Notes<D>>::one(db, READER, &note.id))?)?;
    assert_eq!((one, edition.as_str()), (note.clone(), EDITION));
    assert!(held("one as another reader", <L as Notes<D>>::one(db, OTHER, &note.id))?.is_none());
    assert_eq!(held("book of", <L as Notes<D>>::book_of(db, &note.id))?, BOOK);
    refused(
        "delete a changed note",
        <L as Notes<D>>::delete(db, READER, &quiet.id, Some(quiet.revision + 1)),
        "note_changed",
    )?;
    assert_eq!(
        held("book of a kept note", <L as Notes<D>>::book_of(db, &quiet.id))?,
        BOOK
    );
    held(
        "delete",
        <L as Notes<D>>::delete(db, READER, &quiet.id, Some(quiet.revision)),
    )?;
    refused(
        "delete a gone note by revision",
        <L as Notes<D>>::delete(db, READER, &quiet.id, Some(quiet.revision)),
        "note_not_found",
    )?;
    refused(
        "delete again",
        <L as Notes<D>>::delete(db, READER, &quiet.id, None),
        "note_not_found",
    )?;
    refused(
        "book of a deleted note",
        <L as Notes<D>>::book_of(db, &quiet.id),
        "note_not_found",
    )?;
    Ok(())
}

pub fn a_note_edit_keeps_its_history_and_refuses_a_stale_revision<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Notes<D>,
{
    let note = held(
        "insert",
        <L as Notes<D>>::insert(
            db,
            READER,
            BOOK,
            EDITION,
            &by("Desk helper", passage(4, "lantern", "First thought.", None)),
            NOW,
        ),
    )?;
    assert_eq!(note.author.as_deref(), Some("Desk helper"));
    let first = held("first revisions", <L as Notes<D>>::revisions(db, READER, &note.id))?.revisions;
    assert_eq!(
        first.iter().map(|r| (r.revision, r.current)).collect::<Vec<_>>(),
        [(1, true)]
    );
    let edited = held(
        "edit",
        <L as Notes<D>>::change(db, READER, &note.id, "  Second thought.  ", NOW + 1, Some(1)),
    )?;
    assert_eq!((edited.revision, edited.body.as_str()), (2, "Second thought."));
    assert_eq!(edited.author, note.author);
    let unchanged = held(
        "edit to the same body",
        <L as Notes<D>>::change(db, READER, &note.id, "Second thought.", NOW + 2, Some(1)),
    )?;
    assert_eq!(unchanged.revision, 2);
    refused(
        "edit at a stale revision",
        <L as Notes<D>>::change(db, READER, &note.id, "Too late.", NOW + 2, Some(1)),
        "note_changed",
    )?;
    refused(
        "edit as another reader",
        <L as Notes<D>>::change(db, OTHER, &note.id, "Not mine.", NOW + 2, None),
        "note_not_found",
    )?;
    let history = held("history", <L as Notes<D>>::revisions(db, READER, &note.id))?.revisions;
    assert_eq!(
        history
            .iter()
            .map(|r| (r.revision, r.reason.as_str(), r.current))
            .collect::<Vec<_>>(),
        [(2, "edit", true), (1, "created", false)]
    );
    refused(
        "restore at a stale revision",
        <L as Notes<D>>::restore(db, READER, &note.id, 1, 1, NOW + 3),
        "note_changed",
    )?;
    refused(
        "restore a revision that never was",
        <L as Notes<D>>::restore(db, READER, &note.id, 9, 2, NOW + 3),
        "note_revision_not_found",
    )?;
    let restored = held("restore", <L as Notes<D>>::restore(db, READER, &note.id, 1, 2, NOW + 3))?;
    assert_eq!((restored.revision, restored.body.as_str()), (3, "First thought."));
    assert_eq!(restored.author, note.author);
    let after = held(
        "history after the restore",
        <L as Notes<D>>::revisions(db, READER, &note.id),
    )?
    .revisions;
    assert_eq!(
        after.first().map(|r| (r.revision, r.reason.as_str(), r.current)),
        Some((3, "restore", true))
    );
    refused(
        "history as another reader",
        <L as Notes<D>>::revisions(db, OTHER, &note.id),
        "note_not_found",
    )?;
    Ok(())
}

fn three_highlights<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    L: Notes<D>,
{
    for (start, later, body) in [
        (0, 0, "A sign of the #Sea"),
        (4, 1, ""),
        (12, 2, "Plans for the #harbour"),
    ] {
        held(
            "insert",
            <L as Notes<D>>::insert(
                db,
                READER,
                BOOK,
                EDITION,
                &passage(start, "lantern", body, None),
                NOW + later,
            ),
        )?;
    }
    Ok(())
}

pub fn an_older_highlight_comes_back_once<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Notes<D> + Highlights<D>,
{
    three_highlights::<D, L>(db)?;
    let later = NOW + 86_400 * DAYS_UNTIL_OLDER + 2;
    let day = |after| Date::at(later, 0).after(after);
    let older = |now, after| held("older", <L as Highlights<D>>::older(db, READER, now, day(after)));
    let kept = |after| {
        held(
            "brought back",
            <L as Highlights<D>>::brought_back(db, READER, day(after)),
        )
    };
    let bring = |after, note: Option<&str>| {
        held(
            "bring back",
            <L as Highlights<D>>::bring_back(db, READER, day(after), note),
        )
    };
    let first = older(later, 0)?;
    let [one, two] = first.as_slice() else {
        return Err(format!("the third is not 60 days old yet: {first:?}"));
    };
    assert_eq!((one.start, one.quote.as_str(), one.is_placed), (0, "lantern", true));
    assert_eq!(kept(0)?, None);
    bring(0, Some(&one.id))?;
    bring(0, Some(&two.id))?;
    assert_eq!(kept(0)?, Some(Some(one.clone())), "the day keeps its first");
    assert_eq!(older(later, 59)?, std::slice::from_ref(two));
    assert_eq!(older(later, DAYS_UNTIL_OLDER)?, first);
    bring(1, None)?;
    assert_eq!(kept(1)?, Some(None));
    empty(
        "another reader",
        &held("older", <L as Highlights<D>>::older(db, OTHER, later, day(0)))?,
    );
    bring(1 + 2 * DAYS_UNTIL_OLDER, None)?;
    assert_eq!(kept(0)?, None, "a day long past is forgotten");
    Ok(())
}

fn highlights_stay_within_some_books<D: Db, L: Highlights<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    for (books, total) in [
        (vec![BOOK.to_owned()], 3),
        (vec!["another".to_owned()], 0),
        (Vec::new(), 0),
    ] {
        let within = <L as Highlights<D>>::page(db, READER, &Filter::default(), None, Some(&books));
        let within = held("page within some books", within)?;
        assert_eq!((within.total, within.books.len()), (total, total.min(1)), "{books:?}");
    }
    Ok(())
}

pub fn highlights_are_filtered_by_tag_and_exported<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Notes<D> + Highlights<D>,
{
    three_highlights::<D, L>(db)?;
    refused(
        "a range that ends before it starts",
        <L as Highlights<D>>::filter_checked(&Filter {
            from: Some(NOW),
            to: Some(NOW),
            ..Filter::default()
        }),
        "invalid_highlight_query",
    )?;
    let tagged = held(
        "filter",
        <L as Highlights<D>>::filter_checked(&Filter {
            q: "  lantern ".to_owned(),
            tag: Some("#Sea".to_owned()),
            ..Filter::default()
        }),
    )?;
    assert_eq!((tagged.q.as_str(), tagged.tag.as_deref()), ("lantern", Some("sea")));
    let all = held(
        "page",
        <L as Highlights<D>>::page(db, READER, &Filter::default(), None, None),
    )?;
    highlights_stay_within_some_books::<D, L>(db)?;
    assert_eq!(all.total, 3);
    assert!(all.next.is_none());
    assert_eq!(all.tags, ["harbour", "sea"]);
    assert_eq!(
        all.books
            .iter()
            .map(|b| (b.id.as_str(), b.title.as_str(), b.count))
            .collect::<Vec<_>>(),
        [(BOOK, TITLE, 3)]
    );
    assert!(
        all.highlights
            .iter()
            .all(|h| h.book_title == TITLE && h.href.as_deref().is_some_and(|href| href.starts_with(HREF)))
    );
    let sea = held(
        "page by tag",
        <L as Highlights<D>>::page(db, READER, &tagged, None, None),
    )?;
    assert_eq!(
        sea.highlights.iter().map(|h| h.note.as_str()).collect::<Vec<_>>(),
        ["A sign of the #Sea"]
    );
    assert_eq!(
        sea.highlights.first().map(|h| h.tags.clone()),
        Some(vec!["sea".to_owned()])
    );
    let recent = Filter {
        from: Some(NOW + 1),
        ..Filter::default()
    };
    assert_eq!(
        held("page from", <L as Highlights<D>>::page(db, READER, &recent, None, None))?.total,
        2
    );
    assert_eq!(
        held(
            "page of another reader",
            <L as Highlights<D>>::page(db, OTHER, &Filter::default(), None, None)
        )?
        .total,
        0
    );
    refused(
        "a malformed cursor",
        <L as Highlights<D>>::page(db, READER, &Filter::default(), Some("later"), None),
        "invalid_highlight_query",
    )?;
    highlights_are_exported_for_an_active_reader::<D, L>(db)?;
    Ok(())
}

fn highlights_are_exported_for_an_active_reader<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    L: Highlights<D>,
{
    let request = |format: &str| ExportRequest {
        language: wordperch_core::language::Language::English,
        format: format.to_owned(),
        filter: Filter::default(),
    };
    refused(
        "an unknown format",
        <L as Highlights<D>>::export_request_checked(&request("pdf")),
        "invalid_export",
    )?;
    let csv = held("csv", <L as Highlights<D>>::export_request_checked(&request("csv")))?;
    let (bytes, name) = held("csv file", <L as Highlights<D>>::file(db, READER, &csv, NOW, None))?;
    assert_eq!(name, "WordPerch highlights 2026-03-01.csv");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.starts_with("Book,Chapter,Highlight,Note,Tags,Created,Updated\r\n"),
        "{text}"
    );
    assert_eq!(text.lines().count(), 4);
    let (bytes, name) = held(
        "markdown file",
        <L as Highlights<D>>::file(db, READER, &request("markdown"), NOW, None),
    )?;
    assert_eq!(name, "WordPerch highlights 2026-03-01.md");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.starts_with("# Highlights\n\n3 highlights."), "{text}");
    assert!(text.contains(&format!("## {TITLE}")), "{text}");
    refused(
        "export as an inactive reader",
        <L as Highlights<D>>::file(db, INACTIVE, &csv, NOW, None),
        "sign_in_required",
    )?;
    Ok(())
}
