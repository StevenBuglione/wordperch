use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
};
use crate::types as t;

const SERVICE: Response = reply(
    "200",
    "The connected live voice service",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::VoiceService>(),
    }],
);

const AGENTS: Response = reply(
    "200",
    "The voices this reader may talk with",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::VoiceAgents>(),
    }],
);

const RECEIPT: Response = reply(
    "200",
    "What the action saved",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::VoiceReceipt>(),
    }],
);

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/voice",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAdminVoice",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[SERVICE, error("401"), error("403")],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "setAdminVoice",
                summary: None,
                description: Some(
                    "Connects a live voice service the owner runs or pays for. It takes realtime JSON events over a WebSocket. The server opens a session first, with no book and no sound, and saves nothing if that fails. Answers 409 while the plugin for voice services isn't installed and on.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::VoiceServiceChange>(),
                    }],
                }),
                responses: &[
                    SERVICE,
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("422"),
                    error("502"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteAdminVoice",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[reply("204", "Done", &[]), error("401"), error("403")],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/voice/first",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "setAdminVoiceFirst",
            summary: None,
            description: Some("Chooses the voice readers start with. A reader's own choice comes before it."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::VoiceFirstAgent>(),
                }],
            }),
            responses: &[SERVICE, error("400"), error("401"), error("403"), error("404")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/voice/owner/{agent}",
        parameters: &[Parameter {
            name: "agent",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "setAdminOwnerVoice",
            summary: None,
            description: Some(
                "Turns on a voice that only the server's owner may use, for the reader signed in here, once they agree to its points. It stays theirs until it is turned off. Turning it off ends a running conversation and forgets the agreement.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::OwnerVoiceChange>(),
                }],
            }),
            responses: &[
                SERVICE,
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/voice/test",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "testAdminVoice",
            summary: None,
            description: Some(
                "Asks the connected service a typed question about one made-up sentence and reports what it answered. Nothing from the library is sent and nothing is recorded.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What it answered",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::VoiceTest>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/voice/agents",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeVoiceAgents",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[Parameter {
                name: "thread",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The chat a call would continue. `answeredBy` then names the account that chat uses.",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
            }],
            body: None,
            responses: &[AGENTS, error("401")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/voice/agents/{agent}",
        parameters: &[Parameter {
            name: "agent",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "setMeVoiceAgent",
            summary: None,
            description: Some(
                "Agrees to send the reader's voice and passages to the voice's destination, or takes that back, and can make it the one Talk uses.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "thread",
                location: Location::Query,
                required: Some(false),
                description: Some(
                    "The chat a call would continue. `answeredBy` then names the account that chat uses.",
                ),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
            }],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::VoiceAgentChange>(),
                }],
            }),
            responses: &[
                AGENTS,
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/voice/actions/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getMeVoiceAction",
                summary: None,
                description: Some(
                    "What a voice action saved, for an app that lost the answer. Kept for a day, and only for the reader who asked.",
                ),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[RECEIPT, error("401"), error("404")],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "undoMeVoiceAction",
                summary: None,
                description: Some(
                    "Undoes one note or bookmark saved by voice in the last hour, and nothing else. A note that was changed since is kept: `voice_action_changed`. Asking again gives the same receipt.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: None,
                responses: &[RECEIPT, error("401"), error("403"), error("404"), error("409")],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/voice/ready",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readyMeVoice",
            summary: None,
            description: Some(
                "Says that the reader may start a talk soon, so the server can get the chosen agent's empty sandbox ready. Nothing is sent to the agent's company, no talk starts and nothing is charged. The server clears the sandbox when no talk uses it within two minutes. The reply is the same when there is nothing to prepare: Talk is off, the agent can't be used or the reader hasn't agreed to it.",
            ),
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[],
            body: None,
            responses: &[reply("204", "Heard", &[]), error("401"), error("403")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/voice/agents/{agent}/sample",
        parameters: &[Parameter {
            name: "agent",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "sampleMeVoiceAgent",
            summary: None,
            description: Some(
                "Lets the reader hear one of the agent's voices say a set sentence. Nothing from the library is sent. The reader must have agreed to the agent's destination. The server keeps the sample in memory, so hearing it again asks nobody. The reply is 24 kHz 16-bit mono little-endian PCM, as in a talk.",
            ),
            needs: Needs::Permission(Permission::UseAi),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::VoiceSampleRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The sample",
                    &[Media {
                        media_type: "audio/pcm",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
