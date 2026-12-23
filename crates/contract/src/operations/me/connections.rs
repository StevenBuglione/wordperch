use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/credentials",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listCredentials",
            summary: None,
            description: Some(
                "The slots this reader may fill and the secrets they keep, never their values. Readers only; a paired TV can't reach it.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Slots and secrets",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CredentialList>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Twin("listDisplayCredentials"),
        }],
    },
    PathItem {
        path: "/api/v2/me/credentials/{kind}/{provider}",
        parameters: &[
            Parameter {
                name: "kind",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "enum": ["library", "intelligence"]}"#),
            },
            Parameter {
                name: "provider",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z0-9_-]{1,40}$"}"#),
            },
        ],
        operations: &[Operation {
            method: Method::Put,
            id: "linkCredential",
            summary: None,
            description: Some(
                "Links a secret in this slot, or replaces the one there and keeps its handle. The secret is never returned. A Kavita key must belong to the account the reader signed in with (409 otherwise).",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::CredentialInput>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Linked",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CredentialStatus>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/credentials/{handle}",
        parameters: &[Parameter {
            name: "handle",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeCredential",
            summary: None,
            description: Some(
                "Removes one of the reader's secrets. Removing the Kavita account signs the reader out on every device.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply("204", "Removed", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/libraries",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "libraryAccounts",
            summary: None,
            description: Some(
                "The other libraries where the owner lets each reader link their own account (#186), and whether this reader has. Readers only.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's library accounts",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::LibraryAccounts>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/libraries/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z0-9]{1,16}$"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Put,
                id: "linkLibraryAccount",
                summary: None,
                description: Some(
                    "Links the reader's account on this library, or replaces it, once the library accepts the key. Its books then show for this reader alone, as that account allows. The key goes into the reader's vault slot library/member-<id> and is never returned.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::CredentialInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Linked",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::LibraryAccounts>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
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
                id: "unlinkLibraryAccount",
                summary: None,
                description: Some(
                    "Unlinks it: the key leaves the reader's vault and the library's books leave their shelves. Their places and notes in those books stay.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Unlinked",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::LibraryAccounts>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/push/config",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "pushConfig",
            summary: None,
            description: Some(
                "The server's Web Push (VAPID) key, and whether the owner's iPhone and iPad relay is on.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "How this server delivers alerts while WordPerch is closed",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PushConfig>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/reading-apps",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readingAppsList",
                summary: None,
                description: Some(
                    "The reader's passwords for other reading apps over OPDS (#129), with each one's latest downloads. Reader sessions only.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Passwords, active first",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReadingAppList>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "readingAppCreate",
                summary: None,
                description: Some(
                    "Makes a password for one reading app. The secret is returned this once and stored only as a digest. It opens only /opds/.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReadingAppInput>(),
                    }],
                }),
                responses: &[
                    reply(
                        "201",
                        "The new password and its secret",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReadingAppCreated>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/reading-apps/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "readingAppRevoke",
            summary: None,
            description: Some(
                "Revokes the password: the next request with it is refused. It stays listed with its downloads.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply("204", "Revoked", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
