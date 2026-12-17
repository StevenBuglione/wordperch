//! The `release` routes.

use super::{Display, Media, Method, Operation, PathItem, Schema, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/release",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "release",
        summary: None,
        description: None,
        public: true,
        parameters: &[],
        body: None,
        responses: &[reply(
            "200",
            "The version and household build this server runs; build 0 is a development build. Its release notes are at /release-notes.",
            &[Media {
                media_type: "application/json",
                schema: Schema::of::<t::ServerRelease>(),
            }],
        )],
        display: Display::Same,
    }],
}];
