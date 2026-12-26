use crate::operations::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/display/editions/{edition}/pages",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayPdfLayout",
            summary: None,
            description: Some(
                "A prepared PDF's pages for reading in its original layout, with the TV's own sign-in (#124).",
            ),
            needs: Needs::Permission(Permission::ReadLibrary),
            parameters: &[Parameter {
                name: "edition",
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
                    "Each page's size and where its text begins",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PdfLayout>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/editions/{edition}/pages/{page}/words",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayPdfWords",
            summary: None,
            description: Some(
                "The words on one page of a text PDF, each with where it is in its chapter's text and its box as fractions of the page, for drawing highlights over the page and choosing words on it, on a TV (#124). A scan's pages have none.",
            ),
            needs: Needs::Permission(Permission::ReadLibrary),
            parameters: &[
                Parameter {
                    name: "edition",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "page",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer", "minimum": 1}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The page's words in reading order",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::PdfWords>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/editions/{edition}/pages/{page}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayPdfPage",
            summary: None,
            description: Some(
                "One page drawn at one of the layout's widths: PNG for a text PDF, JPEG for a scan. The ETag never changes for the same page and width.",
            ),
            needs: Needs::Permission(Permission::ReadLibrary),
            parameters: &[
                Parameter {
                    name: "edition",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "page",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer", "minimum": 1}"#),
                },
                Parameter {
                    name: "width",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer"}"#),
                },
                Parameter {
                    name: "If-None-Match",
                    location: Location::Header,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The drawn page",
                    &[
                        Media {
                            media_type: "image/png",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/jpeg",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                    ],
                ),
                reply("304", "The reader already has this page at this width", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/editions/{edition}/markup",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayReaderChapterMarkup",
            summary: None,
            description: Some("The TV's copy of a chapter's markup, with the TV's own sign-in."),
            needs: Needs::Permission(Permission::ReadLibrary),
            parameters: &[
                Parameter {
                    name: "edition",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "href",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "A chapter's headings, emphasis, notes and pictures, as offsets into its unchanged text",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ChapterMarkup>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/editions/{edition}/image",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayReaderBookImage",
            summary: None,
            description: Some("The TV's copy of a picture from the book, with the TV's own sign-in."),
            needs: Needs::Permission(Permission::ReadLibrary),
            parameters: &[
                Parameter {
                    name: "edition",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "path",
                    location: Location::Query,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "width",
                    location: Location::Query,
                    required: None,
                    description: Some(
                        "One of the widths a page is drawn at. The picture is made to fit it and twice as much height, never enlarged. Without it, the picture is as the book holds it.",
                    ),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "integer", "enum": [480, 720, 1080, 1440, 2160]}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "A picture the book lists as an image",
                    &[
                        Media {
                            media_type: "image/jpeg",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/png",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/gif",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                        Media {
                            media_type: "image/webp",
                            schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                        },
                    ],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
