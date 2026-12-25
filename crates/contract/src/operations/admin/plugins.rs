mod access;

use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/plugins",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAdminPlugins",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageServer),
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
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "adminInstallPlugin",
                summary: None,
                description: Some(
                    "Installs a signed or unsigned WebAssembly plugin package (one component file, 64 MiB at most), which waits for the owner to approve its permissions. Java plugins no longer run: a JAR, as an older client sends it, is refused with 422 `invalid_plugin`, and any other media type with 415 `expected_plugin_package` (#269).",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[
                        Media {
                            media_type: "application/wasm",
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
                        "Not a valid plugin package, or a Java plugin (`invalid_plugin`)",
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
        path: "/api/v2/admin/plugin-developer",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "setPluginDeveloper",
            summary: None,
            description: Some(
                "Lets plugins WordPerch hasn't reviewed run, or stops them. Turning it off keeps them installed with their data, grants and settings. It never changes what an approved plugin may do.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PluginDeveloperChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugins as they are now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PluginList>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugins/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "deleteAdminPluginsId",
            summary: None,
            description: None,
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
                needs: Needs::Permission(Permission::ManageServer),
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
                    "Adds a registry: the OCI address of its signed plugin catalog and the cosign public keys whose signatures to accept for it.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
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
                    error("400"),
                    error("403"),
                    error("413"),
                    error("415"),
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
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[reply("204", "Removed", &[]), error("403"), error("404")],
            display: Display::No,
        }],
    },
    access::PATH,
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
            needs: Needs::Permission(Permission::ManageServer),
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
            needs: Needs::Permission(Permission::ManageServer),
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
                error("400"),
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
        path: "/api/v2/admin/plugins/{id}/enable",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminPluginEnable",
            summary: None,
            description: Some("Turns the plugin on"),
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
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
