//! The `pairings` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/pairings",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "requestDisplayPairing",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DisplayRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "Private display pairing",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DisplayCode>(),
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
                error("426"),
                error("429"),
                error("503"),
            ],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/pairings/review",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "reviewDisplayPairing",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DisplayApproval>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Private display pairing",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DisplayCandidate>(),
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
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/pairings/{id}/approve",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "approveDisplayPairing",
            summary: None,
            description: None,
            public: false,
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DisplayApproval>(),
                }],
            }),
            responses: &[
                reply("204", "Private display pairing", &[]),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/pairings/{id}/cancel",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "cancelDisplayPairing",
            summary: None,
            description: Some(
                "The TV drops its pending code, with the proof only it holds. A code already approved is left alone.",
            ),
            public: false,
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DisplayExchange>(),
                }],
            }),
            responses: &[
                reply("204", "The code no longer pairs a TV", &[]),
                error("400"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
            ],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/pairings/{id}/exchange",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "exchangeDisplayPairing",
            summary: None,
            description: None,
            public: false,
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::DisplayExchange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Private display pairing",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::DisplayDevice>(),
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
                error("429"),
                error("503"),
            ],
            display: Display::Same,
        }],
    },
];
