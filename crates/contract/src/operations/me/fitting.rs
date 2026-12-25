use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

const ID: Parameter = Parameter {
    name: "id",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/added-books/{id}/answer",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "answerAddedBook",
            summary: None,
            description: Some(
                "Answers the one question a book can have. No answer ever leads to another question. The book is not asked about or placed by itself again after none of them.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[ID],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AddedBookAnswer>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The book where it is now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBook>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/undo",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "undoAddedBook",
            summary: None,
            description: Some(
                "Takes back everything in fitted as one step. The book stays, with its file's own details, and is not placed there again by itself.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[ID],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The book as it was added",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBook>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/search",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "searchAddedBook",
            summary: None,
            description: Some(
                "Asks the outside sources that are on which book this could be. Answer with one of the candidates to take it. Nothing changes before that.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[ID],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AddedBookSearch>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "What they found, in the admin's order of sources",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBookSearched>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/lookup",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Post,
                id: "lookUpAddedBook",
                summary: None,
                description: Some(
                    "Looks the book up again in every source that is on. What a person changed stays, and no question comes back.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[ID],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The book, being looked up",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBook>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "leaveAddedBookAsItIs",
                summary: None,
                description: Some(
                    "Goes back to what the file says: everything people changed and sources found is taken off, and the book is not looked up again by itself.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[ID],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The book as its file has it",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBook>(),
                        }],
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
        path: "/api/v2/admin/shared-books/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "sharedBook",
                summary: None,
                description: Some(
                    "Whether a book is one that somebody added and shared, and who. Not found for any other book, private ones included.",
                ),
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[ID],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The shared book",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SharedBook>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeSharedBook",
                summary: None,
                description: Some(
                    "Removes a book somebody shared, for everyone. Progress and notes stay, and the same file added again brings them back.",
                ),
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[ID],
                body: None,
                responses: &[
                    reply("204", "Removed", &[]),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
