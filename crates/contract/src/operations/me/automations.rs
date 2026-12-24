use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/automations",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "automationsList",
                summary: None,
                description: Some(
                    "The reader's automations (#108) and what this server lets them automate. Reader sessions only.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Automations and targets",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AutomationList>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "automationCreate",
                summary: None,
                description: Some(
                    "Adds an automation. A webhook's signing secret is returned this once; a Readwise token is never returned. Both are sealed at rest.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AutomationInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The automation, and a webhook's secret",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AutomationCreated>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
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
        path: "/api/v2/me/automations/{id}",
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
                id: "automationChange",
                summary: None,
                description: Some(
                    "Pauses or resumes the automation, renames it, or changes its events. Waiting events it no longer takes are skipped.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AutomationChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The automation as it is now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::Automation>(),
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
            },
            Operation {
                method: Method::Delete,
                id: "automationDelete",
                summary: None,
                description: Some("Deletes the automation and what it still had to send."),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "Deleted", &[]),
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
        path: "/api/v2/me/automations/{id}/deliveries",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "automationDeliveries",
            summary: None,
            description: Some(
                "The automation's latest sends, newest first: the reader's receipt of each outbound transfer.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Recent sends",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AutomationDeliveries>(),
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
        path: "/api/v2/me/automations/{id}/test",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "automationTest",
            summary: None,
            description: Some("Checks the automation can reach its target without sending the reader's data."),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The result",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AutomationTestResult>(),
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
        path: "/api/v2/me/automations/{id}/retry",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "automationRetry",
            summary: None,
            description: Some("Puts the automation's failed sends back in its queue, in order."),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The automation as it is now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::Automation>(),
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
];
