use crate::operations::audiobooks::{AUDIO, AUDIOBOOK, COVER, LIMIT, LISTED, OFFSET, ONE, PART, PLACE, SIZE};
use crate::operations::editions::progress::{BEGAN, BEGINS};
use crate::operations::music::RANGE;
use crate::operations::{Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

macro_rules! json {
    ($type:ty) => {
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<$type>(),
        }]
    };
}

macro_rules! body {
    ($type:ty) => {
        Some(Body {
            required: true,
            content: json!($type),
        })
    };
}

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/me/audiobooks",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayAudiobooks",
            summary: None,
            description: Some(
                "What was found in the folder libraries this reader may open. An ebook of the same title is not joined to it.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[OFFSET, LIMIT],
            body: None,
            responses: LISTED,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/audiobooks/{audiobook}",
        parameters: &[AUDIOBOOK],
        operations: &[Operation {
            method: Method::Get,
            id: "displayAudiobook",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: ONE,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/audiobooks/{audiobook}/cover",
        parameters: &[AUDIOBOOK],
        operations: &[Operation {
            method: Method::Get,
            id: "displayAudiobookCover",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[SIZE],
            body: None,
            responses: COVER,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/audiobooks/{audiobook}/parts/{part}",
        parameters: &[AUDIOBOOK, PART],
        operations: &[Operation {
            method: Method::Get,
            id: "displayAudiobookPart",
            summary: None,
            description: Some("The file as it is stored, never converted."),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[RANGE],
            body: None,
            responses: AUDIO,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/audiobooks/{audiobook}/place",
        parameters: &[AUDIOBOOK],
        operations: &[
            Operation {
                method: Method::Get,
                id: "displayAudiobookPlace",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: PLACE,
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "displaySaveAudiobookPlace",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[BEGAN, BEGINS],
                body: body!(t::DisplayAudiobookPlaceSave),
                responses: &[
                    reply(
                        "200",
                        "Saved, or kept because another device saved a place since",
                        json!(t::DisplayAudiobookPlaceSaved),
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
