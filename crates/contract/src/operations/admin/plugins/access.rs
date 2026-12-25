use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATH: PathItem = PathItem {
    path: "/api/v2/admin/plugin-registries/{registry}/access",
    parameters: &[Parameter {
        name: "registry",
        location: Location::Path,
        required: Some(true),
        description: None,
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
    }],
    operations: &[
        Operation {
            method: Method::Put,
            id: "pluginRegistryAccess",
            summary: None,
            description: Some("Sets or replaces pull access for this source. No stored secret is returned."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PluginPullAccess>(),
                }],
            }),
            responses: &[
                reply("204", "Changed", &[]),
                error("400"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        },
        Operation {
            method: Method::Delete,
            id: "pluginRegistryRevoke",
            summary: None,
            description: Some("Forgets the pull credential and suspends new pulls until access is set again."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[reply("204", "Revoked", &[]), error("403"), error("404"), error("503")],
            display: Display::No,
        },
    ],
};
