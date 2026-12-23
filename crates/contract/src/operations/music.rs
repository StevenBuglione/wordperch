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

const BINARY: Schema = Schema::Json(r#"{"type": "string", "format": "binary"}"#);

const SOURCE: Parameter = Parameter {
    name: "source",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 64}"#),
};

const ITEM: Parameter = Parameter {
    name: "item",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 500}"#),
};

const FOLDER: Parameter = Parameter {
    name: "folder",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 64}"#),
};

const BOOK: Parameter = Parameter {
    name: "book",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 64}"#),
};

const VIEW: Parameter = Parameter {
    name: "view",
    location: Location::Query,
    required: Some(true),
    description: Some("What to list. Only what the source says it can do is answered."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "enum": ["albums", "playlists", "tracks", "search", "inside"]}"#),
};

const QUERY: Parameter = Parameter {
    name: "q",
    location: Location::Query,
    required: Some(false),
    description: Some("With search"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 200}"#),
};

const INSIDE: Parameter = Parameter {
    name: "inside",
    location: Location::Query,
    required: Some(false),
    description: Some("With inside: the album or playlist"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 500}"#),
};

const CURSOR: Parameter = Parameter {
    name: "cursor",
    location: Location::Query,
    required: Some(false),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 500}"#),
};

const LIMIT: Parameter = Parameter {
    name: "limit",
    location: Location::Query,
    required: Some(false),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}"#),
};

const SIZE: Parameter = Parameter {
    name: "size",
    location: Location::Query,
    required: Some(false),
    description: Some("The longest side in pixels. The source may answer with another size."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 64, "maximum": 1024, "default": 320}"#),
};

const RANGE: Parameter = Parameter {
    name: "Range",
    location: Location::Header,
    required: Some(false),
    description: Some("Bytes, as in RFC 9110"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

const EDITION: Parameter = Parameter {
    name: "edition",
    location: Location::Query,
    required: Some(false),
    description: Some("The edition being read; chapter choices come back for it"),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/music",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getAdminMusic",
            summary: None,
            description: Some("The folders WordPerch plays music from, and who may listen to each source."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The owner's music", json!(t::AdminMusic)),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/music/folders",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "addAdminMusicFolder",
            summary: None,
            description: Some(
                "Chooses a folder inside the music folder. Nothing in it is ever changed. It is read in the background.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: body!(t::MusicFolderChoice),
            responses: &[
                reply("200", "The owner's music", json!(t::AdminMusic)),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/music/folders/{folder}",
        parameters: &[FOLDER],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeAdminMusicFolder",
            summary: None,
            description: Some("Forgets the folder. The files and what readers chose are kept."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The owner's music", json!(t::AdminMusic)),
                error("401"),
                error("403"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/music/scan",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "scanAdminMusic",
            summary: None,
            description: Some("Looks for changes now instead of within a minute."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[reply("202", "The scan starts", &[]), error("401"), error("403")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/music/sources/{source}/readers",
        parameters: &[SOURCE],
        operations: &[Operation {
            method: Method::Put,
            id: "setAdminMusicReaders",
            summary: None,
            description: Some("Says who may use a source. A reader who no longer may is stopped at once."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: body!(t::MusicReaders),
            responses: &[
                reply("200", "The owner's music", json!(t::AdminMusic)),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/music",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeMusic",
            summary: None,
            description: Some(
                "The music this reader may play, and what each source can do. Nothing a source leaves out is offered or answered.",
            ),
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[reply("200", "The sources", json!(t::MusicSources)), error("401")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/music/{source}/items",
        parameters: &[SOURCE],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeMusicItems",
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
        path: "/api/v2/me/music/{source}/items/{item}",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeMusicItem",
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
        path: "/api/v2/me/music/{source}/items/{item}/artwork",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeMusicArtwork",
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
        path: "/api/v2/me/music/{source}/items/{item}/audio",
        parameters: &[SOURCE, ITEM],
        operations: &[Operation {
            method: Method::Get,
            id: "getMeMusicAudio",
            summary: None,
            description: Some(
                "The track as it is stored, never converted. The Content-Type says what it is, so an app can tell the reader when the device has no decoder for it.",
            ),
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
        path: "/api/v2/me/music/{source}/player",
        parameters: &[SOURCE],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getMeMusicPlayer",
                summary: None,
                description: Some(
                    "What a controlled player is playing for this reader. If the place they chose is gone, the answer is music_destination_gone and nothing plays until they ask again.",
                ),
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
                id: "commandMeMusicPlayer",
                summary: None,
                description: Some(
                    "Tells a controlled player what to do, at the place this reader chose and nowhere else.",
                ),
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
        path: "/api/v2/me/music/{source}/destinations",
        parameters: &[SOURCE],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getMeMusicDestinations",
                summary: None,
                description: None,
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
            },
            Operation {
                method: Method::Put,
                id: "chooseMeMusicDestination",
                summary: None,
                description: Some(
                    "Chooses where this reader hears the source. The place they used before is paused, and nothing starts by itself.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: body!(t::MusicDestinationChoice),
                responses: &[
                    reply("200", "The places it can play", json!(t::MusicDestinations)),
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
            Operation {
                method: Method::Delete,
                id: "leaveMeMusicDestination",
                summary: None,
                description: Some("Pauses the music and lets the place go."),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply("200", "The places it can play", json!(t::MusicDestinations)),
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
        path: "/api/v2/me/books/{book}/music",
        parameters: &[BOOK],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getMeBookMusic",
                summary: None,
                description: Some("The music this reader chose for a book and its chapters."),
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
                id: "setMeBookMusic",
                summary: None,
                description: Some(
                    "Chooses music for the book or for chapters, chooses silence, takes a choice back, or switches music on or off.",
                ),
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
        path: "/api/v2/me/books/{book}/music/chapter",
        parameters: &[BOOK],
        operations: &[Operation {
            method: Method::Post,
            id: "followMeBookMusic",
            summary: None,
            description: Some(
                "Says the reader moved to another chapter. If they switched music on for the book and the chapter has other music, a controlled player changes to it. The same music is never restarted, and nothing starts at a place that was lost.",
            ),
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
