use crate::operations::speech::{READING, SPEAKER, SPEAKERS, TIMED_READING, VOICES};
use crate::operations::{Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema};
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
            needs: Needs::Permission(Permission::ReadOwn),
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
            needs: Needs::Permission(Permission::ReadOwn),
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
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/speech/{speaker}/readings/timed",
        parameters: SPEAKER,
        operations: &[Operation {
            method: Method::Post,
            id: "displayReadSpeechWithTimes",
            summary: None,
            description: Some("Reads one passage aloud on a paired display and says when each word is spoken."),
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
            display: Display::No,
        }],
    },
];
