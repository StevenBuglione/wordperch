use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/home",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "readerHome",
        summary: None,
        description: None,
        needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
        parameters: &[
            Parameter {
                name: "query",
                location: Location::Query,
                required: Some(false),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 100}"#),
            },
            Parameter {
                name: "wpm",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The reader's Reading speed on this device, for Home's short reads; out-of-range values use 250",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "integer"}"#),
            },
            Parameter {
                name: "utcOffset",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The device clock's minutes ahead of UTC, so Home's rows hold for the reader's own day; out-of-range values use the server's time zone",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "integer", "minimum": -840, "maximum": 840}"#),
            },
            Parameter {
                name: "language",
                location: Location::Query,
                required: Some(false),
                description: Some("The language the reader's helpers speak on Home; anything else is English"),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "enum": ["en", "es"]}"#),
            },
        ],
        body: None,
        responses: &[
            reply(
                "200",
                "The signed-in reader's home: the book in progress, ways back in, and the shelf",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::Home>(),
                }],
            ),
            error("401"),
            error("404"),
            error("409"),
            error("422"),
            error("503"),
        ],
        display: Display::Twin("displayHome"),
    }],
}];
