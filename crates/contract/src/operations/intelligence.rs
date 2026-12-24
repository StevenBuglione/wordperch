use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/intelligence/operations/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerStudyStatus",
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
                    "Study request state for the initiating session",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::StudyOperation>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
                error("429"),
            ],
            display: Display::Twin("displayStudyStatus"),
        }],
    },
    PathItem {
        path: "/api/v2/intelligence/operations/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerStudyCancel",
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
            body: None,
            responses: &[
                reply(
                    "200",
                    "Study request state for the initiating session",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::StudyOperation>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
                error("429"),
            ],
            display: Display::Twin("displayStudyCancel"),
        }],
    },
];
