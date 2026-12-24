use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/keys",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "apiKeysList",
                summary: None,
                description: Some(
                    "The reader's API keys for scripts (#149): live ones first, each with its scopes, libraries, expiry and latest requests, and the libraries a new key can be limited to. Reader sessions only; a key can't list keys.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Keys and library choices",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ApiKeyList>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "apiKeyCreate",
                summary: None,
                description: Some(
                    "Makes a key that acts as the reader through `Authorization: Bearer wpk_…`, within the scopes and libraries chosen. The secret is returned this once and stored only as a digest.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ApiKeyInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The new key and its secret",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ApiKeyCreated>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/keys/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "apiKeyRevoke",
            summary: None,
            description: Some(
                "Revokes the key: its next request gets 401 api_key_invalid. It stays listed with its log.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply("204", "Revoked", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/agents",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "agentTokensList",
                summary: None,
                description: Some(
                    "The reader's tokens for their own AI agents over MCP (#109), with what each one did lately. Reader sessions only.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Tokens, active first",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AgentTokenList>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "agentTokenCreate",
                summary: None,
                description: Some(
                    "Makes a token for one agent. The secret is returned this once and stored only as a digest. It opens only /mcp.",
                ),
                needs: Needs::Permission(Permission::UseAi),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentTokenInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The new token and its secret",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AgentTokenCreated>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/agents/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[
            Operation {
                method: Method::Patch,
                id: "agentTokenChange",
                summary: None,
                description: Some("Turns Allow changes on or off for the token, from the agent's next call."),
                needs: Needs::Permission(Permission::UseAi),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentTokenChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The token as it is now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AgentToken>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "agentTokenRevoke",
                summary: None,
                description: Some(
                    "Revokes the token: the next call with it is refused. It stays listed with what it did.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "Revoked", &[]),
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
        path: "/api/v2/me/push/{device}",
        parameters: &[Parameter {
            name: "device",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[A-Za-z0-9_-]{8,64}$"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Put,
                id: "pushRegister",
                summary: None,
                description: Some(
                    "Registers this device for alerts while WordPerch is closed. Tied to the current sign-in: signing out, or a month unused, ends it.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PushDeviceInput>(),
                    }],
                }),
                responses: &[
                    reply("204", "Registered", &[]),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "pushRemove",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "No longer pushed to", &[]),
                    error("401"),
                    error("403"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/push/{device}/test",
        parameters: &[Parameter {
            name: "device",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[A-Za-z0-9_-]{8,64}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "pushTest",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Whether the push service took the test alert",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PushTestResult>(),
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
        path: "/api/v2/me/import",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postMeImport",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::Upload),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/octet-stream",
                    schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ImportReport>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/plugins",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerPluginsList",
            summary: None,
            description: Some(
                "Plugins from a registry the owner approved, with whether this reader turned each on (#95).",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Plugins",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPlugins>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/plugins/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 200}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "readerPluginChoose",
            summary: None,
            description: Some("Turns an approved registry plugin on or off for this reader, from their next request."),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ReaderPluginChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugin as it is now for this reader",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPlugin>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("413"),
                error("415"),
                reply(
                    "404",
                    "Refused, with a reason the owner can act on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
            ],
            display: Display::No,
        }],
    },
];
