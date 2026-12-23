use super::{Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/showcase",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "showcase",
            summary: None,
            description: None,
            needs: Needs::Nobody("the sign-in page shows covers"),
            parameters: &[],
            body: None,
            responses: &[reply(
                "200",
                "Covers for the sign-in wall, empty when the owner turned the wall off",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::Showcase>(),
                }],
            )],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/showcase/{slot}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "showcaseCover",
            summary: None,
            description: None,
            needs: Needs::Nobody("the sign-in page shows covers"),
            parameters: &[Parameter {
                name: "slot",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "integer", "minimum": 0, "maximum": 23}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "One cover from the wall; it never names its book",
                    &[Media {
                        media_type: "image/*",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                ),
                error("404"),
            ],
            display: Display::Same,
        }],
    },
];
