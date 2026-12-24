use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/notebook/review",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerGradeCard",
            summary: None,
            description: Some(
                "Record a due flashcard once. The same operation returns the latest schedule. No answer text or model request.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "X-WordPerch-Reader",
                location: Location::Header,
                required: None,
                description: Some("Reject a queued change if the signed-in reader changed."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::CardGrade>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Current review state",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CardReview>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("422"),
                error("503"),
                error("415"),
            ],
            display: Display::Twin("displayGradeCard"),
        }],
    },
    PathItem {
        path: "/api/v2/notebook",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerNotebook",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ReadOwn, Scope::NotesRead),
            parameters: &[
                Parameter {
                    name: "before",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "afterId",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Up to sixty entries. Supply both cursor fields together to continue.",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NotebookPage>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displayNotebook"),
        }],
    },
];
