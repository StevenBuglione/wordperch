use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/plugin-views",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "pluginViews",
            summary: None,
            description: Some("Views plugins add to a slot, filtered by who is asking."),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[
                Parameter {
                    name: "slot",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(
                        r#"{"type": "string", "enum": ["home", "book_detail", "settings", "reader"]}"#,
                    ),
                },
                Parameter {
                    name: "book",
                    location: Location::Query,
                    required: Some(false),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "href",
                    location: Location::Query,
                    required: Some(false),
                    description: Some("The chapter open in the reader, for the reader slot."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "maxLength": 512}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The views",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginViews>(),
                    }],
                ),
                error("401"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/plugin-views/{id}/{view}/actions",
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
                name: "view",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 40}"#),
            },
        ],
        operations: &[Operation {
            method: Method::Post,
            id: "pluginViewAction",
            summary: None,
            description: Some(
                "Runs one of the view's declared actions for the reader (#107): a button, a switch or a choice. The plugin answers on the server with the view's new tree; nothing a plugin wrote runs on the device.",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ViewActionInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The view as it is now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginViewOut>(),
                    }],
                ),
                reply("204", "The view shows nothing now", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("502"),
                error("503"),
                error("504"),
            ],
            display: Display::Same,
        }],
    },
];
