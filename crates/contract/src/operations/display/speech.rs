use crate::operations::speech::{READING, SPEAKER, SPEAKERS, VOICES};
use crate::operations::{Body, Display, Media, Method, Operation, PathItem, Schema};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/me/speech",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displaySpeech",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: SPEAKERS,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/speech/{speaker}/voices",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Get,
            id: "displaySpeechVoices",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: VOICES,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/speech/{speaker}/readings",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Post,
            id: "displayReadSpeech",
            summary: None,
            description: Some(
                "Reads one passage aloud on a paired display, after its reader agreed on another device.",
            ),
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SpeechPassage>(),
                }],
            }),
            responses: READING,
            display: Display::No,
        }],
    },
];
