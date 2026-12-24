use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/note-drafts",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getNoteDrafts",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NoteDrafts>(),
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
        path: "/api/v2/note-drafts/{draft}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "deleteNoteDraftsDraft",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "draft",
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
        }],
    },
];
