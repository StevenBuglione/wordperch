use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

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
            parameters: &[Parameter {
                name: "id",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 275}"#),
            }],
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
];
