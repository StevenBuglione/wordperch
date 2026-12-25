use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/books/{id}/details",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "bookDetails",
            summary: None,
            description: Some(
                "What is known about any book, and which source each detail came from. A borrowed book can be read about but not changed.",
            ),
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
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
        path: "/api/v2/books/{id}/details/{field}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "editBookDetail",
                summary: None,
                description: Some(
                    "Changes one detail. It stays on top of every source and of the connected library's next sync, and is never sent to that library. For a private book only its owner may do this. For any other book it needs the permission to edit details.",
                ),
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
                id: "restoreBookDetail",
                summary: None,
                description: Some(
                    "Takes a change back, so that the best other source, or what the connected library says now, shows again.",
                ),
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
