use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/series",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerSeries",
            summary: None,
            description: None,
            needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
            parameters: &[Parameter {
                name: "covers",
                location: Location::Query,
                required: None,
                description: Some(
                    "How many books to send with each series for its covers, and which volumes are missing. Without it neither is sent.",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "integer", "minimum": 1, "maximum": 3}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Kavita series with more than one book that the reader can see",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SeriesGroups>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::Twin("displaySeries"),
        }],
    },
    PathItem {
        path: "/api/v2/series/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerSeriesDetail",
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
                    "A series and its books in order",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SeriesDetail>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displaySeriesDetail"),
        }],
    },
];
