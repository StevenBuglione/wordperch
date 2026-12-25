use crate::operations::note_pages::{BEFORE, BEFORE_CHANGE, BOOK, CHANGE, PAGE};
use crate::operations::{Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/me/notebook",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayNotebookHome",
            summary: Some(
                "A paired display's notebook: recent pages, a journal for each book and one thing worth knowing. Only books its reader can open.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The notebook",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NotebookHome>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/notebook/books/{book}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayBookJournal",
            summary: Some("A book's pages, open questions and what no page has used yet, for a paired display."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[BOOK, BEFORE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The journal",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BookJournal>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/notebook/pages/{page}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayNotePage",
            summary: Some("A page with its blocks and their sources, for a paired display."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[PAGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The page",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NotePage>(),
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
        path: "/api/v2/display/me/notebook/pages/{page}/changes",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayNotePageHistory",
            summary: Some("What changed on a page, the newest first, for a paired display."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[PAGE, BEFORE_CHANGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Changes",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NotePageHistory>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/notebook/pages/{page}/changes/{change}/undo",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "displayUndoNotePageChange",
            summary: Some(
                "Undoes one change from the history of a page a paired display shows, on every page it touched. Refused when its reader can't open one of them, and when the change made a page, because undoing it would delete that page.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[PAGE, CHANGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What was put back and what was left alone",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NotePageUndone>(),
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
];
