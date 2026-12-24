use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

const fn id(name: &'static str) -> Parameter {
    Parameter {
        name,
        location: Location::Path,
        required: Some(true),
        description: None,
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string"}"#),
    }
}

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/auth/session",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "sessionState",
            summary: Some("Whether this sign-in is still active, and if not whether it was ended from another device"),
            description: None,
            needs: Needs::Nobody("it answers whether the session still counts"),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The sign-in",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SessionState>(),
                    }],
                ),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/devices",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listMyDevices",
            summary: Some("Every phone, tablet, browser and TV signed in to this account"),
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The devices",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SignedInDevices>(),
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
        path: "/api/v2/me/devices/sign-out-others",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "signOutMyOtherDevices",
            summary: Some("End every other sign-in of this account, TVs included"),
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SignOutOthers>(),
                }],
            }),
            responses: &[
                reply("204", "Signed out", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/devices/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "renameMyDevice",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[id("id")],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DeviceName>(),
                    }],
                }),
                responses: &[
                    reply("204", "Renamed", &[]),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "signOutMyDevice",
                summary: Some("End one sign-in with its notifications and its access to administration"),
                description: None,
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[id("id")],
                body: None,
                responses: &[
                    reply("204", "Signed out", &[]),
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
        path: "/api/v2/me/devices/{id}/test",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "testMyDevice",
            summary: Some("Send a test notification to one device"),
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[id("id")],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The outcome",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PushTestResult>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/readers/{id}/devices",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminReaderDevices",
            summary: Some("Someone's devices: name, type and last activity only"),
            description: None,
            needs: Needs::Permission(Permission::ManagePeople),
            parameters: &[id("id")],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The devices",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::HouseholdDevices>(),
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
        path: "/api/v2/admin/readers/{id}/devices/{device}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "adminSignOutReaderDevice",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ManagePeople),
            parameters: &[id("id"), id("device")],
            body: None,
            responses: &[
                reply("204", "Signed out", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
