use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/home",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "adminHome",
                summary: Some("The owner's Home controls with today's and tomorrow's editions"),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                summary: Some("Turns holidays, a theme or freezing on or off, or pins a theme"),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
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
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                error("400"),
                error("401"),
                error("403"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/home/dates/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "changeAdminHomeDate",
                summary: Some("Changes a date of the owner's"),
                description: Some("Without words, it keeps the words it had."),
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                id: "removeAdminHomeDate",
                summary: Some("Removes a date of the owner's"),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
            },
        ],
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
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                needs: Needs::Permission(Permission::ManageLibraries),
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
                    error("400"),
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
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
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
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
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
                needs: Needs::Permission(Permission::ManageLibraries),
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
                    error("503"),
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
                needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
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
                needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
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
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("422"),
                ],
                display: Display::No,
            },
        ],
    },
];
