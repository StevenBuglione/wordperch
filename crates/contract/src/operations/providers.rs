use super::{Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/providers",
    parameters: &[],
    operations: &[Operation {
        method: Method::Get,
        id: "listProviders",
        summary: None,
        description: None,
        needs: Needs::Permission(Permission::UsePlugins),
        parameters: &[],
        body: None,
        responses: &[
            reply(
                "200",
                "Configured inference providers visible to the authenticated reader",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<Vec<t::ProviderDescriptor>>(),
                }],
            ),
            error("401"),
            error("503"),
        ],
        display: Display::No,
    }],
}];
