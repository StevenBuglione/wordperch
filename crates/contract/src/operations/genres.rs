use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/genres",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "readerGenres",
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
                "The genres of the books this reader may open, most books first",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::Genres>(),
                }],
            ),
            error("401"),
            error("403"),
            error("409"),
            error("422"),
            error("503"),
        ],
        display: Display::Twin("displayGenres"),
    }],
}];
