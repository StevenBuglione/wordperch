use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/preferences",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerPreferences",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Every setting the server keeps for the reader",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderPreferences>(),
                        }],
                    ),
                    error("401"),
                    error("503"),
                ],
                display: Display::Twin("displayPreferences"),
            },
            Operation {
                method: Method::Put,
                id: "readerChangePreferences",
                summary: None,
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderPreferencesChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The settings after the change",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ReaderPreferences>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::Twin("displayChangePreferences"),
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/stats",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readingStats",
            summary: None,
            description: Some(
                "The reader's reading statistics (#140), from the confirmed reading their devices sent. Only the reader sees them.",
            ),
            needs: Needs::Scoped(Permission::ReadOwn, Scope::ProgressRead),
            parameters: &[Parameter {
                name: "zone",
                location: Location::Query,
                required: Some(false),
                description: Some("The reader's IANA time zone, such as Europe/Paris; UTC when missing or unknown."),
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string"}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The reader's statistics, goals and history",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReadingStats>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Twin("displayReadingStats"),
        }],
    },
    PathItem {
        path: "/api/v2/me/stats/goals",
        parameters: &[],
        operations: &[Operation {
            method: Method::Put,
            id: "setReadingGoals",
            summary: None,
            description: Some(
                "Sets or clears the reader's optional goals, from the revision the reader saw. Nothing reminds them.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::GoalsChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The goals as saved",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReadingGoals>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/stats/finishes",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "changeFinish",
            summary: None,
            description: Some(
                "Moves, removes or adds one finish date of a book. The book's Finished mark is left as it is.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::FinishChange>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "That book's finishes, oldest first",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::FinishDates>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/data",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerData",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What the server keeps for the reader",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ReaderData>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Twin("displayData"),
        }],
    },
    PathItem {
        path: "/api/v2/me/ai-log",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAiLog",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "What X-Ray and Ask read for the reader, newest first",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiReadLog>(),
                    }],
                ),
                error("401"),
                error("503"),
            ],
            display: Display::Twin("displayAiLog"),
        }],
    },
    PathItem {
        path: "/api/v2/me/feedback",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerSendFeedback",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::FeedbackInput>(),
                }],
            }),
            responses: &[
                reply(
                    "201",
                    "Sent to the server's admin",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::FeedbackItem>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::Twin("displaySendFeedback"),
        }],
    },
];
