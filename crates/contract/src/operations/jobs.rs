use super::{Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/jobs",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "readerJobs",
        summary: None,
        description: None,
        needs: Needs::Permission(Permission::ReadOwn),
        parameters: &[],
        body: None,
        responses: &[
            reply(
                "200",
                "The reader's own jobs and the server's, without names or controls",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ServerJobs>(),
                }],
            ),
            error("401"),
        ],
        display: Display::No,
    }],
}];
