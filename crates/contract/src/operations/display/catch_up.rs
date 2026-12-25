use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/display/books/{id}/catch-up",
    parameters: &[],
    operations: &[
        Operation {
            method: Method::Get,
            id: "displayCatchUp",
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
                    "Where a paired display's reader stopped, their last lines and highlights, and the written catch-up if one that fits is kept. Never asks an AI.",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BookCatchUp>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        },
        Operation {
            method: Method::Post,
            id: "displayAskCatchUp",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::UseAi),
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
                    schema: Schema::of::<t::CatchUpAsk>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "One or two BookCatchUp lines. The first comes at once. When its state is making, a second one follows with the written catch-up, or with failed.",
                    &[Media {
                        media_type: "application/x-ndjson",
                        schema: Schema::of::<t::BookCatchUp>(),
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
        },
    ],
}];
