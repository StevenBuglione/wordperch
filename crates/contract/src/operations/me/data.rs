use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/export",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerExport",
            summary: None,
            description: None,
            needs: Needs::Ticketed(Permission::ReadOwn, None),
            parameters: &[Parameter {
                name: "ticket",
                location: Location::Query,
                required: Some(false),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 43, "maxLength": 43}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's export: a ZIP, or wordperch.json alone (application/json) when the link chose json",
                    &[Media {
                        media_type: "application/zip",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/books/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "readerForgetBook",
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
                    "204",
                    "The reader's place, notes and questions in the book are gone",
                    &[],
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
        path: "/api/v2/me/ask-history",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "readerClearAskHistory",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: None,
            responses: &[reply("204", "Cleared", &[]), error("401"), error("403"), error("503")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/export-link",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerExportLink",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: Some(Body {
                required: false,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ExportOptions>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "A one-use link to the reader's export",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ExportLink>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/inbox",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerInbox",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "helpers",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The app knows news of the kind `helper`. Without it a helper's message comes as `admin`",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "boolean"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's news, newest first",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::Inbox>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Twin("displayInbox"),
        }],
    },
    PathItem {
        path: "/api/v2/me/inbox/seen",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerInboxSeen",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply("204", "Everything up to now is read", &[]),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::Twin("displayInboxSeen"),
        }],
    },
];
