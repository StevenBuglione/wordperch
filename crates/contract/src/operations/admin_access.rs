use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

const fn id(name: &'static str) -> Parameter {
    Parameter {
        name,
        location: Location::Path,
        required: Some(true),
        description: None,
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string"}"#),
    }
}

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/admin",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminAccess",
            summary: Some("Whether this account and device may open administration"),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The access",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAccess>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/account",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "createAdminAccount",
            summary: Some(
                "Give the reader signed in here a WordPerch account, make it the admin and trust this device",
            ),
            description: None,
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AdminAccountRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The same sign-in, now a WordPerch account, with its cookie renewed",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAccountCreated>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/open",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "openAdmin",
            summary: Some("Confirm it is the admin on a trusted device and open administration for an hour"),
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AdminOpenRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Open, with a session cookie",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminDeviceSecret>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/passkey/challenge",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminPasskeyChallenge",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "A challenge bound to this sign-in",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PasskeyChallenge>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/passkey/open",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "openAdminWithPasskey",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::PasskeyFinish>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Open, with a session cookie",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminDeviceSecret>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/request",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "askForAdmin",
            summary: Some("Ask a trusted device to approve this one"),
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The request",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminApproval>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/request/finish",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "finishAdminRequest",
            summary: Some("Take the approval once and become trusted"),
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AdminApprovalFinish>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Trusted",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminDeviceSecret>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/requests",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminRequests",
            summary: Some("The devices asking to be trusted, for a trusted device to answer"),
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The requests",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminApprovalRequests>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/admin/requests/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "answerAdminRequest",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::OpenAdministration),
            parameters: &[id("id")],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AdminDecision>(),
                }],
            }),
            responses: &[
                reply("204", "Answered", &[]),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/link",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Post,
                id: "linkAdminAccount",
                summary: Some("Link the reading account signed in here as the admin and trust this device"),
                description: None,
                needs: Needs::Permission(Permission::ManagePeople),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminTrustRequest>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Linked",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminDeviceSecret>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("429"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "unlinkAdminAccount",
                summary: Some("Give up being an Admin, with every device this person trusted"),
                description: Some(
                    "`last_admin` when nobody else could open administration, unless the server computer's code opened it.",
                ),
                needs: Needs::Permission(Permission::ManagePeople),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "They are a Reader now", &[]),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/trusted-devices",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminTrustedDevices",
            summary: Some("The devices that may open administration"),
            description: None,
            needs: Needs::Permission(Permission::ManagePeople),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The devices",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::TrustedAdminDevices>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/trusted-devices/{id}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "adminDistrustDevice",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ManagePeople),
            parameters: &[id("id")],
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
];
