use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/fonts",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerFonts",
                summary: None,
                description: Some(
                    "The fonts the reader added for their own reading (#144). Nobody else, the owner included, can list them.",
                ),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The reader's fonts and their limits",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderFonts>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::Twin("displayReaderFonts"),
            },
            Operation {
                method: Method::Post,
                id: "addReaderFont",
                summary: None,
                description: Some(
                    "Adds a TTF, OTF, WOFF or WOFF2 file of at most 10 MB. The server checks it and keeps it as plain OpenType for this reader only. The same file twice is the font already there.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[Parameter {
                    name: "name",
                    location: Location::Query,
                    required: Some(false),
                    description: Some("The file's name, as the reader chose it."),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/octet-stream",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The font as kept",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderFont>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("409"),
                    error("413"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/fonts/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerFontFile",
                summary: None,
                description: Some("The font's plain OpenType bytes, for the reader's own devices."),
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The font file",
                        &[
                            Media {
                                media_type: "font/ttf",
                                schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                            },
                            Media {
                                media_type: "font/otf",
                                schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                            },
                        ],
                    ),
                    error("401"),
                    error("404"),
                ],
                display: Display::Twin("displayReaderFontFile"),
            },
            Operation {
                method: Method::Put,
                id: "renameReaderFont",
                summary: None,
                description: Some(
                    "Renames the typeface the font belongs to: every one of the reader's files in that family.",
                ),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::FontRename>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The reader's fonts",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderFonts>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeReaderFont",
                summary: None,
                description: Some("Removes one of the reader's font files."),
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                }],
                body: None,
                responses: &[reply("204", "Removed", &[]), error("401"), error("403"), error("404")],
                display: Display::No,
            },
        ],
    },
];
