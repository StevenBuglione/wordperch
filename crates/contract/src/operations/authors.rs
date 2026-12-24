use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(super) const PORTRAIT_PARAMETERS: &[Parameter] = &[
    Parameter {
        name: "id",
        location: Location::Path,
        required: Some(true),
        description: None,
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 275}"#),
    },
    Parameter {
        name: "size",
        location: Location::Query,
        required: None,
        description: Some(
            "small is at most 240 pixels wide, for lists; large at most 1,200. Never made larger than it is.",
        ),
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string", "enum": ["small", "large"], "default": "large"}"#),
    },
    Parameter {
        name: "v",
        location: Location::Query,
        required: None,
        description: Some("The portrait's version. With the current one, the reply may be kept for a year."),
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
    },
];

pub(super) const PORTRAIT_MEDIA: &[Media] = &[
    Media {
        media_type: "image/jpeg",
        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
    },
    Media {
        media_type: "image/png",
        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
    },
    Media {
        media_type: "image/webp",
        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
    },
];

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/authors",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAuthors",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
            parameters: &[Parameter {
                name: "covers",
                location: Location::Query,
                required: None,
                description: Some("How many books to send with each entry for its covers. Without it none are sent."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "integer", "minimum": 1, "maximum": 3}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The writers in the reader's libraries, by name",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::Authors>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::Twin("displayAuthors"),
        }],
    },
    PathItem {
        path: "/api/v2/authors/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAuthorDetail",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 275}"#),
                },
                Parameter {
                    name: "language",
                    location: Location::Query,
                    required: None,
                    description: Some(
                        "The language the reader uses the app in, such as es. A source's biography is given in it when there is one, otherwise in English. A language the app isn't written in counts as English.",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "A writer's books, series first",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AuthorDetail>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displayAuthorDetail"),
        }],
    },
    PathItem {
        path: "/api/v2/authors/{id}/portrait",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAuthorPortrait",
            summary: None,
            description: Some("Served by WordPerch from its own copy. A reading device never contacts the source."),
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
            parameters: PORTRAIT_PARAMETERS,
            body: None,
            responses: &[
                reply("200", "The author's portrait", PORTRAIT_MEDIA),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displayAuthorPortrait"),
        }],
    },
];
