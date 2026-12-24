use crate::operations::{
    Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/admin/server-address",
    parameters: &[],
    operations: &[
        Operation {
            method: Method::Get,
            id: "serverAddress",
            summary: None,
            description: Some(
                "The server's secure address and how far making it is. An app reads this again every second or two while the address is being made.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The address",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerAddress>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        },
        Operation {
            method: Method::Put,
            id: "chooseServerAddress",
            summary: None,
            description: Some(
                "Turns the secure address on for the owner's own devices or for everyone, or off. An address someone set up by hand is never replaced: the answer is then 409 address_exists. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AddressChoice>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The address, with the first step begun",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerAddress>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        },
    ],
}];
