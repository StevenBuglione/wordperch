use super::music::BOOK;
use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, Scope,
    error, reply,
};
use crate::types as t;

pub(super) const ADMIN: Needs = Needs::Scoped(Permission::ManageLibraries, Scope::Admin);
pub(super) const OWN: Needs = Needs::Permission(Permission::ReadOwn);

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

pub(super) const fn text(name: &'static str, location: Location, description: &'static str) -> Parameter {
    Parameter {
        name,
        location,
        required: Some(true),
        description: Some(description),
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string", "minLength": 1, "maxLength": 200}"#),
    }
}

pub(super) use {body, json};

const LINK: Parameter = text("link", Location::Path, "The id of the link.");
const FOR_BOOK: Parameter = text("book", Location::Query, "The book the links are about.");
const WORDS: Parameter = Parameter {
    name: "words",
    location: Location::Query,
    required: Some(false),
    description: Some("Words of the title, and the year. Every film without them."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 200}"#),
};
const LINKS: Response = reply("200", "The links of the book as they are now", json!(t::ScreenLinks));
pub(super) const fn operation(
    method: Method,
    id: &'static str,
    needs: Needs,
    responses: &'static [Response],
) -> Operation {
    Operation {
        method,
        id,
        summary: None,
        description: None,
        needs,
        parameters: &[],
        body: None,
        responses,
        display: Display::No,
    }
}

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/screen/links",
        parameters: &[],
        operations: &[
            Operation {
                summary: Some("The films linked to a book, and to the series it is in."),
                parameters: &[FOR_BOOK],
                ..operation(
                    Method::Get,
                    "adminScreenLinks",
                    ADMIN,
                    &[
                        LINKS,
                        error("400"),
                        error("401"),
                        error("403"),
                        error("404"),
                        error("503"),
                    ],
                )
            },
            Operation {
                summary: Some("Links a book, or the series it is in, to a film."),
                description: Some(
                    "The link is kept by the film's identifiers, never by a file or a plugin, so it stays when a plugin is removed.",
                ),
                body: body!(t::ScreenLinkNew),
                ..operation(
                    Method::Post,
                    "adminScreenLinkAdd",
                    ADMIN,
                    &[
                        LINKS,
                        error("400"),
                        error("401"),
                        error("403"),
                        error("404"),
                        error("409"),
                        error("413"),
                        error("415"),
                        error("503"),
                    ],
                )
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/screen/links/{link}",
        parameters: &[LINK],
        operations: &[
            Operation {
                summary: Some("Changes which film a link is about, or how the two belong together."),
                parameters: &[FOR_BOOK],
                body: body!(t::ScreenLinkChange),
                ..operation(
                    Method::Put,
                    "adminScreenLinkChange",
                    ADMIN,
                    &[
                        LINKS,
                        error("400"),
                        error("401"),
                        error("403"),
                        error("404"),
                        error("409"),
                        error("413"),
                        error("415"),
                        error("503"),
                    ],
                )
            },
            Operation {
                summary: Some("Removes a link. The film and its files stay as they are."),
                parameters: &[FOR_BOOK],
                ..operation(
                    Method::Delete,
                    "adminScreenLinkRemove",
                    ADMIN,
                    &[
                        LINKS,
                        error("400"),
                        error("401"),
                        error("403"),
                        error("404"),
                        error("503"),
                    ],
                )
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/screen/films",
        parameters: &[],
        operations: &[Operation {
            summary: Some("The films and series the video plugins have, and the ones already linked."),
            parameters: &[WORDS],
            ..operation(
                Method::Get,
                "adminScreenFilms",
                ADMIN,
                &[
                    reply("200", "The films", json!(t::ScreenFilms)),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/books/{book}/screen",
        parameters: &[BOOK],
        operations: &[Operation {
            summary: Some("The films of a book."),
            display: Display::Twin("displayBookScreen"),
            ..operation(
                Method::Get,
                "getBookScreen",
                OWN,
                &[
                    reply("200", "The films", json!(t::BookScreen)),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
            )
        }],
    },
    PathItem {
        path: "/api/v2/display/me/books/{book}/screen",
        parameters: &[BOOK],
        operations: &[operation(
            Method::Get,
            "displayBookScreen",
            OWN,
            &[
                reply("200", "The films", json!(t::BookScreen)),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
        )],
    },
    PathItem {
        path: "/api/v2/display/me/video/trailers",
        parameters: &[],
        operations: &[Operation {
            summary: Some("The books whose film has a trailer that may play by itself on this TV."),
            description: Some(
                "A film for adults, one above the reader's age limit, and one whose age isn't known to a reader with a limit are left out.",
            ),
            ..operation(
                Method::Get,
                "displayTrailers",
                OWN,
                &[
                    reply("200", "The books", json!(t::BookTrailers)),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
            )
        }],
    },
];
