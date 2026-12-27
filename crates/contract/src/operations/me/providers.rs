use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/ai",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "listAiConnections",
            summary: None,
            description: Some(
                "Each AI provider this reader may sign in to with their own account, and whether they are connected. A paired TV sees the same, read-only. Only providers the operator turned on are listed. No token is ever returned.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Connections",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiConnections>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/me/voice",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getVoiceAvailability",
            summary: None,
            description: Some(
                "Whether this reader may talk with a live voice now, and if not, why. It describes the agent Talk would use; /api/v2/me/voice/agents lists them all. The session itself is the WebSocket at /api/v2/me/voice/live, from a trusted origin: the device opens with the book and its place, the server takes the passage from its own copy within what the reader has read, and speech is passed on only in a listening window the reader opened. Speech both ways is binary frames of 24 kHz 16-bit mono PCM. The server's text frames are connected, heard and answer (pieces as they come, then final with the whole line), action, dropped or denied with a code and reason, and ended. Nothing is recorded; the reader's history keeps one receipt with its start and end.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "book",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The book a conversation with a purpose would be about. The answer then lists `purposes`.",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 128}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Availability",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::VoiceAvailability>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "disconnectAiProvider",
            summary: None,
            description: Some(
                "Signs this reader out of the provider, removes the token held on the server and, where the provider lets WordPerch, ends the access there (#195). Readers only; a TV gets 403.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Disconnected; removed is false when the program could not confirm sign-out",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiDisconnected>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/consent",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAiConsent",
                summary: None,
                description: Some(
                    "The terms for sending text off this server through the reader's own key, and their consent if given (#17). Readers only; a TV gets 403. Sends nothing to the provider.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Terms",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ConsentTerms>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "allowAiProvider",
                summary: None,
                description: Some(
                    "Allows the provider once, or changes the spend bounds. Bounds outside the range, or bounds for a provider that reports no cost, are intelligence_spend_invalid (422); a stale revision is intelligence_conflict.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ConsentChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Allowed",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SpendConsent>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "withdrawAiProvider",
                summary: None,
                description: Some(
                    "Withdraws consent: nothing more is sent through the provider until the reader allows it again. The key still works at the provider.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "Withdrawn", &[]),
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
        path: "/api/v2/me/ai/{provider}/sign-in",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "beginAiSignIn",
            summary: None,
            description: Some(
                "Starts the provider's own sign-in for this reader on this device (web, phone, tablet or desktop; the X-WordPerch-Surface header names which). A device-code provider returns userCode and finishes by itself; otherwise the reader pastes the provider's code back. A TV gets 403.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Started",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiSignInStarted>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/sign-in/{flow}",
        parameters: &[
            Parameter {
                name: "provider",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
            },
            Parameter {
                name: "flow",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 16, "maxLength": 128}"#),
            },
        ],
        operations: &[
            Operation {
                method: Method::Get,
                id: "aiSignInProgress",
                summary: None,
                description: Some(
                    "How this reader's device-code sign-in stands while they finish at the provider. A flow that isn't the caller's reads as cancelled.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Progress",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiSignInProgress>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "completeAiSignIn",
                summary: None,
                description: Some(
                    "Passes the provider's one-time code once to this reader's sign-in. For a device-code sign-in the code is empty, and the answer waits until the provider has approved or refused. Only the account category comes back.",
                ),
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiCode>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "Signed in",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiAccount>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "cancelAiSignIn",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageAccount),
                parameters: &[],
                body: None,
                responses: &[
                    reply("204", "Cancelled, or not this reader's", &[]),
                    error("401"),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/agreement",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "agreeToAiDisclosure",
            summary: None,
            description: Some(
                "Records that this reader read the provider's disclosure and agreed to it, and confirmed being 18 or older if it asks. A sign-in and every task are refused with agreement_required until then, and again when the disclosure changes. Disconnecting forgets it.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiAgreement>(),
                }],
            }),
            responses: &[
                reply("204", "Agreed", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/answer",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "answerAiQuestion",
            summary: None,
            description: Some(
                "Keeps this reader's own answer to what the program's maker asks (#320), which WordPerch passes on when they first talk with it. Refused with agreement_changed for another version, or once the program took the answer or the reader's account already holds one. Only for the reader who may use the program's voice. Disconnecting forgets it.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiAnswer>(),
                }],
            }),
            responses: &[
                reply("204", "Kept", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/unresolved",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "settleAiAccess",
            summary: None,
            description: Some(
                "This reader checked an access that nobody confirmed had ended (#195), so it is no longer shown. Nothing is sent to the provider. It works for a provider that has since been removed. Readers only; a TV gets 403.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: None,
            responses: &[reply("204", "Settled", &[]), error("401"), error("403")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/handoff",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "startAiHandoff",
            summary: None,
            description: Some(
                "A single-use, short-lived reference for the Scan to sign in QR code. It carries no token, code or personal data and is bound to this reader. A paired TV may make one for the reader who approved it; only that reader's phone can redeem it.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Reference",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiHandoff>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("429"),
            ],
            display: Display::Same,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/handoff/redeem",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "redeemAiHandoff",
            summary: None,
            description: Some(
                "The phone that scanned the QR code starts the provider's sign-in there. A different reader, a reused or expired reference, or a TV is refused.",
            ),
            needs: Needs::Permission(Permission::ManageAccount),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiHandoffRedeem>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Started",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiSignInStarted>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/{provider}/handoff/progress",
        parameters: &[Parameter {
            name: "provider",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "aiHandoffProgress",
            summary: None,
            description: Some(
                "How the sign-in that a Scan to sign in code began is going, for the screen that shows the code. waiting until the phone that scanned it is done, then connected, refused, cancelled or expired. A code that isn't this reader's reads as expired.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AiHandoffRedeem>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Progress",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiSignInProgress>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("415"),
            ],
            display: Display::Same,
        }],
    },
];
