use crate::operations::{Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "currentOwner",
                summary: None,
                description: None,
                needs: Needs::Nobody("it answers who is signed in, or that nobody is"),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Current authenticated owner",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::Json(
                                r##"{"oneOf": [{"$ref": "#/components/schemas/Owner"}, {"$ref": "#/components/schemas/Reader"}]}"##,
                            ),
                        }],
                    ),
                    error("401"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "readerDeleteProfile",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "204",
                        "The reader's WordPerch records are gone and they are signed out. Kavita is untouched.",
                        &[],
                    ),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/sign-in",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerSignInMethods",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "How the signed-in reader can sign in, and whether their identity-provider account is linked",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderSignIn>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/sign-in/oidc",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "unlinkOidc",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "204",
                    "The identity-provider account no longer signs this reader in. Existing sessions stay.",
                    &[],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
];
