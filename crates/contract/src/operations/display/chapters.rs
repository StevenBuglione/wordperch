use crate::operations::books::xray::{WITHIN_AT, WITHIN_HREF};
use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/editions/{edition}/chapters",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getDisplayCompletedChapters",
            summary: None,
            description: Some("The chapters the TV's reader completed: recorded ones, and any read through"),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "edition",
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
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CompletedChapters>(),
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
        path: "/api/v2/display/editions/{edition}/chapters/complete",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "displayCompleteChapter",
            summary: None,
            description: Some(
                "Records a chapter the TV's reader read through as completed; refused with chapter_not_read until it is",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "edition",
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
                    schema: Schema::of::<t::ChapterCompleteInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Every chapter completed so far",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CompletedChapters>(),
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
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/books/{id}/debrief",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayChapterDebrief",
            summary: Some("A chapter's debrief for the reader shown on this TV, up to their confirmed reading."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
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
                    name: "chapter",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                WITHIN_HREF,
                WITHIN_AT,
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ChapterDebrief>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
