use crate::operations::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/intelligence",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminIntelligence",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Configured household models. No reader activity or personal account information.",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<Vec<t::ModelOption>>(),
                    }],
                ),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/local-provider/grants",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listProviderGrants",
            summary: None,
            description: None,
            public: false,
            parameters: &[Parameter {
                name: "model",
                location: Location::Query,
                required: None,
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Reader grants for the active local model",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<Vec<t::LocalProviderGrant>>(),
                    }],
                ),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/local-provider/grants/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "changeProviderGrant",
            summary: None,
            description: None,
            public: false,
            parameters: &[
                Parameter {
                    name: "model",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
                },
            ],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::LocalProviderGrantUpdate>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Updated reader grant",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::LocalProviderGrant>(),
                    }],
                ),
                error("400"),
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
        path: "/api/v2/admin/library/replacement/preview",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "previewSourceReplacement",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::LibraryConfiguration>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Owner-authorized source replacement",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SourceReplacementPreview>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/library/replacement/activate",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "activateSourceReplacement",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SourceReplacementInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Owner-authorized source replacement",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SourceReplacementResult>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/setup",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "setupProgress",
                summary: None,
                description: Some("Where the household's first-run setup stands (#76), for the owner."),
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Each step's state and what the library showed when it was connected",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SetupProgress>(),
                        }],
                    ),
                    error("403"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "changeSetup",
                summary: None,
                description: Some(
                    "Skip a step, mark Preview done, take a skipped step back up, or say setup is finished. Connecting an AI can be skipped too.",
                ),
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SetupChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Setup after the change",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SetupProgress>(),
                        }],
                    ),
                    error("403"),
                    error("415"),
                    error("422"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/reader-invitations",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "inviteReader",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::InviteReaderRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "Owner-issued single-use reader invitation",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderInvitation>(),
                    }],
                ),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/library",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "connectKavita",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::LibraryConfiguration>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Verified, bound Kavita origin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::LibraryConfigured>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/keys",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminApiKeysList",
                summary: None,
                description: Some(
                    "The owner's API keys (#149), which carry the admin scope and reach the everyday parts of Admin. Owner sessions only; a key can't list keys.",
                ),
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Keys",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ApiKeyList>(),
                        }],
                    ),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "adminApiKeyCreate",
                summary: None,
                description: Some(
                    "Makes an owner's key with the admin scope. The secret is returned this once and stored only as a digest.",
                ),
                public: false,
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
        path: "/api/v2/admin/keys/{id}",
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
            id: "adminApiKeyRevoke",
            summary: None,
            description: Some("Revokes one of the owner's keys."),
            public: false,
            parameters: &[],
            body: None,
            responses: &[reply("204", "Revoked", &[]), error("403"), error("404"), error("503")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/jobs",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminJobs",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Every waiting, running, paused and failed job, then those finished in the last week",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerJobs>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/jobs/backup",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "startBackupJob",
            summary: None,
            description: Some(
                "Queues a backup of the database and originals to a new folder in the server's backup directory, unless one is already waiting or running.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The jobs, with the backup queued",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerJobs>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/jobs/{id}/{action}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "controlJob",
            summary: None,
            description: None,
            public: false,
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
                    name: "action",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "enum": ["pause", "resume", "cancel", "up", "down"]}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The jobs after the change; 409 when the job can't do that in its state",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerJobs>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
];
