use super::{Body, Display, Media, Method, Needs, Operation, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/setup/status",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "setupStatus",
            summary: None,
            description: None,
            needs: Needs::Nobody("the first page asks before anyone has an account"),
            parameters: &[],
            body: None,
            responses: &[reply(
                "200",
                "Setup state",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SetupStatus>(),
                }],
            )],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/setup/claim",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "claimInstallation",
            summary: None,
            description: None,
            needs: Needs::Nobody("the one-time code from the server computer is the proof"),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ClaimRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "Owner session issued in an HttpOnly cookie",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SetupStatus>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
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
];
