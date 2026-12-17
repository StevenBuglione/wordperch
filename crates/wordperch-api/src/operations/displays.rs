//! The `displays` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/displays/{id}/presentation",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Post,
                id: "postDisplaysIdPresentation",
                summary: None,
                description: None,
                public: false,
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
                        schema: Schema::of::<t::PresentOnDisplayRequest>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "OK",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::DisplayPresentationView>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteDisplaysIdPresentation",
                summary: None,
                description: None,
                public: false,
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
                    reply("204", "Done", &[]),
                    error("400"),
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
        path: "/api/v2/displays/{id}/presentation/save-draft",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postDisplaysIdPresentationSaveDraft",
            summary: None,
            description: None,
            public: false,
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
                    schema: Schema::of::<t::SaveDisplayDraftRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::StudyNote>(),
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
        path: "/api/v2/displays/{id}/presentation/undo",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postDisplaysIdPresentationUndo",
            summary: None,
            description: None,
            public: false,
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
                    schema: Schema::of::<t::UndoDisplayNoteRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::StudyNote>(),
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
];
