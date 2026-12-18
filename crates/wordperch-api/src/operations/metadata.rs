//! The `metadata` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/metadata/batches",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Post,
                id: "createMetadataBatch",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CreateMetadataBatchRequest>(),
                    }],
                }),
                responses: &[
                    reply(
                        "202",
                        "Accepted metadata batch",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::MetadataBatchStatus>(),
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
                method: Method::Get,
                id: "getMetadataBatches",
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
                            schema: Schema::of::<t::MetadataBatchList>(),
                        }],
                    ),
                    error("401"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/metadata/batches/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "getMetadataBatch",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Metadata batch status",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataBatchStatus>(),
                    }],
                ),
                error("401"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/metadata/jobs/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "getMetadataJob",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Metadata job status",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataJobSummary>(),
                    }],
                ),
                error("401"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/metadata/jobs/{id}/cancel",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "cancelMetadataJob",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Cancelled metadata job",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataJobSummary>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/metadata/jobs/{id}/retry",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "retryMetadataJob",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Retried metadata job",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataJobSummary>(),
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
        path: "/api/v2/metadata/schedules",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "listMetadataSchedules",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Reader metadata schedules",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<Vec<t::MetadataScheduleView>>(),
                        }],
                    ),
                    error("401"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "createMetadataSchedule",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CreateMetadataScheduleRequest>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "Created metadata schedule",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::MetadataScheduleView>(),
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
        ],
    },
    PathItem {
        path: "/api/v2/metadata/schedules/{id}",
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
                id: "getMetadataSchedule",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Metadata schedule",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::MetadataScheduleView>(),
                        }],
                    ),
                    error("401"),
                    error("404"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Patch,
                id: "updateMetadataSchedule",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::UpdateMetadataScheduleRequest>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Updated metadata schedule",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::MetadataScheduleView>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("422"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteMetadataSchedule",
                summary: None,
                description: None,
                public: false,
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Deleted schedule and remaining active jobs",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::DeletedScheduleView>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/metadata/exports",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "exportMetadataBundle",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::MetadataExportRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Portable .wordperch.zip metadata bundle",
                    &[Media {
                        media_type: "application/zip",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/metadata/imports",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "importMetadataBundle",
            summary: None,
            description: None,
            public: false,
            parameters: &[
                Parameter {
                    name: "audience",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"enum": ["private", "shared"]}"#),
                },
                Parameter {
                    name: "dryRun",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "boolean"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Dry-run or committed import counts",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::MetadataImportSummary>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
];
