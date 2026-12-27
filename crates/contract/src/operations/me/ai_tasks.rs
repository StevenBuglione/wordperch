use super::NOT_ACCEPTABLE;
use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/intelligence",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerIntelligence",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[
                    Parameter {
                        name: "X-WordPerch-Reader",
                        location: Location::Header,
                        required: None,
                        description: Some("Reject the lookup if the active reader changed."),
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                    Parameter {
                        name: "book",
                        location: Location::Query,
                        required: None,
                        description: None,
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                ],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Granted local models, settings and recent usage",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::IntelligenceState>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::Twin("displayIntelligence"),
            },
            Operation {
                method: Method::Patch,
                id: "changeReaderIntelligence",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::UseAi),
                parameters: &[Parameter {
                    name: "X-WordPerch-Reader",
                    location: Location::Header,
                    required: None,
                    description: Some("Reject the update if the active reader changed."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::IntelligenceChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Updated reader settings",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::IntelligenceState>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/books/{id}/intelligence",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "changeBookPrivacy",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[
                Parameter {
                    name: "X-WordPerch-Reader",
                    location: Location::Header,
                    required: None,
                    description: Some("Reject the privacy change if the active reader changed."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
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
                    schema: Schema::of::<t::BookPrivacy>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Updated privacy for this book",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BookPrivacy>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/tasks",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listReaderAiTasks",
            summary: Some("The reader's AI tasks: running now, and the last seven days, newest first (#212)."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Running and recent tasks",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiTasks>(),
                    }],
                ),
                error("401"),
                error("403"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::Twin("listDisplayAiTasks"),
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/tasks/events",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "followReaderAiTasks",
            summary: Some(
                "One NDJSON stream of the reader's tasks: a snapshot of what is running, then each change, step and piece of streamed answer, and a ping every 25 seconds.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "One AiTaskEvent per line",
                    &[Media {
                        media_type: "application/x-ndjson",
                        schema: Schema::of::<t::AiTaskEvent>(),
                    }],
                ),
                error("401"),
                error("403"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::Twin("followDisplayAiTasks"),
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/tasks/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readReaderAiTask",
            summary: Some("One of the reader's tasks."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: Some("The task's id: the run's operation id where it has one."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The task",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiTask>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/tasks/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "cancelReaderAiTask",
            summary: Some(
                "Stops one of the reader's tasks on the server, whatever its kind. The request that waits for it ends with ai_task_stopped. A task that already ended is returned as it is.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: Some("The task's id: the run's operation id where it has one."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The task, stopped or as it ended",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiTask>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::Twin("cancelDisplayAiTask"),
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/tasks/{id}/retry",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "retryReaderAiTask",
            summary: Some(
                "Tries a failed tidying of the reader's notes again, as a task of its own. Asking twice gives the same task. Any other task is refused with ai_task_not_retryable.",
            ),
            description: None,
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: Some("The task's id: the run's operation id where it has one."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The new task",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiTask>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/models",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAiModels",
            summary: Some(
                "The chat composer's model sheet (#211) for the reader: the accounts and models offered, what each costs and where text goes, and the default per mode. Discovery sends no book text.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Models",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiModels>(),
                    }],
                ),
                error("401"),
                error("403"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::Twin("displayAiModels"),
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/ready",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readyMeAi",
            summary: None,
            description: Some(
                "Says that a chat with this account is open, so the server can start the part of the sandbox that depends on no question and look at the sign-in. Nothing is asked of the account's company and nothing is charged. A reader has at most one of these waiting, and it goes when no question uses it. The reply is the same when there is nothing to prepare: the account is unknown, signed out or not agreed to.",
            ),
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiModelChoice>(),
                }],
            }),
            responses: &[reply("204", "Heard", &[]), error("400"), error("401"), error("403")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/models/favorites",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "readerAiModelFavorites",
            summary: Some(
                "Stars models in the chat's model menu (#241): at most 24 of the reader's own accounts' models, listed first on every device.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiModelFavorites>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Starred",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiModelFavorites>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
