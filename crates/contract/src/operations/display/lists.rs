use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/me/lists",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayReadingLists",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "book",
                location: Location::Query,
                required: Some(false),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's Kavita reading lists",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReadingLists>(),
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
        path: "/api/v2/display/me/lists/{list}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayReadingList",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "list",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 275}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "A reading list's books the reader may see",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReadingListDetail>(),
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
        path: "/api/v2/display/me/up-next",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "displayReorderUpNext",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::UpNextOrder>(),
                }],
            }),
            responses: &[
                reply("204", "Up next is in the new order", &[]),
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
        path: "/api/v2/display/me/credentials",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listDisplayCredentials",
            summary: None,
            description: Some("On a paired TV, the reader's secrets without their values, to look at only."),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Slots and secrets",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CredentialList>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
