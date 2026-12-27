use super::editions::progress::{BEGAN, BEGINS};
use super::music::{BINARY, RANGE};
use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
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

pub(super) const AUDIOBOOK: Parameter = Parameter {
    name: "audiobook",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 64}"#),
};

pub(super) const PART: Parameter = Parameter {
    name: "part",
    location: Location::Path,
    required: Some(true),
    description: Some("Counted from 0"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 0}"#),
};

pub(super) const OFFSET: Parameter = Parameter {
    name: "offset",
    location: Location::Query,
    required: Some(false),
    description: Some("How many to skip"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 0, "default": 0}"#),
};

pub(super) const LIMIT: Parameter = Parameter {
    name: "limit",
    location: Location::Query,
    required: Some(false),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 1, "maximum": 200, "default": 50}"#),
};

pub(super) const SIZE: Parameter = Parameter {
    name: "size",
    location: Location::Query,
    required: Some(false),
    description: Some("The longest side in pixels. A larger size may be answered."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 64, "maximum": 1024, "default": 320}"#),
};

const KEY: Parameter = Parameter {
    name: "Idempotency-Key",
    location: Location::Header,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

const READER: Parameter = Parameter {
    name: "WordPerch-Reader",
    location: Location::Header,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "format": "uuid"}"#),
};

const IF_MATCH: Parameter = Parameter {
    name: "If-Match",
    location: Location::Header,
    required: Some(false),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

const IF_NONE_MATCH: Parameter = Parameter {
    name: "If-None-Match",
    location: Location::Header,
    required: Some(false),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

pub(super) const LISTED: &[super::Response] = &[
    reply("200", "This reader's audiobooks, by title", json!(t::AudiobookList)),
    error("400"),
    error("401"),
    error("503"),
];

pub(super) const ONE: &[super::Response] = &[
    reply("200", "The audiobook", json!(t::AudiobookDetails)),
    error("401"),
    error("404"),
    error("503"),
];

pub(super) const COVER: &[super::Response] = &[
    reply(
        "200",
        "The cover",
        &[Media {
            media_type: "image/jpeg",
            schema: BINARY,
        }],
    ),
    error("400"),
    error("401"),
    error("404"),
    error("503"),
];

pub(super) const AUDIO: &[super::Response] = &[
    reply(
        "200",
        "The whole part",
        &[Media {
            media_type: "audio/*",
            schema: BINARY,
        }],
    ),
    reply(
        "206",
        "The bytes asked for",
        &[Media {
            media_type: "audio/*",
            schema: BINARY,
        }],
    ),
    error("401"),
    error("404"),
    error("409"),
    error("416"),
    error("429"),
    error("503"),
];

pub(super) const PLACE: &[super::Response] = &[
    reply("200", "The reader's saved place", json!(t::AudiobookPlace)),
    reply("204", "No place yet", &[]),
    error("401"),
    error("404"),
    error("503"),
];

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/audiobooks",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getAudiobooks",
            summary: None,
            description: Some(
                "What was found in the folder libraries this reader may open. An ebook of the same title is not joined to it.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[OFFSET, LIMIT],
            body: None,
            responses: LISTED,
            display: Display::Twin("displayAudiobooks"),
        }],
    },
    PathItem {
        path: "/api/v2/me/audiobooks/{audiobook}",
        parameters: &[AUDIOBOOK],
        operations: &[Operation {
            method: Method::Get,
            id: "getAudiobook",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: ONE,
            display: Display::Twin("displayAudiobook"),
        }],
    },
    PathItem {
        path: "/api/v2/me/audiobooks/{audiobook}/cover",
        parameters: &[AUDIOBOOK],
        operations: &[Operation {
            method: Method::Get,
            id: "getAudiobookCover",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[SIZE],
            body: None,
            responses: COVER,
            display: Display::Twin("displayAudiobookCover"),
        }],
    },
    PathItem {
        path: "/api/v2/me/audiobooks/{audiobook}/parts/{part}",
        parameters: &[AUDIOBOOK, PART],
        operations: &[Operation {
            method: Method::Get,
            id: "getAudiobookPart",
            summary: None,
            description: Some("The file as it is stored, never converted."),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[RANGE],
            body: None,
            responses: AUDIO,
            display: Display::Twin("displayAudiobookPart"),
        }],
    },
    PathItem {
        path: "/api/v2/me/audiobooks/{audiobook}/place",
        parameters: &[AUDIOBOOK],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAudiobookPlace",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: PLACE,
                display: Display::Twin("displayAudiobookPlace"),
            },
            Operation {
                method: Method::Put,
                id: "saveAudiobookPlace",
                summary: None,
                description: Some(
                    "Saves the place with the same check as a place in a text: a place another device saved since is given back with 412. When the files changed, 409 audiobook_changed says to ask for the audiobook again.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[KEY, READER, IF_MATCH, IF_NONE_MATCH, BEGAN, BEGINS],
                body: body!(t::AudiobookPlaceSave),
                responses: &[
                    reply("200", "The saved place", json!(t::AudiobookPlace)),
                    reply(
                        "412",
                        "Another device saved a place since",
                        json!(t::StaleAudiobookPlace),
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("428"),
                    error("503"),
                ],
                display: Display::Twin("displaySaveAudiobookPlace"),
            },
        ],
    },
];
