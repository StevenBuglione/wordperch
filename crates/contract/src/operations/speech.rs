use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const SPEAKER: &[Parameter] = &[Parameter {
    name: "speaker",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
}];

pub(in crate::operations) const SPEAKERS: &[Response] = &[
    reply(
        "200",
        "The speakers this reader may use",
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<t::SpeechSpeakers>(),
        }],
    ),
    error("401"),
];

pub(in crate::operations) const VOICES: &[Response] = &[
    reply(
        "200",
        "Its voices",
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<t::SpeechVoices>(),
        }],
    ),
    error("401"),
    error("404"),
    error("502"),
    error("503"),
];

pub(in crate::operations) const READING: &[Response] = &[
    reply(
        "200",
        "The audio, sent as it is made",
        &[Media {
            media_type: "audio/*",
            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
        }],
    ),
    error("400"),
    error("401"),
    error("402"),
    error("403"),
    error("404"),
    error("422"),
    error("429"),
    error("502"),
    error("503"),
];

pub(in crate::operations) const TIMED_READING: &[Response] = &[
    reply(
        "200",
        "The audio in parts as it is made, with the times of its words. The first part is a SpeechTimedStart. After it, a part in JSON is a SpeechTimedWords about the audio part that follows, and every other part is audio. Joined together, the audio parts are one file.",
        &[Media {
            media_type: "multipart/mixed",
            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
        }],
    ),
    error("400"),
    error("401"),
    error("402"),
    error("403"),
    error("404"),
    error("422"),
    error("429"),
    error("502"),
    error("503"),
];

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/speech",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAdminSpeech",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The connected speech service",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SpeechService>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "setAdminSpeech",
                summary: None,
                description: Some(
                    "Connects a speech service the owner runs or pays for. The server asks it for its voices first and saves nothing if that fails.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SpeechServiceChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The connected speech service",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::SpeechService>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteAdminSpeech",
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
        path: "/api/v2/me/speech",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeSpeech",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: SPEAKERS,
            display: Display::Twin("displaySpeech"),
        }],
    },
    PathItem {
        path: "/api/v2/me/speech/{speaker}",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Put,
            id: "setMeSpeechSpeaker",
            summary: None,
            description: Some("Agrees to send book text to the speaker, or takes that back."),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SpeechConsent>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The speakers this reader may use",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::SpeechSpeakers>(),
                    }],
                ),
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
        path: "/api/v2/me/speech/{speaker}/voices",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Get,
            id: "getMeSpeechVoices",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: VOICES,
            display: Display::Twin("displaySpeechVoices"),
        }],
    },
    PathItem {
        path: "/api/v2/me/speech/{speaker}/readings",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Post,
            id: "readMeSpeech",
            summary: None,
            description: Some(
                "Reads one passage of an open book aloud. The server takes the passage from its own copy of the book, so only the book's text is ever sent. Refused for a book kept private from AI, and until the reader has agreed to the speaker's destination. Closing the connection stops the reading.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SpeechPassage>(),
                }],
            }),
            responses: READING,
            display: Display::Twin("displayReadSpeech"),
        }],
    },
    PathItem {
        path: "/api/v2/me/speech/{speaker}/readings/timed",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Post,
            id: "readSpeechWithTimes",
            summary: None,
            description: Some(
                "Reads one passage aloud and says when each word is spoken, for a speaker that knows. Works for every speaker: one that does not know says so in the first part.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SpeechPassage>(),
                }],
            }),
            responses: TIMED_READING,
            display: Display::Twin("displayReadSpeechWithTimes"),
        }],
    },
];
