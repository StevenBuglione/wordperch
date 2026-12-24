use super::{Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/capabilities",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "capabilities",
        summary: None,
        description: None,
        needs: Needs::Nobody("an app asks before it signs in"),
        parameters: &[Parameter {
            name: "displayMajor",
            location: Location::Query,
            required: None,
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "integer"}"#),
        }],
        body: None,
        responses: &[
            reply(
                "200",
                "Installation features",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::Features>(),
                }],
            ),
            error("426"),
        ],
        display: Display::Same,
    }],
}];
