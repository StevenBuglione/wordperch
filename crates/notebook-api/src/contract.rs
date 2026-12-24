use std::fmt::Debug;

use wordperch_contract::types::{
    NoteBlockInput, NoteChangeBlock, NoteInsertBlock, NoteOperation, NotePageChangeOrigin, NoteRemoveBlock,
};
use wordperch_core::db::Db;
use wordperch_library_api::notes::Note;

use crate::{
    Applied, Asked, Draft, Edits, NewPage, Notebook, NotedBook, Operation, Outcome, PageEdit, Place, Ports, Reading,
    Search, Spot, Step,
};

const NOW: i64 = 1_800_000_000_000;

#[derive(Debug, Clone, Copy)]
pub struct NoBooks;

impl<D: Db> Ports<D> for NoBooks {
    fn work(_: &D::Conn, book: &str) -> Result<String, D::Failure> {
        Ok(book.to_owned())
    }

    fn title(_: &D::Conn, book: &str) -> Result<String, D::Failure> {
        Ok(book.to_owned())
    }

    fn private(_: &D::Conn, _: &str, _: &str) -> Result<bool, D::Failure> {
        Ok(false)
    }

    fn noted_books(_: &D::Conn, _: &str) -> Result<Vec<NotedBook>, D::Failure> {
        Ok(Vec::new())
    }

    fn notes(_: &D::Conn, _: &str, _: &str) -> Result<Vec<Note>, D::Failure> {
        Ok(Vec::new())
    }

    fn asked(_: &D::Conn, _: &str, _: &str, _: Option<&Place>) -> Result<Vec<Asked>, D::Failure> {
        Ok(Vec::new())
    }

    fn here(_: &D::Conn, _: &str, _: &str) -> Result<Option<Place>, D::Failure> {
        Ok(None)
    }

    fn carried(_: &D::Conn, _: &Place, _: &str) -> Result<Option<Spot>, D::Failure> {
        Ok(None)
    }

    fn reading(_: &D::Conn, _: &str, _: &str, _: &[&str]) -> Result<Reading, D::Failure> {
        Ok(Reading::default())
    }

    fn passed(_: &D::Conn, _: &Place, ends: &[(String, i32)]) -> Result<Vec<bool>, D::Failure> {
        Ok(vec![false; ends.len()])
    }
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn paragraph(id: &str, text: &str) -> NoteBlockInput {
    NoteBlockInput {
        id: Some(id.to_owned()),
        kind: "paragraph".to_owned(),
        text: text.to_owned(),
        depth: None,
        fields: None,
        spans: None,
        sources: None,
    }
}

fn page(id: &str, blocks: &[(&str, &str)]) -> Step {
    Step::Make(NewPage {
        id: Some(id.to_owned()),
        title: "Lighthouses".to_owned(),
        kind: None,
        book: None,
        layout: None,
        blocks: blocks
            .iter()
            .map(|(id, text)| Draft {
                block: paragraph(id, text),
                places: Vec::new(),
            })
            .collect(),
        places: Vec::new(),
    })
}

fn edit(page: &str, revision: i64, operation: NoteOperation) -> Step {
    Step::Edit(PageEdit {
        page: page.to_owned(),
        revision,
        operations: vec![Operation {
            operation,
            places: Vec::new(),
        }],
    })
}

fn rewrite(block: &str, text: &str) -> NoteOperation {
    NoteOperation::Change(NoteChangeBlock {
        r#type: "change".to_owned(),
        block: block.to_owned(),
        kind: None,
        text: Some(text.to_owned()),
        depth: None,
        fields: None,
        spans: None,
        sources: None,
    })
}

fn by(origin: NotePageChangeOrigin, operation: &str, step: Step) -> Edits {
    Edits {
        origin,
        ..Edits::by_hand(operation.to_owned(), step)
    }
}

fn applied<D: Db, T: Notebook<D>>(db: &D::Conn, reader: &str, edits: &Edits) -> Result<Applied, String>
where
    D::Failure: Debug,
{
    match held("apply", T::apply::<NoBooks>(db, reader, edits, NOW))? {
        Outcome::Applied(applied) => Ok(applied),
        Outcome::Conflict(conflict) => Err(format!("a conflict: {conflict:?}")),
    }
}

fn texts<D: Db, T: Notebook<D>>(db: &D::Conn, reader: &str, id: &str) -> Result<Vec<String>, String>
where
    D::Failure: Debug,
{
    let page = held("page", T::page(db, reader, id))?;
    Ok(page.blocks.into_iter().map(|block| block.text).collect())
}

pub fn a_page_is_made_read_changed_searched_and_deleted<D: Db, T: Notebook<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let hand = NotePageChangeOrigin::Reader;
    applied::<D, T>(
        db,
        "ann",
        &by(hand, "make-page", page("page-one", &[("a", "The lamp turns.")])),
    )?;
    let insert = NoteOperation::Insert(NoteInsertBlock {
        r#type: "insert".to_owned(),
        block: paragraph("b", "The keeper sleeps."),
        after: Some("a".to_owned()),
        before: None,
    });
    applied::<D, T>(db, "ann", &by(hand, "add-block", edit("page-one", 1, insert)))?;
    assert_eq!(
        texts::<D, T>(db, "ann", "page-one")?,
        ["The lamp turns.", "The keeper sleeps."]
    );
    let find = |q: &str| Search {
        q: Some(q.to_owned()),
        ..Search::default()
    };
    let found = held("search", T::pages::<NoBooks>(db, "ann", &find("KEEPER")))?;
    assert_eq!(found.pages.len(), 1);
    applied::<D, T>(db, "ann", &by(hand, "delete-page", Step::Delete("page-one".to_owned())))?;
    assert!(T::page(db, "ann", "page-one").is_err(), "a deleted page is gone");
    assert_eq!(
        held("search", T::pages::<NoBooks>(db, "ann", &find("keeper")))?
            .pages
            .len(),
        0
    );
    Ok(())
}

pub fn a_block_edited_since_is_refused_and_another_is_not<D: Db, T: Notebook<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let hand = NotePageChangeOrigin::Reader;
    applied::<D, T>(
        db,
        "ann",
        &by(hand, "make-page", page("page-one", &[("a", "One"), ("b", "Two")])),
    )?;
    let first = by(hand, "edit-first", edit("page-one", 1, rewrite("a", "Uno")));
    let once = applied::<D, T>(db, "ann", &first)?;
    applied::<D, T>(
        db,
        "ann",
        &by(hand, "edit-second", edit("page-one", 1, rewrite("b", "Due"))),
    )?;
    let stale = by(hand, "edit-stale", edit("page-one", 1, rewrite("a", "Ein")));
    let Outcome::Conflict(conflict) = held("stale", T::apply::<NoBooks>(db, "ann", &stale, NOW))? else {
        return Err("a stale edit was applied".to_owned());
    };
    assert_eq!(conflict.blocks.first().map(|block| block.text.as_str()), Some("Uno"));
    let again = applied::<D, T>(db, "ann", &first)?;
    assert!(again.repeated && again.change.id == once.change.id);
    assert_eq!(texts::<D, T>(db, "ann", "page-one")?, ["Uno", "Due"]);
    Ok(())
}

pub fn an_undo_keeps_what_came_later<D: Db, T: Notebook<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let hand = NotePageChangeOrigin::Reader;
    applied::<D, T>(
        db,
        "ann",
        &by(hand, "make-page", page("page-one", &[("a", "One"), ("b", "Two")])),
    )?;
    let first = applied::<D, T>(
        db,
        "ann",
        &by(hand, "edit-first", edit("page-one", 1, rewrite("a", "Uno"))),
    )?;
    applied::<D, T>(
        db,
        "ann",
        &by(hand, "edit-second", edit("page-one", 1, rewrite("b", "Due"))),
    )?;
    let undone = held("undo", T::undo(db, "ann", &first.change.id, NOW))?;
    assert_eq!(undone.kept.len(), 0);
    assert_eq!(texts::<D, T>(db, "ann", "page-one")?, ["One", "Due"]);
    Ok(())
}

pub fn tidying_never_touches_the_readers_words<D: Db, T: Notebook<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let hand = NotePageChangeOrigin::Reader;
    applied::<D, T>(db, "ann", &by(hand, "make-page", page("page-one", &[("a", "Mine")])))?;
    let tidy = NotePageChangeOrigin::Tidy;
    let remove = NoteOperation::Remove(NoteRemoveBlock {
        r#type: "remove".to_owned(),
        block: "a".to_owned(),
    });
    for (operation, step) in [
        ("tidy-change", edit("page-one", 1, rewrite("a", "Better"))),
        ("tidy-remove", edit("page-one", 1, remove)),
        ("tidy-delete", Step::Delete("page-one".to_owned())),
    ] {
        let refused = T::apply::<NoBooks>(db, "ann", &by(tidy, operation, step), NOW);
        assert!(refused.is_err(), "{operation} was allowed");
    }
    assert_eq!(texts::<D, T>(db, "ann", "page-one")?, ["Mine"]);
    Ok(())
}

pub fn a_reader_never_sees_another_readers_page<D: Db, T: Notebook<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let hand = NotePageChangeOrigin::Reader;
    let made = applied::<D, T>(db, "ann", &by(hand, "make-page", page("page-one", &[("a", "Mine")])))?;
    assert!(T::page(db, "bob", "page-one").is_err());
    assert!(T::history(db, "bob", "page-one", None).is_err());
    assert!(T::undo(db, "bob", &made.change.id, NOW).is_err());
    let theirs = by(hand, "bobs-edit", edit("page-one", 1, rewrite("a", "Theirs")));
    assert!(T::apply::<NoBooks>(db, "bob", &theirs, NOW).is_err());
    let listed = held("list", T::pages::<NoBooks>(db, "bob", &Search::default()))?;
    assert_eq!(listed.pages.len(), 0);
    assert_eq!(texts::<D, T>(db, "ann", "page-one")?, ["Mine"]);
    Ok(())
}

#[macro_export]
macro_rules! notebook_contract {
    ($db:ty, $notebook:ty, $fresh:expr) => {
        $crate::notebook_contract!(@each $db, $notebook, $fresh,
            a_page_is_made_read_changed_searched_and_deleted,
            a_block_edited_since_is_refused_and_another_is_not,
            an_undo_keeps_what_came_later,
            tidying_never_touches_the_readers_words,
            a_reader_never_sees_another_readers_page
        );
    };
    (@each $db:ty, $notebook:ty, $fresh:expr, $($name:ident),+) => {
        $(
            #[test]
            fn $name() {
                let db = $fresh;
                $crate::contract::$name::<$db, $notebook>(&db).unwrap();
            }
        )+
    };
}
