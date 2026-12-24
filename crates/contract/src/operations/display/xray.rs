use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/books/{id}/xray",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayXray",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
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
                    name: "scope",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "href",
                    location: Location::Query,
                    required: Some(false),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "from",
                    location: Location::Query,
                    required: Some(false),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "to",
                    location: Location::Query,
                    required: Some(false),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "People and places in the scope, up to the reader's place",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::XrayIndex>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/books/{id}/xray/person",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "displayXrayPerson",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::UseAi),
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
                        name: "name",
                        location: Location::Query,
                        required: Some(true),
                        description: None,
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                    Parameter {
                        name: "describe",
                        location: Location::Query,
                        required: Some(false),
                        description: Some(
                            "Ignored. Browsing returns mentions and any available model offer without generating a description.",
                        ),
                        deprecated: true,
                        schema: Schema::Json(r#"{"type": "boolean"}"#),
                    },
                ],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "One person or place, up to the reader's place",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::XrayPerson>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "displayRequestXrayDescription",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::UseAi),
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
                        schema: Schema::of::<t::XrayDescription>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The person or place with verified details when available",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::XrayPerson>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
