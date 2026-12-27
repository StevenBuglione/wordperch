use super::music::{BINARY, RANGE, SOURCE};
use super::screen::{ADMIN, OWN, body, json, operation, text};
use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
};
use crate::types as t;

const CHANGE: Needs = Needs::Permission(Permission::ChangeOwn);

const fn asked(name: &'static str, description: &'static str, schema: &'static str) -> Parameter {
    Parameter {
        name,
        location: Location::Query,
        required: Some(false),
        description: Some(description),
        deprecated: false,
        schema: Schema::Json(schema),
    }
}

const WORK: Parameter = text("work", Location::Path, "The film, series or episode, by its id.");
const PLAY: Parameter = text(
    "play",
    Location::Path,
    "What plays, as the answer to starting it named it.",
);
const PART: Parameter = text("part", Location::Path, "The part to send. A file has only main.");
const TRACK: Parameter = text("track", Location::Path, "The file, by its id.");
const PICTURE: Parameter = Parameter {
    name: "picture",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "enum": ["poster", "backdrop", "still"]}"#),
};
const SHELF: &[Parameter] = &[
    asked(
        "kind",
        "Only these. Both without it.",
        r#"{"type": "string", "enum": ["film", "series"]}"#,
    ),
    asked(
        "query",
        "Only these whose title has a word that starts with each of these words.",
        r#"{"type": "string", "maxLength": 100}"#,
    ),
    asked(
        "order",
        "By title without its article, or the newest first.",
        r#"{"type": "string", "enum": ["title", "added"], "default": "title"}"#,
    ),
    asked(
        "after",
        "Where the page before said the next one starts.",
        r#"{"type": "string", "maxLength": 1000}"#,
    ),
    asked(
        "limit",
        "How many.",
        r#"{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}"#,
    ),
];
const SIZED: &[Parameter] = &[
    asked(
        "width",
        "The picture is made to fit the next larger of 240, 480, 960 and 1920 pixels, and never larger than it is.",
        r#"{"type": "integer", "minimum": 1, "maximum": 4000, "default": 480}"#,
    ),
    asked(
        "v",
        "The picture's version. With the current one, the reply may be kept for a year.",
        r#"{"type": "string", "maxLength": 200}"#,
    ),
];
const TICKET: Parameter = Parameter {
    name: "ticket",
    location: Location::Query,
    required: Some(false),
    description: Some("The ticket that is part of the address the video plays from."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "minLength": 43, "maxLength": 43}"#),
};
const BEFORE: Parameter = asked(
    "before",
    "Only what was started before, in seconds since 1970.",
    r#"{"type": "integer", "minimum": 0}"#,
);
const FILE: &[Media] = &[Media {
    media_type: "video/*",
    schema: BINARY,
}];
const WEBVTT: &[Media] = &[Media {
    media_type: "text/vtt",
    schema: BINARY,
}];
const PICTURES: &[Media] = &[
    Media {
        media_type: "image/jpeg",
        schema: BINARY,
    },
    Media {
        media_type: "image/png",
        schema: BINARY,
    },
    Media {
        media_type: "image/webp",
        schema: BINARY,
    },
];

const SOURCES: Response = reply("200", "The video plugins and who may watch", json!(t::AdminVideo));
const PLAYS: &[Response] = &[
    reply("200", "Where it plays from", json!(t::VideoPlay)),
    error("400"),
    error("401"),
    error("403"),
    error("404"),
    error("409"),
    error("429"),
    error("503"),
];
const SHELVES: &[Response] = &[
    reply("200", "The films and series", json!(t::VideoShelf)),
    error("400"),
    error("401"),
    error("403"),
    error("503"),
];
const CONTINUED: &[Response] = &[
    reply("200", "What to go on with", json!(t::VideoCards)),
    error("401"),
    error("403"),
    error("503"),
];
const WORKS: &[Response] = &[
    reply("200", "The film, series or episode", json!(t::VideoWork)),
    error("401"),
    error("403"),
    error("404"),
    error("503"),
];
const DRAWN: &[Response] = &[
    reply("200", "The picture", PICTURES),
    error("400"),
    error("401"),
    error("403"),
    error("404"),
    error("409"),
    error("503"),
];
const NOTED: &[Response] = &[
    reply("204", "Kept", &[]),
    error("400"),
    error("401"),
    error("403"),
    error("404"),
    error("503"),
];
const ENDED: &[Response] = &[
    reply("204", "It no longer plays", &[]),
    error("401"),
    error("403"),
    error("503"),
];

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/video",
        parameters: &[],
        operations: &[Operation {
            summary: Some("The plugins that have videos, who may watch each, and the folders they read."),
            ..operation(
                Method::Get,
                "getAdminVideo",
                ADMIN,
                &[SOURCES, error("401"), error("403"), error("503")],
            )
        }],
    },
    PathItem {
        path: "/api/v2/admin/video/sources/{source}/readers",
        parameters: &[SOURCE],
        operations: &[Operation {
            summary: Some(
                "Says who may watch what a plugin has, or one part of it. A video that plays for someone else stops.",
            ),
            body: body!(t::VideoReaders),
            ..operation(
                Method::Put,
                "setAdminVideoReaders",
                ADMIN,
                &[
                    SOURCES,
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/video",
        parameters: &[],
        operations: &[Operation {
            summary: Some("The films and series this reader may watch, a page at a time."),
            parameters: SHELF,
            display: Display::Twin("displayVideo"),
            ..operation(Method::Get, "getVideo", OWN, SHELVES)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/continue",
        parameters: &[],
        operations: &[Operation {
            summary: Some("What this reader is in the middle of, and the next episodes."),
            display: Display::Twin("displayVideoContinue"),
            ..operation(Method::Get, "getVideoContinue", OWN, CONTINUED)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/works/{work}",
        parameters: &[WORK],
        operations: &[Operation {
            summary: Some("A film, series or episode with everything its page shows."),
            display: Display::Twin("displayVideoWork"),
            ..operation(Method::Get, "getVideoWork", OWN, WORKS)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/works/{work}/artwork/{picture}",
        parameters: &[WORK, PICTURE],
        operations: &[Operation {
            summary: Some("A picture of a film. An episode without its own has the one of its season or series."),
            description: Some("The plugin it comes from isn't asked and isn't told."),
            parameters: SIZED,
            display: Display::Twin("displayVideoArtwork"),
            ..operation(Method::Get, "getVideoArtwork", OWN, DRAWN)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/works/{work}/play",
        parameters: &[WORK],
        operations: &[Operation {
            summary: Some("Starts playing a film, an episode or a trailer."),
            description: Some("The plugin it comes from isn't asked and isn't told."),
            body: body!(t::VideoPlayRequest),
            display: Display::Twin("displayVideoPlay"),
            ..operation(Method::Post, "playVideo", OWN, PLAYS)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/works/{work}/watched",
        parameters: &[WORK],
        operations: &[Operation {
            summary: Some("Marks a film or episode as watched or not. For a series or season, every episode."),
            body: body!(t::VideoWatchedChange),
            display: Display::Twin("displayVideoWatched"),
            ..operation(Method::Put, "setVideoWatched", CHANGE, NOTED)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/plays/{play}/report",
        parameters: &[PLAY],
        operations: &[Operation {
            summary: Some("Says where the reader is in what plays."),
            description: Some(
                "The place belongs to the reader and the film, whatever file or device it came from. It never moves a place in a book.",
            ),
            body: body!(t::VideoReport),
            display: Display::Twin("displayVideoReport"),
            ..operation(Method::Post, "reportVideo", CHANGE, NOTED)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/plays/{play}",
        parameters: &[PLAY],
        operations: &[Operation {
            summary: Some("Ends what plays, so that its address opens nothing any more."),
            display: Display::Twin("displayVideoEnd"),
            ..operation(Method::Delete, "endVideo", OWN, ENDED)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/works/{work}/off-tv",
        parameters: &[WORK],
        operations: &[Operation {
            summary: Some("Keeps a film or series off every shared screen of this reader, or shows it there again."),
            body: body!(t::VideoOffTvChange),
            ..operation(Method::Put, "setVideoOffTv", CHANGE, NOTED)
        }],
    },
    PathItem {
        path: "/api/v2/me/video/history",
        parameters: &[],
        operations: &[
            Operation {
                summary: Some("What this reader watched, 50 at a time."),
                description: Some("It is never shown on a shared screen or to anyone else."),
                parameters: &[BEFORE],
                ..operation(
                    Method::Get,
                    "getVideoHistory",
                    OWN,
                    &[
                        reply("200", "What was watched", json!(t::VideoHistory)),
                        error("400"),
                        error("401"),
                        error("403"),
                        error("503"),
                    ],
                )
            },
            Operation {
                summary: Some("Forgets what this reader watched. Their places stay."),
                ..operation(
                    Method::Delete,
                    "forgetVideoHistory",
                    CHANGE,
                    &[reply("204", "Forgotten", &[]), error("401"), error("403"), error("503")],
                )
            },
        ],
    },
    PathItem {
        path: "/api/v2/play/{part}",
        parameters: &[PART],
        operations: &[Operation {
            summary: Some("The bytes of what is playing, with ranges."),
            parameters: &[TICKET, RANGE],
            ..operation(
                Method::Get,
                "playPart",
                Needs::Ticketed(Permission::ReadOwn, None),
                &[
                    reply("200", "The whole file", FILE),
                    reply("206", "The bytes that were asked for", FILE),
                    error("401"),
                    error("404"),
                    error("409"),
                    reply("416", "Those bytes are not in the file", &[]),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/play/{part}/subtitles",
        parameters: &[PART],
        operations: &[Operation {
            summary: Some("The subtitles inside what is playing and in files beside it, whole."),
            parameters: &[TICKET],
            ..operation(
                Method::Get,
                "playSubtitles",
                Needs::Ticketed(Permission::ReadOwn, None),
                &[
                    reply("200", "Every track whose text can be read", json!(t::VideoSubtitles)),
                    error("401"),
                    error("404"),
                    error("409"),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/play/{part}/subtitles/{track}",
        parameters: &[PART, TRACK],
        operations: &[Operation {
            summary: Some("One file with subtitles beside what is playing, as WebVTT."),
            description: Some("SubRip files and older text encodings are changed to WebVTT in UTF-8."),
            parameters: &[TICKET],
            ..operation(
                Method::Get,
                "playSubtitleFile",
                Needs::Ticketed(Permission::ReadOwn, None),
                &[
                    reply("200", "The subtitles", WEBVTT),
                    error("401"),
                    error("404"),
                    error("409"),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video",
        parameters: &[],
        operations: &[Operation {
            parameters: SHELF,
            ..operation(Method::Get, "displayVideo", OWN, SHELVES)
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video/continue",
        parameters: &[],
        operations: &[operation(Method::Get, "displayVideoContinue", OWN, CONTINUED)],
    },
    PathItem {
        path: "/api/v2/display/me/video/works/{work}",
        parameters: &[WORK],
        operations: &[operation(Method::Get, "displayVideoWork", OWN, WORKS)],
    },
    PathItem {
        path: "/api/v2/display/me/video/works/{work}/artwork/{picture}",
        parameters: &[WORK, PICTURE],
        operations: &[Operation {
            parameters: SIZED,
            ..operation(Method::Get, "displayVideoArtwork", OWN, DRAWN)
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video/works/{work}/play",
        parameters: &[WORK],
        operations: &[Operation {
            body: body!(t::VideoPlayRequest),
            ..operation(Method::Post, "displayVideoPlay", OWN, PLAYS)
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video/works/{work}/watched",
        parameters: &[WORK],
        operations: &[Operation {
            body: body!(t::VideoWatchedChange),
            ..operation(Method::Put, "displayVideoWatched", CHANGE, NOTED)
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video/plays/{play}/report",
        parameters: &[PLAY],
        operations: &[Operation {
            body: body!(t::VideoReport),
            ..operation(Method::Post, "displayVideoReport", CHANGE, NOTED)
        }],
    },
    PathItem {
        path: "/api/v2/display/me/video/plays/{play}",
        parameters: &[PLAY],
        operations: &[operation(Method::Delete, "displayVideoEnd", OWN, ENDED)],
    },
];
