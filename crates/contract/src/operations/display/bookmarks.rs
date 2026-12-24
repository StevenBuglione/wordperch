use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/books/{id}/bookmarks",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "displayBookmarks",
                summary: None,
                description: None,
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
                        "The paired reader's bookmarks in this book, in reading order",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderBookmarks>(),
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
                method: Method::Post,
                id: "displayAddBookmark",
                summary: None,
                description: None,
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
                        schema: Schema::of::<t::ReaderBookmarkInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The bookmark; marking the same place again returns the one already kept",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderBookmark>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/display/bookmarks/{bookmark}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "displayDeleteBookmark",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "bookmark",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 36, "maxLength": 36}"#),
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
        }],
    },
];
