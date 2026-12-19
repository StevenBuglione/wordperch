use crate::operations::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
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
                    error("413"),
                    error("415"),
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
                error("400"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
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
];
