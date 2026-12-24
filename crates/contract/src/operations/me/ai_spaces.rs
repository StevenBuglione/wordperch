use super::NOT_ACCEPTABLE;
use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

const BOOK: Parameter = Parameter {
    name: "book",
    location: Location::Path,
    required: Some(true),
    description: Some("The book's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

const ITEM: Parameter = Parameter {
    name: "id",
    location: Location::Path,
    required: Some(true),
    description: Some("The item's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/ai/books/{book}/space",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAiBookSpace",
            summary: Some(
                "One book's page in a single read (#323): its chats, what they have settled, notes, highlights, cards due, and whether a recap or quiz exists.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[BOOK],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The book's space",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiBookSpace>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/books/{book}/known",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "forgetReaderAiBook",
            summary: Some(
                "Forgets everything the chats about a book have settled. The chats stay; what they say so far is never learned from or read by another chat again.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[BOOK],
            body: None,
            responses: &[
                reply("204", "Forgotten", &[]),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/known/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Patch,
                id: "correctReaderAiKnown",
                summary: Some("Puts an item in the reader's own words, which no chat changes."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[ITEM],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiKnownChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The item",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiKnown>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply("406", NOT_ACCEPTABLE, &[]),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "forgetReaderAiKnown",
                summary: Some(
                    "Forgets an item. The question and answer it came from are never read by another chat, and their chat is never learned from again.",
                ),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[ITEM],
                body: None,
                responses: &[
                    reply("204", "Forgotten", &[]),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply("406", NOT_ACCEPTABLE, &[]),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
];
