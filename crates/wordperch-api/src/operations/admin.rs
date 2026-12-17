//! The `admin` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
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
                    "Skip a step, mark Preview done, take a skipped step back up, or say setup is finished.",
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
    PathItem {
        path: "/api/v2/admin/overview",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminOverview",
            summary: None,
            description: None,
            public: false,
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
            public: false,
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
            public: false,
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
            public: false,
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
    PathItem {
        path: "/api/v2/admin/readers",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminReaders",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Readers on this server and the TVs paired to each",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminReaders>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/intelligence/usage",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminIntelligenceUsage",
            summary: None,
            description: Some(
                "Each reader's totals for the owner: counts and reported costs, never tasks, books, models or times.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Totals per reader",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<Vec<t::ReaderUsage>>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/readers/{id}/permissions",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminReaderPermissions",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What the owner lets this reader do, with the libraries their Kavita account lists",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderPermissionsPage>(),
                        }],
                    ),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "changeAdminReaderPermissions",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPermissions>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The saved permissions, applied from the reader's next request",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderPermissionsPage>(),
                        }],
                    ),
                    error("400"),
                    error("403"),
                    error("404"),
                    error("422"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "useGroupPermissions",
                summary: Some("Hands the reader back to their provider groups, keeping the owner's request limits"),
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The reader's permissions, now from their groups",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderPermissionsPage>(),
                        }],
                    ),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/readers/{id}/sign-in",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "setReaderSignInEmail",
            summary: Some("Sets or clears the email the owner expects this reader to sign in with at the provider"),
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ReaderSignInEmail>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The reader's permissions page",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPermissionsPage>(),
                    }],
                ),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/readers/{id}/sign-in/oidc",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "unlinkReaderProviderAccount",
            summary: Some("Unlinks the reader's identity-provider account"),
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's permissions page",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPermissionsPage>(),
                    }],
                ),
                error("403"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/sign-in",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminSignIn",
                summary: Some("The owner's identity provider, password sign-in and group permissions"),
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Sign-in as the owner set it up; never the client secret",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::IdentitySetup>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "setAdminSignIn",
                summary: Some("Sets up the identity provider after checking its discovery document"),
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::IdentitySetupChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Sign-in as now set up",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::IdentitySetup>(),
                        }],
                    ),
                    error("403"),
                    error("409"),
                    error("422"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeAdminSignIn",
                summary: Some("Removes the identity provider; refused while password sign-in is off"),
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Sign-in as now set up",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::IdentitySetup>(),
                        }],
                    ),
                    error("403"),
                    error("409"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/sign-in/password",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "setPasswordSignIn",
            summary: Some("Turns Kavita password and key sign-in on or off; off needs a provider"),
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PasswordSignInChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Sign-in as now set up",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::IdentitySetup>(),
                    }],
                ),
                error("403"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/sign-in/groups",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "setGroupPermissions",
            summary: Some("Replaces the permissions for each provider group"),
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::Json(
                        r##"{"type": "array", "maxItems": 50, "items": {"$ref": "#/components/schemas/GroupPermission"}}"##,
                    ),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Sign-in as now set up",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::IdentitySetup>(),
                    }],
                ),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/home",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminHome",
                summary: Some("The owner's Home controls with today's and tomorrow's editions"),
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The owner's Home controls and editions",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminHome>(),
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
                id: "updateAdminHome",
                summary: Some("Turns the household model, a theme or freezing on or off, or pins a theme"),
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminHomeChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The owner's Home controls and editions",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminHome>(),
                        }],
                    ),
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
        path: "/api/v2/admin/home/dates",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "addAdminHomeDate",
            summary: Some("Adds a date of the owner's, such as a book club meeting"),
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AdminHomeDateInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The owner's Home controls and editions",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminHome>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/home/dates/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeAdminHomeDate",
            summary: Some("Removes a date of the owner's"),
            description: None,
            public: false,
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
                    "The owner's Home controls and editions",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminHome>(),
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
        path: "/api/v2/admin/libraries",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminLibraries",
                summary: None,
                description: Some(
                    "Every library in the owner's order (#186): the library readers sign in to, always first, then the others. Also the kinds of library this server can add. Owner session only.",
                ),
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The libraries and the kinds that can be added",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminLibraries>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("409"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "adminLibraryAdd",
                summary: None,
                description: Some(
                    "Adds a library beside the first, last in the order, once it answers with the owner's link. Adding a place that was removed brings back its ID, so readers' permissions and links to its books still work.",
                ),
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NewLibrary>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The libraries, the new one last",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminLibraries>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/libraries/order",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "adminLibraryOrder",
            summary: None,
            description: Some(
                "Puts the libraries beside the first in this order. The first library stays first and isn't named.",
            ),
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::LibraryOrder>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The libraries in their new order",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminLibraries>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/libraries/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 128}"#),
        }],
        operations: &[
            Operation {
                method: Method::Put,
                id: "adminLibraryEnable",
                summary: None,
                description: Some(
                    "Turns a library beside the first on or off. A disabled library stays listed and isn't served to readers.",
                ),
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::LibraryChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The libraries",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminLibraries>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("415"),
                    error("422"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "adminLibraryRemove",
                summary: None,
                description: Some(
                    "Takes a library beside the first off the list. What readers made with its books stays, and adding the same place again brings it back.",
                ),
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The libraries that remain",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminLibraries>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/settings",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminSettings",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The owner's server settings",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerSettings>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "updateAdminSettings",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerSettings>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The saved settings",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerSettings>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("422"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/ai/tasks",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listAdminAiTasks",
            summary: Some(
                "Background AI work (Prepare books, Home edition) running and recent, and how many reader tasks are running. Never a reader's question or book.",
            ),
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Background tasks",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAiTasks>(),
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
        path: "/api/v2/admin/ai/tasks/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "cancelAdminAiTask",
            summary: Some("Stops a background AI task."),
            description: None,
            public: false,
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
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/feedback",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminFeedback",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What readers sent, unread first",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::FeedbackList>(),
                    }],
                ),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/feedback/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Patch,
            id: "adminMarkFeedback",
            summary: None,
            description: None,
            public: false,
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 36, "maxLength": 36}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::FeedbackChange>(),
                }],
            }),
            responses: &[
                reply("204", "Marked", &[]),
                error("400"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/works/matches",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "workMatches",
            summary: None,
            description: Some(
                "Books that may be one work in several libraries (#187): copies that joined another library's work by themselves, likely pairs strongest first, and every decision. The owner only.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Matches",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::WorkMatches>(),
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
        path: "/api/v2/admin/works/{work}/copies/{copy}/split",
        parameters: &[
            Parameter {
                name: "work",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 128}"#),
            },
            Parameter {
                name: "copy",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 128}"#),
            },
        ],
        operations: &[Operation {
            method: Method::Post,
            id: "splitWorkCopy",
            summary: None,
            description: Some(
                "Splits a copy that joined this work by itself into a work of its own, and records the two as different books. Reading stays with the work it was done on.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Split",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::WorkSplit>(),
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
        path: "/api/v2/admin/works/decisions",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "decideDifferentWorks",
            summary: None,
            description: Some(
                "Records that two works are different books, so they are never suggested or matched as one again.",
            ),
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::WorkPair>(),
                }],
            }),
            responses: &[
                reply("204", "Recorded", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/works/decisions/{a}/{b}",
        parameters: &[
            Parameter {
                name: "a",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 128}"#),
            },
            Parameter {
                name: "b",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 128}"#),
            },
        ],
        operations: &[Operation {
            method: Method::Delete,
            id: "reverseWorkDecision",
            summary: None,
            description: Some(
                "Takes back the decision about two works, so the pair may be suggested again. Copies stay where they are.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply("204", "Reversed", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/feedback/{id}/reply",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postAdminFeedbackIdReply",
            summary: None,
            description: None,
            public: false,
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
                    schema: Schema::of::<t::FeedbackReply>(),
                }],
            }),
            responses: &[
                reply("204", "Done", &[]),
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
        }],
    },
    PathItem {
        path: "/api/v2/admin/curator-grants",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getAdminCuratorGrants",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<Vec<t::CuratorGrant>>(),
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
        path: "/api/v2/admin/curator-grants/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "putAdminCuratorGrantsId",
            summary: None,
            description: None,
            public: false,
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
                    schema: Schema::of::<t::CuratorGrantUpdate>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<Vec<t::CuratorGrant>>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/metadata/jobs",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getAdminMetadataJobs",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminMetadataJobs>(),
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
        path: "/api/v2/admin/metadata/jobs/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postAdminMetadataJobsIdCancel",
            summary: None,
            description: None,
            public: false,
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
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataJobSummary>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/metadata/jobs/{id}/retry",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "postAdminMetadataJobsIdRetry",
            summary: None,
            description: None,
            public: false,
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
                    "OK",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataJobSummary>(),
                    }],
                ),
                error("400"),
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
        path: "/api/v2/admin/plugins",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAdminPlugins",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "OK",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginList>(),
                        }],
                    ),
                    error("401"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "adminInstallPlugin",
                summary: None,
                description: Some("Installs a plugin JAR, which waits for the owner to approve its permissions."),
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[
                        Media {
                            media_type: "application/java-archive",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "application/octet-stream",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                    ],
                }),
                responses: &[
                    reply(
                        "201",
                        "Installed",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginInfo>(),
                        }],
                    ),
                    reply(
                        "422",
                        "Not a valid plugin",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginProblem>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/plugins/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "deleteAdminPluginsId",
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
                    name: "deleteData",
                    location: Location::Query,
                    required: Some(false),
                    description: Some(
                        "Also delete what the plugin kept and readers' choices to use it. Without it they stay for a reinstall (#95).",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "boolean", "default": false}"#),
                },
            ],
            body: None,
            responses: &[
                reply("204", "Done", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugin-registries",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "pluginRegistriesList",
                summary: None,
                description: Some("The plugin registries the owner trusts, with their keys' ids (#95)."),
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Registries",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginRegistryList>(),
                        }],
                    ),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "pluginRegistryAdd",
                summary: None,
                description: Some(
                    "Adds a registry: the HTTPS address of its static index and the ed25519 public keys whose signatures to accept for it.",
                ),
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginRegistryInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "Added",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginRegistry>(),
                        }],
                    ),
                    error("403"),
                    reply(
                        "409",
                        "Refused, with a reason the owner can act on",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginProblem>(),
                        }],
                    ),
                    reply(
                        "422",
                        "Refused, with a reason the owner can act on",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::PluginProblem>(),
                        }],
                    ),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/plugin-registries/{registry}",
        parameters: &[Parameter {
            name: "registry",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "pluginRegistryRemove",
            summary: None,
            description: Some("Forgets a registry and its keys. Plugins installed from it keep running."),
            public: false,
            parameters: &[],
            body: None,
            responses: &[reply("204", "Removed", &[]), error("403"), error("404")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugin-registries/{registry}/listing",
        parameters: &[Parameter {
            name: "registry",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "pluginRegistryListing",
            summary: None,
            description: Some(
                "What the registry lists now, each package checked against the owner's keys, this server's plugin API and what is installed.",
            ),
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Listing",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginRegistryListing>(),
                    }],
                ),
                error("403"),
                reply(
                    "404",
                    "Refused, with a reason the owner can act on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "502",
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
    PathItem {
        path: "/api/v2/admin/plugin-registries/{registry}/install",
        parameters: &[Parameter {
            name: "registry",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "pluginRegistryInstall",
            summary: None,
            description: Some(
                "Downloads, checks and installs one listed package, approving exactly the permissions the owner saw. Unsigned, tampered or mislabelled packages, downgrades and ids taken by other plugins are refused.",
            ),
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PluginRegistryInstall>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "Installed and approved",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginInfo>(),
                    }],
                ),
                error("403"),
                reply(
                    "404",
                    "Refused, with a reason the owner can act on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "409",
                    "Refused, with a reason the owner can act on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused, with a reason the owner can act on",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                reply(
                    "502",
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
    PathItem {
        path: "/api/v2/admin/plugins/{id}/approve",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminPluginApprove",
            summary: None,
            description: Some("Grants the permissions the plugin asked for"),
            public: false,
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
                    schema: Schema::of::<t::Approval>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginInfo>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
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
        path: "/api/v2/admin/plugins/{id}/enable",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminPluginEnable",
            summary: None,
            description: Some("Turns the plugin on"),
            public: false,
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
                    "The plugin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginInfo>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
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
        path: "/api/v2/admin/plugins/{id}/disable",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminPluginDisable",
            summary: None,
            description: Some("Turns the plugin off"),
            public: false,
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
                    "The plugin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginInfo>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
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
        path: "/api/v2/admin/plugins/{id}/settings",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "adminPluginSettings",
            summary: None,
            description: None,
            public: false,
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
                    schema: Schema::of::<t::SettingsChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginInfo>(),
                    }],
                ),
                reply(
                    "422",
                    "Refused",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginProblem>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
