use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/agent-requests",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "askForAgentAccess",
            summary: None,
            description: Some(
                "An AI agent on another computer asks to look after this server (#344). It gets nothing until an admin approves the code in the app, within ten minutes.",
            ),
            needs: Needs::Nobody("an agent asks before an admin has approved it"),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentAsk>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "The code an admin approves, and the proof only the agent holds",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentOffer>(),
                    }],
                ),
                error("400"),
                error("403"),
                error("413"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/agent-requests/{id}/exchange",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "exchangeAgentAccess",
            summary: None,
            description: Some(
                "Gives the agent its key once an admin approved it. Answers 409 while nobody has decided and 403 when an admin refused. The key is given once.",
            ),
            needs: Needs::Nobody("the proof only the agent holds is what lets it in"),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentExchange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The key and its secret, shown once",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ApiKeyCreated>(),
                    }],
                ),
                error("400"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-requests/review",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "reviewAgentAccess",
            summary: None,
            description: Some("Which agent is asking with this code."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentCode>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The agent that asks",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentRequest>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("429"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-requests/{id}/approve",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "approveAgentAccess",
            summary: None,
            description: Some(
                "Lets the agent manage the server for the days given. It gets one of the server's own API keys, which any admin can revoke at once. That key never reads anyone's notes, chats or books.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentApproval>(),
                }],
            }),
            responses: &[
                reply("204", "Approved", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("422"),
                error("429"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-requests/{id}/refuse",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "refuseAgentAccess",
            summary: None,
            description: Some("Turns the agent away. It learns that it was refused and gets nothing."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentCode>(),
                }],
            }),
            responses: &[
                reply("204", "Refused", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("429"),
            ],
            display: Display::No,
        }],
    },
];
