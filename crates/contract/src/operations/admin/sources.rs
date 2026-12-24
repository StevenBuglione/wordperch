use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/sources",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminSources",
            summary: Some(
                "The outside sources that are asked about authors and books, in order, and how far they are.",
            ),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The sources whose plugins are on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::OutsideSources>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/sources/plugins/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The id of the plugin that asks the source."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "adminSourceSwitch",
            summary: Some("Turns a source's lookups on or off. Off hides what it said, and on brings it back."),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::OutsideSourceSwitch>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The sources as they are now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::OutsideSources>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/sources/{subject}",
        parameters: &[Parameter {
            name: "subject",
            location: Location::Path,
            required: Some(true),
            description: Some("What the order is for."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "enum": ["people", "books"]}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "adminSourcesOrder",
            summary: Some(
                "Chooses which source comes first. What is shown changes at once, without asking anyone again.",
            ),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::OutsideSourceOrder>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The sources in their new order",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::OutsideSources>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
