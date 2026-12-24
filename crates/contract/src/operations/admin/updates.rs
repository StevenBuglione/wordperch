use crate::operations::{
    Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/server-update",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "serverUpdate",
                summary: None,
                description: Some(
                    "The version this server runs, the newest one, and the update that is running or ended last.",
                ),
                needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The versions",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerUpdate>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "startServerUpdate",
                summary: None,
                description: Some(
                    "Starts the update to the newest version. The request names only the version: the computer the server runs on finds it at the source its owner chose and checks it. A version that isn't the newest one is 409 version_changed, and a server that can't replace itself answers 409 updates_elsewhere. It needs the admin's signed-in session; an API key isn't enough.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerVersionChoice>(),
                    }],
                }),
                responses: &[
                    reply(
                        "202",
                        "The update has begun",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerUpdate>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/server-update/back",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "goBackServer",
            summary: None,
            description: Some(
                "Goes back to the version before the last update, which the request names. It isn't put on again by itself afterwards. It needs the admin's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ServerVersionChoice>(),
                }],
            }),
            responses: &[
                reply(
                    "202",
                    "Going back has begun",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerUpdate>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/server-update/automatic",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "chooseAutomaticUpdates",
            summary: None,
            description: Some("Turns updates at night on or off."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AutomaticUpdates>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The versions, with the choice kept",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerUpdate>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
