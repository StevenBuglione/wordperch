use crate::operations::music::{BINARY, BOOK, CURSOR, EDITION, INSIDE, ITEM, LIMIT, QUERY, RANGE, SIZE, SOURCE, VIEW};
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
        path: "/api/v2/display/me/music",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusic",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[reply("200", "The sources", json!(t::MusicSources)), error("401")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/items",
        parameters: &[SOURCE],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusicItems",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[VIEW, QUERY, INSIDE, CURSOR, LIMIT],
            body: None,
            responses: &[
                reply("200", "One page", json!(t::MusicPage)),
                error("400"),
                error("401"),
                error("404"),
                error("409"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/items/{item}",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusicItem",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The album, playlist or track", json!(t::MusicItem)),
                error("401"),
                error("404"),
                error("409"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/items/{item}/artwork",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusicArtwork",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[SIZE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The cover, as JPEG, PNG or WebP",
                    &[Media {
                        media_type: "image/*",
                        schema: BINARY,
                    }],
                ),
                reply("204", "It has no cover", &[]),
                error("400"),
                error("401"),
                error("404"),
                error("409"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/items/{item}/audio",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusicAudio",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[RANGE],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The whole track",
                    &[Media {
                        media_type: "audio/*",
                        schema: BINARY,
                    }],
                ),
                reply(
                    "206",
                    "The part asked for",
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
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/player",
        parameters: &[SOURCE],
        operations: &[
            Operation {
                method: Method::Get,
                id: "displayMusicPlayer",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply("200", "What is playing", json!(t::MusicPlaying)),
                    error("401"),
                    error("404"),
                    error("409"),
                    error("429"),
                    error("502"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "displayCommandMusicPlayer",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: body!(t::MusicCommand),
                responses: &[
                    reply("200", "What is playing now", json!(t::MusicPlaying)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("429"),
                    error("502"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/display/me/music/{source}/destinations",
        parameters: &[SOURCE],
        operations: &[Operation {
            method: Method::Get,
            id: "displayMusicDestinations",
            summary: None,
            description: Some(
                "Where a controlled player can play, and which place the reader chose. Choosing one is left to their phone.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The places it can play", json!(t::MusicDestinations)),
                error("401"),
                error("404"),
                error("409"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/me/books/{book}/music",
        parameters: &[BOOK],
        operations: &[
            Operation {
                method: Method::Get,
                id: "displayBookMusic",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[EDITION],
                body: None,
                responses: &[
                    reply("200", "The reader's music for the book", json!(t::BookMusic)),
                    error("401"),
                    error("404"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "displaySetBookMusic",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: body!(t::BookMusicChange),
                responses: &[
                    reply("200", "The reader's music for the book", json!(t::BookMusic)),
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
            },
        ],
    },
    PathItem {
        path: "/api/v2/display/me/books/{book}/music/chapter",
        parameters: &[BOOK],
        operations: &[Operation {
            method: Method::Post,
            id: "displayFollowBookMusic",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: body!(t::MusicChapterChange),
            responses: &[
                reply("200", "The music for the chapter", json!(t::MusicFollowed)),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("429"),
                error("502"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
