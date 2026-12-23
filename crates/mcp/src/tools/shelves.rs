use wordperch_mcp_api::tools::Tool;

use super::{BOOK, Prop, schema, tool};

const SHELF: &str = "A shelf's id, from list_shelves.";
const COLLECTION: &str = "A collection's id, from list_shelves or create_collection.";

pub(super) fn shelf_tools() -> Vec<Tool> {
    use Prop::{Text, Whole};
    vec![
        tool(
            "list_shelves",
            "List shelves",
            "The reader's own shelves and collections, in their order. A collection holds the books put in it; a smart shelf fills itself, so books can't be put in or taken out.",
            false,
            schema(&[], vec![]),
        ),
        tool(
            "get_shelf",
            "Look at a shelf",
            "The books on one of the reader's shelves, up to 30 at a time; page on with offset. Books they keep private from AI are never listed.",
            false,
            schema(
                &["shelf_id"],
                vec![
                    Text("shelf_id", SHELF, Some(64), &[]),
                    Whole("offset", "How many books to skip. Defaults to 0.", 0, 100_000),
                ],
            ),
        ),
    ]
}

pub(super) fn shelf_changes() -> Vec<Tool> {
    use Prop::Text;
    let one_book = || {
        schema(
            &["shelf_id", "book_id"],
            vec![
                Text("shelf_id", COLLECTION, Some(64), &[]),
                Text("book_id", BOOK, Some(200), &[]),
            ],
        )
    };
    vec![
        tool(
            "create_collection",
            "Make a collection",
            "Makes an empty collection that only the reader sees. When they already have a collection with that name, returns that one instead of making another.",
            true,
            schema(
                &["name"],
                vec![
                    Text("name", "The collection's name, up to 80 characters.", Some(80), &[]),
                    Text("description", "What it is for, up to 500 characters.", Some(500), &[]),
                ],
            ),
        ),
        tool(
            "add_to_collection",
            "Add to a collection",
            "Puts one book in one of the reader's collections. Does nothing when it is already there. remove_from_collection undoes it.",
            true,
            one_book(),
        ),
        Tool {
            removes: true,
            ..tool(
                "remove_from_collection",
                "Remove from a collection",
                "Takes one book out of one of the reader's collections. Does nothing when it isn't there. The book itself, its notes and the reader's place stay. add_to_collection undoes it.",
                true,
                one_book(),
            )
        },
    ]
}

pub(super) fn study_tool() -> Tool {
    use Prop::{Text, Whole};
    tool(
        "start_study_session",
        "Start a study session",
        "Starts a quiz on what the reader has read of a book, for them to answer in WordPerch. When they already have one open, keeps it and says how far they are. The questions come from the book without any AI account, and aren't returned here.",
        true,
        schema(
            &["book_id"],
            vec![
                Text("book_id", BOOK, Some(200), &[]),
                Whole("questions", "How many questions to ask. Defaults to 5.", 1, 10),
            ],
        ),
    )
}
