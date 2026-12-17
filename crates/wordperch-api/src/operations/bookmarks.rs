//! The `bookmarks` routes.

use super::{Display, Location, Method, Operation, Parameter, PathItem, Schema, error, reply};

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/bookmarks/{bookmark}",
    parameters: &[],
    operations: &[Operation {
        method: Method::Delete,
        id: "readerDeleteBookmark",
        summary: None,
        description: None,
        public: false,
        parameters: &[Parameter {
            name: "bookmark",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "minLength": 36, "maxLength": 36}"#),
        }],
        body: None,
        responses: &[
            reply("204", "Removed", &[]),
            error("401"),
            error("403"),
            error("404"),
            error("503"),
        ],
        display: Display::Twin("displayDeleteBookmark"),
    }],
}];
