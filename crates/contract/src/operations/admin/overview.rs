use crate::operations::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/overview",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminOverview",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The server at a glance, for its owner",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminOverview>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-runtime",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminAgentRuntime",
            summary: None,
            description: Some(
                "The container engine and each agent program WordPerch supplies a recipe for. It names no socket path, image id or account.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The agent runtime's status, for the server's owner",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentRuntimeStatus>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-runtime/{program}/update",
        parameters: &[Parameter {
            name: "program",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "adminUpdateAgentImage",
            summary: None,
            description: Some(
                "The owner's manual update: check the recipe, build and qualify a new image if it changed, and switch to it only while the program is idle. Answers at once; the result shows in the status.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[reply("202", "Checking", &[]), error("403"), error("404")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/agent-runtime/{program}/rollback",
        parameters: &[Parameter {
            name: "program",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "adminRollBackAgentImage",
            summary: None,
            description: Some(
                "The owner's rollback: switch the program back to the image kept from its last update, after checking that image still matches what it was built from. The image it ran becomes the one kept.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Rolled back",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json(
                            r#"{"type": "object", "additionalProperties": false, "required": ["status", "image"], "properties": {"status": {"const": "rolled_back"}, "image": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"}}}"#,
                        ),
                    }],
                ),
                error("403"),
                error("404"),
                reply(
                    "409",
                    "Nothing usable to roll back to: no earlier image, or it no longer matches its record",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json(
                            r#"{"type": "object", "additionalProperties": false, "required": ["code", "message"], "properties": {"code": {"const": "rollback_unavailable"}, "message": {"type": "string"}}}"#,
                        ),
                    }],
                ),
            ],
            display: Display::No,
        }],
    },
];
