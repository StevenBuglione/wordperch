//! The `reader` routes.

use super::{Display, Media, Method, Operation, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/reader/capabilities",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerCapabilities",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Current reader permissions",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderCapabilities>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/reader/local-provider",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "localProviderStatus",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Pinned local inference provider status",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::LocalProviderStatus>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
