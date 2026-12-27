use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

macro_rules! json {
    ($type:ty) => {
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<$type>(),
        }]
    };
}

macro_rules! body {
    ($type:ty) => {
        Some(Body {
            required: true,
            content: json!($type),
        })
    };
}

pub(super) const PAGE: Parameter = Parameter {
    name: "page",
    location: Location::Path,
    required: Some(true),
    description: Some("The page's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

const PAIR: Parameter = Parameter {
    name: "pair",
    location: Location::Path,
    required: Some(true),
    description: Some("The pair's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

pub(super) const CHANGE: Parameter = Parameter {
    name: "change",
    location: Location::Path,
    required: Some(true),
    description: Some("The change's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

pub(super) const BOOK: Parameter = Parameter {
    name: "book",
    location: Location::Path,
    required: Some(true),
    description: Some("The book's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

const QUERY: Parameter = Parameter {
    name: "q",
    location: Location::Query,
    required: Some(false),
    description: Some("Words to look for in titles and blocks."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 200}"#),
};

const IN_BOOK: Parameter = Parameter {
    name: "book",
    location: Location::Query,
    required: Some(false),
    description: Some("Only pages of this book."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

const KIND: Parameter = Parameter {
    name: "kind",
    location: Location::Query,
    required: Some(false),
    description: Some("Only pages of this kind."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 32}"#),
};

pub(super) const BEFORE: Parameter = Parameter {
    name: "before",
    location: Location::Query,
    required: Some(false),
    description: Some("The next of the answer before this one."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 100}"#),
};

pub(super) const BEFORE_CHANGE: Parameter = Parameter {
    name: "before",
    location: Location::Query,
    required: Some(false),
    description: Some("The next of the answer before this one."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 1}"#),
};

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/notebook",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerNotebookHome",
            summary: Some(
                "What the Notes tab shows: recent pages, a journal for each book and one thing worth knowing.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The notebook", json!(t::NotebookHome)),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::Twin("displayNotebookHome"),
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/pages",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerNotePages",
                summary: Some("Finds pages, the most recently changed first, 60 at a time."),
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[QUERY, IN_BOOK, KIND, BEFORE],
                body: None,
                responses: &[
                    reply("200", "Pages", json!(t::NotePages)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "createNotePage",
                summary: Some("Makes a page, in a book or on its own."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: body!(t::NotePageInput),
                responses: &[
                    reply(
                        "201",
                        "The new page and the change that made it",
                        json!(t::NotePageChanged),
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/pages/{page}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerNotePage",
                summary: Some("One page with its blocks, what it links to and what links to it."),
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[PAGE],
                body: None,
                responses: &[
                    reply("200", "The page", json!(t::NotePage)),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::Twin("displayNotePage"),
            },
            Operation {
                method: Method::Delete,
                id: "deleteNotePage",
                summary: Some(
                    "Deletes a page. Undoing the change brings it back for 30 days; then its words are removed for good.",
                ),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[PAGE],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The page as it was and the change that deleted it",
                        json!(t::NotePageChanged),
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/pages/{page}/changes",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "notePageHistory",
                summary: Some("What was changed on a page, newest first, 50 at a time."),
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[PAGE, BEFORE_CHANGE],
                body: None,
                responses: &[
                    reply("200", "Changes", json!(t::NotePageHistory)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::Twin("displayNotePageHistory"),
            },
            Operation {
                method: Method::Post,
                id: "changeNotePage",
                summary: Some(
                    "Applies small operations to a page, all or none. Blocks nobody else touched are changed even when the page moved on.",
                ),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[PAGE],
                body: body!(t::NotePageEdit),
                responses: &[
                    reply("200", "The new revision and the change", json!(t::NotePageChanged)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply(
                        "409",
                        "Something the operations touch has changed, or the operation id was used for something else, which has only a code",
                        json!(t::NotePageConflict),
                    ),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/pages/{page}/markdown",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "notePageMarkdown",
            summary: Some("One page as Markdown. Links to other pages are written [[Title]]."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[PAGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Markdown",
                    &[Media {
                        media_type: "text/markdown",
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/pairs/{pair}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeNotePair",
            summary: Some(
                "Takes away the link between two lines in the notes on two books. It goes from both pages and is never made again.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[PAIR],
            body: None,
            responses: &[
                reply("204", "Removed", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/changes/{change}/undo",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "undoNotePageChange",
            summary: Some(
                "Undoes one change on every page it touched. What was changed again afterwards stays, and is named. Undoing twice changes nothing more.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[CHANGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What was put back and what was left alone",
                    json!(t::NotePageUndone),
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::Twin("displayUndoNotePageChange"),
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/books/{book}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerBookJournal",
            summary: Some(
                "A book's journal: its pages, open questions, and highlights, notes and questions no page has used yet.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[BOOK, BEFORE],
            body: None,
            responses: &[
                reply("200", "The journal", json!(t::BookJournal)),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::Twin("displayBookJournal"),
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/books/{book}/one-page",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "putReaderBookOnOnePage",
            summary: Some(
                "Puts what the reader kept from a finished book on one page, or brings that page up to date. What they changed on it by hand stays.",
            ),
            description: Some(
                "The page is made by the reader's chosen model as a task they can follow and stop. A book they haven't finished, a private book and a book they kept nothing from are each refused.",
            ),
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[BOOK],
            body: body!(t::OnePageRequest),
            responses: &[
                reply("200", "The task", json!(t::AiTask)),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
