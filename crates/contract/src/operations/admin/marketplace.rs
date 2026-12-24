use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/marketplace",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getMarketplace",
            summary: None,
            description: Some(
                "Every plugin the owner can install, with nothing to add first: what ships beside the server, then each added registry. Installed ones carry their state, and an AI plugin its program's.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The marketplace",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::Marketplace>(),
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
        path: "/api/v2/admin/marketplace/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeMarketplaceItem",
            summary: None,
            description: Some(
                "Removes an installed plugin. For an AI, signIns says whether readers' sign-ins to it stay on the server for a later install or are deleted.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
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
                    name: "signIns",
                    location: Location::Query,
                    required: Some(false),
                    description: Some("Needed for an AI plugin"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["keep", "delete"]}"#),
                },
            ],
            body: None,
            responses: &[
                reply("204", "Removed", &[]),
                reply(
                    "422",
                    "Refused, with the reason in plain words",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("503"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/marketplace/{id}/get",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "getMarketplaceItem",
            summary: None,
            description: Some(
                "Installs or updates one item, or starts a stopped install again. An AI plugin then downloads its vendor's program, prepares its sandbox and checks it; the item's progress has each step.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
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
                    schema: Schema::of::<t::MarketplaceGet>(),
                }],
            }),
            responses: &[
                reply(
                    "202",
                    "Installed, or on its way",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MarketplaceItem>(),
                    }],
                ),
                reply(
                    "409",
                    "It changed since the owner saw it, is blocked, or needs the owner to allow more",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused, with the reason in plain words",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/marketplace/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "cancelMarketplaceItem",
            summary: None,
            description: Some("Stops an install that is under way. What was already working keeps working."),
            needs: Needs::Permission(Permission::ManageServer),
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
                    "The item",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MarketplaceItem>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugin-updates",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getPluginUpdates",
                summary: None,
                description: Some("Updates for installed plugins and AI programs, and the latest changes"),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The updates",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginUpdates>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "setPluginUpdates",
                summary: None,
                description: Some(
                    "Lets reviewed plugins and AI programs update themselves while nobody reads or chats, or stops that",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginUpdatesChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The updates",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginUpdates>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "updateAllPlugins",
                summary: None,
                description: Some("Installs every update that asks for nothing new. The others wait for the owner."),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "202",
                        "Updated, or on its way",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginUpdatesStarted>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/plugin-updates/{kind}/{id}/update",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "updatePlugin",
            summary: None,
            description: Some("Installs one update. A plugin that fails its check is put back as it was."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[
                Parameter {
                    name: "kind",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["plugin", "program"]}"#),
                },
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::MarketplaceGet>(),
                }],
            }),
            responses: &[
                reply(
                    "202",
                    "The updates",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginUpdates>(),
                    }],
                ),
                reply(
                    "409",
                    "It changed since the owner saw it, is blocked, or needs the owner to allow more",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused, with the reason in plain words",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugin-updates/{kind}/{id}/later",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postponePluginUpdate",
            summary: None,
            description: Some("Not now: stops asking about this version"),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[
                Parameter {
                    name: "kind",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["plugin", "program"]}"#),
                },
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PluginUpdateLater>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The updates",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginUpdates>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugin-updates/{kind}/{id}/back",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "goBackPluginUpdate",
            summary: None,
            description: Some(
                "Returns to the version before the last update. The version left behind never installs itself again.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[
                Parameter {
                    name: "kind",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["plugin", "program"]}"#),
                },
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The updates",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginUpdates>(),
                    }],
                ),
                reply(
                    "409",
                    "It changed since the owner saw it, is blocked, or needs the owner to allow more",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
];
