use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/books/{id}/cover",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "bookCover",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
                },
                Parameter {
                    name: "of",
                    location: Location::Query,
                    required: None,
                    description: Some("`found` asks for the cover beneath a chosen one."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["found"]}"#),
                },
                Parameter {
                    name: "size",
                    location: Location::Query,
                    required: None,
                    description: Some(
                        "`small` is at most 240 pixels wide, for lists and circles. `medium` is at most 540, for posters and cards. Neither is ever enlarged. Without it the full picture is sent.",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["small", "medium"]}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Authorized book cover",
                    &[
                        Media {
                            media_type: "image/jpeg",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/png",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/webp",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/gif",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                    ],
                ),
                reply("304", "The reader already has this cover at this size", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("getDisplayCoversId"),
        }],
    },
    PathItem {
        path: "/api/v2/books/{id}/own-cover",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "chooseOwnCover",
                summary: Some("Shows a person's own picture as the book's cover. At most 10 MB."),
                description: Some(
                    "For a private book only its owner sees it. For any other book everyone does, and it needs the permission to edit details. The library's own cover is never changed.",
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
                        media_type: "application/octet-stream",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The book's own cover as this reader sees it now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::BookOwnCover>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "takeBackOwnCover",
                summary: Some(
                    "Takes the chosen picture or the drawn cover away, so that the library's own cover shows again.",
                ),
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
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The book's own cover as this reader sees it now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::BookOwnCover>(),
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
        path: "/api/v2/books/{id}/drawn-cover",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "chooseDrawnCover",
            summary: Some("Shows the cover the app draws instead of the book's picture."),
            description: Some(
                "Takes the place of a chosen picture, and that picture is deleted. A book that has no cover beneath it only loses the chosen picture. Taking the own cover back undoes it.",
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
                reply(
                    "200",
                    "The book's own cover as this reader sees it now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BookOwnCover>(),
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
