use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/search",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "readerSearch",
        summary: None,
        description: None,
        needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
        parameters: &[Parameter {
            name: "query",
            location: Location::Query,
            required: None,
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 100}"#),
        }],
        body: None,
        responses: &[
            reply(
                "200",
                "Books, series, writers, and people met so far, that match",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SearchResults>(),
                }],
            ),
            error("401"),
            error("403"),
            error("404"),
            error("409"),
            error("422"),
            error("503"),
        ],
        display: Display::Twin("displaySearch"),
    }],
}];
