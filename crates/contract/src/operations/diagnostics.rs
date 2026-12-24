use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/diagnostics",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerDiagnostics",
                summary: None,
                description: Some(
                    "What this server has recorded for the account and its devices, and whether development mode is on. Everything stays on this server.",
                ),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What is recorded",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderDiagnostics>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteReaderDiagnostics",
                summary: None,
                description: Some(
                    "Deletes everything recorded for the account and its devices. Development mode stays as it is.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: None,
                responses: &[reply("204", "Deleted", &[]), error("401"), error("403"), error("503")],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/diagnostics/reports",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "reportDiagnostics",
            summary: None,
            description: Some(
                "Takes a device's queued errors, crashes and timings. The server knows the device by its sign-in, never by what the batch says. At most 256 KB and 200 entries in a batch, six batches a minute and 5,000 entries a day for each device. A batch that is refused is dropped, not sent again; one that got no answer is kept and sent again with the same id.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DeviceReports>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Taken",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DeviceReportsTaken>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("413"),
                error("415"),
                error("429"),
                error("503"),
            ],
            display: Display::Twin("displayReportDiagnostics"),
        }],
    },
    PathItem {
        path: "/api/v2/display/me/diagnostics/reports",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "displayReportDiagnostics",
            summary: None,
            description: Some(
                "Takes a paired TV's queued errors, crashes and timings, with reportDiagnostics's limits.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DeviceReports>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Taken",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DeviceReportsTaken>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("413"),
                error("415"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/diagnostics/development",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "startDevelopmentMode",
                summary: None,
                description: Some(
                    "Turns development mode on for the account, on every device it uses, for 24 hours from now. While it is on, the server also records what the account searches, asks, reads through the AI and is told, without secrets. No other account is touched.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What is recorded",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderDiagnostics>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "endDevelopmentMode",
                summary: None,
                description: Some(
                    "Turns development mode off. With delete=true, everything it recorded for the account goes too.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[Parameter {
                    name: "delete",
                    location: Location::Query,
                    required: Some(false),
                    description: Some("Whether to delete what development mode recorded"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "boolean", "default": false}"#),
                }],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What is recorded",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderDiagnostics>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/diagnostics/file",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerDiagnosticsFile",
            summary: None,
            description: Some(
                "The account's own records as one file, with what development mode recorded. It holds reading content when development mode was used.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The records, one JSON object on each line, compressed with gzip",
                    &[Media {
                        media_type: "application/gzip",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/diagnostics",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "serverDiagnostics",
                summary: None,
                description: Some(
                    "The recent problems of the server and of every device, where the time goes, and whether records are sent to the owner's collector. It holds no reading content.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The server's health",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerDiagnostics>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteServerDiagnostics",
                summary: None,
                description: Some(
                    "Deletes every record this server holds, from every device and in development mode too.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[reply("204", "Deleted", &[]), error("401"), error("403"), error("503")],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/diagnostics/problems/{problem}",
        parameters: &[Parameter {
            name: "problem",
            location: Location::Path,
            required: Some(true),
            description: Some("A problem's id from the list"),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "integer", "format": "int64"}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "serverProblem",
            summary: None,
            description: Some(
                "What someone fixing a problem needs: its codes, the versions, the places in the code and what everyday records hold from just before. It holds no reading content.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The problem",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerProblemDetail>(),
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
        path: "/api/v2/admin/diagnostics/file",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "serverDiagnosticsFile",
            summary: None,
            description: Some(
                "The server's records as one file to share, with readers and devices numbered instead of named. It holds no reading content.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The records, one JSON object on each line, compressed with gzip",
                    &[Media {
                        media_type: "application/gzip",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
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
        path: "/api/v2/admin/diagnostics/collector",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "setTelemetryCollector",
                summary: None,
                description: Some(
                    "Sends the everyday records on to the owner's own OpenTelemetry collector from now on. Development mode's records are never sent.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::TelemetryCollectorInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The server's health",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerDiagnostics>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeTelemetryCollector",
                summary: None,
                description: Some("Stops sending records to the collector."),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The server's health",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerDiagnostics>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
