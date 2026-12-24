use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/added-books",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "addedBooks",
                summary: None,
                description: Some(
                    "The books this person added themselves (#374), newest first, with the files that are still on their way. Nobody else can list them.",
                ),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What this person is adding or has added",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBooks>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "announceBook",
                summary: None,
                description: Some(
                    "Announces a file to add. No library or folder is asked for. The same key answers with the same item, so a lost answer never adds a book twice.",
                ),
                needs: Needs::Permission(Permission::Upload),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBookInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The file as the server keeps it",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBook>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                    error("507"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "addedBook",
                summary: None,
                description: Some("How far one file is. After a break, sending goes on at received."),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The file and how far it is",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBook>(),
                        }],
                    ),
                    error("401"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeAddedBook",
                summary: None,
                description: Some(
                    "Stops an unfinished file, or removes a book this person added. Their progress and notes stay, and the same file added again brings them back.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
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
    PathItem {
        path: "/api/v2/me/added-books/{id}/file",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "sendBookPart",
            summary: None,
            description: Some(
                "Sends the next part of a file. An unfinished file is kept for seven days, also when the app or the server restarts.",
            ),
            needs: Needs::Permission(Permission::Upload),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "from",
                    location: Location::Query,
                    required: Some(true),
                    description: Some("Where this part starts: the item's received."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer", "minimum": 0}"#),
                },
            ],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/octet-stream",
                    schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The file and how far it is",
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
                error("413"),
                error("415"),
                error("422"),
                error("503"),
                error("507"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/audience",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "shareAddedBook",
            summary: None,
            description: Some(
                "Shows an added book to everyone, or only to the person who added it. It keeps its id, progress and notes.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AddedBookAudienceInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The book and who sees it",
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
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/details",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "addedBookDetails",
            summary: None,
            description: Some("What is known about an added book, and which source each detail came from."),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The details and where each came from",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBookDetails>(),
                    }],
                ),
                error("401"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/added-books/{id}/details/{field}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "editAddedBookDetail",
                summary: None,
                description: Some("Changes one detail. A person's change stays on top of every source."),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[
                    Parameter {
                        name: "id",
                        location: Location::Path,
                        required: Some(true),
                        description: None,
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                    Parameter {
                        name: "field",
                        location: Location::Path,
                        required: Some(true),
                        description: Some("title, authors, series, number, description, date, language or publisher."),
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                ],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AddedBookDetailInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The details",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBookDetails>(),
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
            },
            Operation {
                method: Method::Delete,
                id: "restoreAddedBookDetail",
                summary: None,
                description: Some("Takes a change back, so that the best other source shows again."),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[
                    Parameter {
                        name: "id",
                        location: Location::Path,
                        required: Some(true),
                        description: None,
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                    Parameter {
                        name: "field",
                        location: Location::Path,
                        required: Some(true),
                        description: Some("title, authors, series, number, description, date, language or publisher."),
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                ],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The details",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AddedBookDetails>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
