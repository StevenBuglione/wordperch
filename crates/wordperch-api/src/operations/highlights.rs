//! The `highlights` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/highlights",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerHighlights",
            summary: None,
            description: None,
            public: false,
            parameters: &[
                Parameter {
                    name: "q",
                    location: Location::Query,
                    required: None,
                    description: Some(
                        "Every word must match the passage, the note, the book title or the chapter; a #word is a tag.",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "book",
                    location: Location::Query,
                    required: None,
                    description: Some("One book's id."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "tag",
                    location: Location::Query,
                    required: None,
                    description: Some("One tag, without #."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "from",
                    location: Location::Query,
                    required: None,
                    description: Some("Created at or after, in epoch seconds."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "to",
                    location: Location::Query,
                    required: None,
                    description: Some("Created before, in epoch seconds."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "cursor",
                    location: Location::Query,
                    required: None,
                    description: Some("The page before's next."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Up to fifty of the reader's own highlights, newest first; the first page also lists their books and tags.",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::HighlightPage>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displayHighlights"),
        }],
    },
    PathItem {
        path: "/api/v2/highlights/export-link",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerHighlightExportLink",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::HighlightExportRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "A one-use link to the highlights export",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ExportLink>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("422"),
                error("503"),
                error("400"),
                error("413"),
                error("415"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/highlights/export",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerHighlightExport",
            summary: None,
            description: None,
            public: false,
            parameters: &[
                Parameter {
                    name: "format",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["markdown", "csv"]}"#),
                },
                Parameter {
                    name: "q",
                    location: Location::Query,
                    required: None,
                    description: Some(
                        "Every word must match the passage, the note, the book title or the chapter; a #word is a tag.",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "book",
                    location: Location::Query,
                    required: None,
                    description: Some("One book's id."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "tag",
                    location: Location::Query,
                    required: None,
                    description: Some("One tag, without #."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "from",
                    location: Location::Query,
                    required: None,
                    description: Some("Created at or after, in epoch seconds."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "to",
                    location: Location::Query,
                    required: None,
                    description: Some("Created before, in epoch seconds."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "ticket",
                    location: Location::Query,
                    required: Some(false),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "minLength": 43, "maxLength": 43}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The highlights as Markdown or CSV, as an attachment",
                    &[
                        Media {
                            media_type: "text/markdown",
                            schema: Schema::Json(r#"{"type": "string"}"#),
                        },
                        Media {
                            media_type: "text/csv",
                            schema: Schema::Json(r#"{"type": "string"}"#),
                        },
                    ],
                ),
                error("401"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
